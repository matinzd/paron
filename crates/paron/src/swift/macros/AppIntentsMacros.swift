// The macros of App Intents, for a host that cannot load Apple's plugin.
//
// The plugin of `@ComputedProperty`, `@UnionValue` and the others is a library for macOS, so on
// Linux `paron` compiles this one with the user's own Swift toolchain. The expansions and the
// messages are the ones that Apple's plugin gives: `docs/SWIFT.md` says how to compare.

import SwiftDiagnostics
import SwiftSyntax
import SwiftSyntaxBuilder
import SwiftSyntaxMacros

struct Failure: Error, CustomStringConvertible {
    let description: String
    init(_ description: String) { self.description = description }
}

extension TokenSyntax {
    var isQuoted: Bool { text.hasPrefix("`") }
    /// The name without backticks.
    var plain: String { text.filter { $0 != "`" } }
}

// MARK: - Properties of an entity

/// A property with `@ComputedProperty` or `@DeferredProperty`, which has a getter of its own.
private struct ComputedVariable {
    let name: TokenSyntax
    let type: TypeSyntax
    /// The arguments of `EntityProperty` that say how to read and write the property.
    let access: String
    /// `struct` or `class`, and the name of the type with the property.
    let owner: (isClass: Bool, name: String)

    init(
        _ node: AttributeSyntax, _ declaration: some DeclSyntaxProtocol,
        in context: some MacroExpansionContext, isForStorage: Bool
    ) throws {
        let macro = node.attributeName.trimmedDescription
        guard let variable = declaration.as(VariableDeclSyntax.self) else {
            throw Failure("\(macro) can only be applied to variable declarations")
        }
        guard variable.bindingSpecifier.tokenKind == .keyword(.var) else {
            throw Failure("\(macro) can only be applied to `var` properties")
        }
        let binding = variable.bindings.first!
        guard let pattern = binding.pattern.as(IdentifierPatternSyntax.self) else {
            let pattern = binding.pattern.trimmedDescription
            throw Failure("\(macro) error: Unknown failure parsing '\(pattern)'")
        }
        guard let type = binding.typeAnnotation?.type.trimmed else {
            throw Failure("\(macro) error: Unknown failure parsing syntax")
        }
        name = pattern.identifier
        self.type = type

        let owner = context.lexicalContext.first.flatMap { outer in
            outer.as(StructDeclSyntax.self).map { (false, $0.name.text) }
                ?? outer.as(ClassDeclSyntax.self).map { (true, $0.name.text) }
        }
        let isLimited = variable.attributes.contains {
            $0.as(AttributeSyntax.self)?.attributeName.trimmedDescription == "available"
        }
        if let owner, isLimited, isForStorage {
            throw Failure(
                "Stored properties cannot be marked potentially unavailable with '@available', "
                    + "move '@available' to \(owner.1)")
        }
        let accessors = Accessors(binding.accessorBlock)
        guard accessors.isComputed else {
            throw Failure("Stored properties are not supported for @\(macro), use @Property")
        }
        if macro.hasSuffix("DeferredProperty") {
            guard accessors.isAsync else {
                throw Failure(
                    "Synchronous getters are not supported for @\(macro), use @ComputedProperty")
            }
            let call = accessors.canThrow ? "try await" : "await"
            access = "asyncGetter: { (entity: Self) in \(call) entity.\(name.text) }"
        } else {
            guard !accessors.isAsync else {
                throw Failure(
                    "Asynchronous getters are not supported for @\(macro), use @DeferredProperty")
            }
            guard !accessors.canThrow else {
                throw Failure("`get throws` is not supported for @\(macro)")
            }
            let label = accessors.hasSetter ? "getSetter" : "getter"
            access = "\(label): \\\(owner?.1 ?? "Self").\(name.text)"
        }
        guard let owner else {
            throw Failure("Internal error in @Unknown: No lexical context found")
        }
        self.owner = owner
    }

    /// The name with something in front, in backticks where the property has them.
    func prefixed(_ prefix: String) -> String {
        name.isQuoted ? "`\(prefix)\(name.plain)`" : prefix + name.text
    }
}

/// What the code of a property says about how to read and write it.
private struct Accessors {
    var isComputed = false
    var isAsync = false
    var canThrow = false
    var hasSetter = false

    init(_ block: AccessorBlockSyntax?) {
        guard let block else { return }
        guard case .accessors(let all) = block.accessors else {
            isComputed = true
            return
        }
        for accessor in all {
            let effects = accessor.effectSpecifiers
            switch accessor.accessorSpecifier.tokenKind {
            case .keyword(.get):
                isComputed = true
                isAsync = effects?.asyncSpecifier != nil
                canThrow = effects?.throwsClause != nil
            case .keyword(.set):
                isComputed = true
                hasSetter = true
            default: break
            }
        }
    }
}

extension MacroExpansionContext {
    /// What `work` makes, or a message where the declaration starts, and not at the macro.
    fileprivate func reporting<Made>(
        at declaration: some DeclSyntaxProtocol, _ work: () throws -> [Made]
    ) throws -> [Made] {
        do {
            return try work()
        } catch let failure as Failure {
            let message = MacroExpansionErrorMessage(failure.description)
            throw DiagnosticsError(diagnostics: [Diagnostic(node: declaration, message: message)])
        }
    }
}

/// `@ComputedProperty` and `@DeferredProperty`: Shortcuts reads the value from the getter.
public struct EntityPropertyMacro: PeerMacro, AccessorMacro {
    public static func expansion(
        of node: AttributeSyntax, providingPeersOf declaration: some DeclSyntaxProtocol,
        in context: some MacroExpansionContext
    ) throws -> [DeclSyntax] {
        try context.reporting(at: declaration) {
            let property = try ComputedVariable(node, declaration, in: context, isForStorage: true)
            var arguments = ["identifier: \"\(property.name.plain)\""]
            if case .argumentList(let list) = node.arguments {
                arguments += list.map { $0.with(\.trailingComma, nil).trimmedDescription }
            }
            arguments.append(property.access)
            let storage = property.prefixed("_")
            let keyword = property.owner.isClass ? "let" : "var"
            let type = "EntityProperty<\(property.type)>"
            return [
                "\(raw: keyword) \(raw: storage) = \(raw: type)(\(raw: arguments.joined(separator: ", ")))",
                "var \(raw: property.prefixed("$")): \(raw: type) { \(raw: storage) }",
            ]
        }
    }

    /// The property has its accessors already. Only its mistakes count here.
    public static func expansion(
        of node: AttributeSyntax, providingAccessorsOf declaration: some DeclSyntaxProtocol,
        in context: some MacroExpansionContext
    ) throws -> [AccessorDeclSyntax] {
        try context.reporting(at: declaration) {
            _ = try ComputedVariable(node, declaration, in: context, isForStorage: false)
            return []
        }
    }
}

// MARK: - Union values

/// A case of an enum with `@UnionValue`, which has one value.
private struct UnionCase {
    let name: TokenSyntax
    /// `value: ` in `case text(value: String)`.
    let label: String
    let type: TypeSyntax

    init(_ element: EnumCaseElementSyntax) throws {
        guard let values = element.parameterClause?.parameters, values.count == 1 else {
            throw Failure("@UnionValue requires that each enum case have exactly one associated value")
        }
        let value = values.first!
        name = element.name
        label = value.firstName.map { "\($0.text): " } ?? ""
        type = value.type.trimmed
    }

    var resolver: String {
        let name = UnionCase.name(of: type)
        return name.prefix(1).uppercased() + name.dropFirst() + "Resolver"
    }

    /// The name of a type in the name of its resolver: `[Int]` is `IntArray`.
    private static func name(of type: TypeSyntax) -> String {
        if let array = type.as(ArrayTypeSyntax.self) {
            return name(of: array.element) + "Array"
        }
        if let optional = type.as(OptionalTypeSyntax.self) {
            return name(of: optional.wrappedType) + "Optional"
        }
        if let member = type.as(MemberTypeSyntax.self) {
            let base = name(of: member.baseType) + "_" + member.name.plain
            return ([base] + names(of: member.genericArgumentClause)).joined(separator: "_")
        }
        if let simple = type.as(IdentifierTypeSyntax.self) {
            let arguments = names(of: simple.genericArgumentClause)
            if ["Array", "Set", "Optional"].contains(simple.name.text), arguments.count == 1 {
                return arguments[0] + simple.name.text
            }
            return ([simple.name.plain] + arguments).joined(separator: "_")
        }
        // Not a type that an intent can have. The compiler says so.
        return String(type.trimmedDescription.map { $0.isLetter || $0.isNumber ? $0 : "_" })
    }

    private static func names(of arguments: GenericArgumentClauseSyntax?) -> [String] {
        arguments?.arguments.map { argument in
            argument.argument.as(TypeSyntax.self).map(name) ?? argument.trimmedDescription
        } ?? []
    }
}

/// `@UnionValue`: a parameter that takes a value of one of some types.
public struct _UnionValueMacro: ExtensionMacro {
    public static func expansion(
        of node: AttributeSyntax, attachedTo declaration: some DeclGroupSyntax,
        providingExtensionsOf type: some TypeSyntaxProtocol, conformingTo protocols: [TypeSyntax],
        in context: some MacroExpansionContext
    ) throws -> [ExtensionDeclSyntax] {
        guard let union = declaration.as(EnumDeclSyntax.self) else {
            throw Failure("@UnionValue can only be applied to enums")
        }
        let elements = union.memberBlock.members
            .compactMap { $0.decl.as(EnumCaseDeclSyntax.self) }
            .flatMap(\.elements)
        guard !elements.isEmpty else {
            throw Failure("@UnionValue requires at least one enum case")
        }
        let cases = try elements.map(UnionCase.init)
        guard Set(cases.map(\.type.description)).count == cases.count else {
            throw Failure("@UnionValue requires that the associated values all have distinct types")
        }

        let type = type.trimmedDescription
        let levels = ["open", "public", "package", "internal"]
        let access = union.modifiers.first { $0.detail == nil && levels.contains($0.name.text) }
            .map { $0.name.text + " " } ?? ""
        let available = union.attributes.compactMap { $0.as(AttributeSyntax.self) }
            .filter { $0.attributeName.trimmedDescription == "available" }
        let lines = { (line: (UnionCase) -> String) in cases.map(line).joined(separator: "\n") }

        let resolvers = lines {
            """
            struct \($0.resolver): AppIntents.Resolver {
                func resolve(from input: \($0.type), context: IntentParameterContext<\(type)>) \
            async throws -> \(type)? {
                    .\($0.name.text)(\($0.label)input)
                }
            }
            """
        }
        let value: DeclSyntax = """
            \(raw: available.map(\.trimmedDescription).joined(separator: "\n"))
            nonisolated extension \(raw: type): _IntentValueRepresentable {
                \(raw: access)static var allIntentValueTypes: [any _IntentValue.Type] {
                    [\(raw: cases.map { "\($0.type).self" }.joined(separator: ", "))]
                }
                \(raw: access)var asIntentValue: any _IntentValue {
                    switch self {
                    \(raw: lines { "case let .\($0.name.text)(\($0.label)_1): return _1" })
                    }
                }
                @ResolverSpecificationBuilder<Self> \(raw: access)static var \
            defaultResolverSpecification: some ResolverSpecification {
                    \(raw: lines { "\($0.resolver)()" })
                }
                \(raw: resolvers)
            }
            """

        let systems = Systems(available)
        let names = union.name.plain + "Cases"
        // Apple's plugin leaves out `package`, and its code does not compile.
        let exported = ["public ", "package "].contains(access) ? access : ""
        let provider: DeclSyntax = """
            \(raw: systems.attributes.joined(separator: " ")) nonisolated extension \(raw: type): \
            AppUnionValue {
                \(raw: access)typealias Cases = \(raw: names)
                \(raw: access)enum \(raw: names): String, AppUnionValueCasesProviding {
                    \(raw: exported)typealias UnionValue = \(raw: type)
                    \(raw: lines { "case `\($0.name.plain)`" })
                }
            }
            """
        return [value, provider].compactMap { $0.as(ExtensionDeclSyntax.self) }
    }
}

/// The systems that have `AppUnionValue`: version 27 of each one, or a later one that the enum needs.
private struct Systems {
    private static let all = ["macOS", "iOS", "watchOS", "tvOS", "visionOS"]

    /// Such as `@available(*, deprecated)`, as it is in the code.
    private var general: [String] = []
    private var versions: [String: (Int, Int)] = [:]
    /// Those in `@available(macOS, unavailable)`.
    private var unavailable: Set<String> = []

    init(_ attributes: [AttributeSyntax]) {
        for attribute in attributes {
            guard case .availability(let list) = attribute.arguments else { continue }
            let parts = list.map { $0.argument.trimmedDescription }
            if parts[0] == "*" { general.append(attribute.trimmedDescription) }
            if parts.count > 1, parts[1] == "unavailable" { unavailable.insert(parts[0]) }
            for part in list {
                guard case .availabilityVersionRestriction(let it) = part.argument,
                    let version = it.version, let major = Int(version.major.text)
                else { continue }
                let minor = version.components.first.flatMap { Int($0.number.text) } ?? 0
                let known = versions[it.platform.text] ?? (27, 0)
                versions[it.platform.text] = known < (major, minor) ? (major, minor) : known
            }
        }
    }

    var attributes: [String] {
        let available = Systems.all.filter { !unavailable.contains($0) }.map {
            let (major, minor) = versions[$0] ?? (27, 0)
            return "@available(\($0) \(major).\(minor), *)"
        }
        return general + available + unavailable.sorted().map { "@available(\($0), unavailable)" }
    }
}

// MARK: - Apple's schemas

/// What the macros know about a schema such as `.photos.openAsset`. `paron` compiles the table with
/// all of them, `schemas.txt`, into this library.
private struct Schema {
    /// The attribute for the first systems that have it.
    let availability: String
    /// Such as `OpenIntent`, for a schema that opens something.
    let protocols: [String]
    /// The names of its parameters or properties, each with the kinds of files that it can have.
    let properties: [Substring: [Substring]]

    /// By the kind and the name, such as `intent photos.openAsset`.
    static let all: [String: Schema] = {
        var all: [String: Schema] = [:]
        var availability: [Substring] = []
        for line in appSchemas.split(separator: "\n", omittingEmptySubsequences: false) {
            if line.isEmpty {
                availability = []
            } else if line.hasPrefix("@") {
                availability.append(line)
            } else if !line.hasPrefix("#") {
                let words = line.split(separator: " ")
                let properties = words.drop { $0 != ":" }.dropFirst().prefix { $0 != "->" }
                all["\(words[0]) \(words[1])"] = Schema(
                    availability: availability.joined(separator: "\n"),
                    protocols: words.dropFirst(3).prefix { $0 != ":" && $0 != "->" }.map(String.init),
                    properties: Dictionary(uniqueKeysWithValues: properties.map {
                        // Such as `images(image):[File]=default`.
                        let parts = $0.prefix { !":=".contains($0) }.split { "(,)".contains($0) }
                        return (parts[0], Array(parts.dropFirst()))
                    }))
            }
        }
        return all
    }()
}

/// A macro that makes a type of the app one of Apple's schemas.
public protocol SchemaMacro: ExtensionMacro {
    /// `Intent`, `Entity` or `Enum`.
    static var kind: String { get }
    /// Whether this is one of the macros from before iOS 27, such as `@AssistantIntent`.
    static var isOld: Bool { get }
}

extension SchemaMacro {
    public static var isOld: Bool { false }

    /// The value of `schema:`, and its name, such as `photos.openAsset`. There is none for the
    /// values for which Apple's macros make nothing.
    fileprivate static func schema(
        of node: AttributeSyntax
    ) throws -> (value: ExprSyntax, name: String, known: Schema)? {
        guard case .argumentList(let list) = node.arguments, let value = list.first?.expression,
            let member = value.as(MemberAccessExprSyntax.self)
        else {
            if isOld && kind == "Entity" { return nil }
            let name = isOld ? "AssistantSchema \(kind)" : "App\(kind)Schema"
            throw Failure("Missing \(name) name")
        }
        // `.photos.openAsset`, or with its type, as in `AppSchema.Intent.photos.openAsset`.
        let parts = sequence(first: member) { $0.base?.as(MemberAccessExprSyntax.self) }
        guard let domain = member.base?.as(MemberAccessExprSyntax.self),
            !parts.contains(where: { $0.declName.baseName.text == "self" })
        else { return nil }
        let name = domain.declName.baseName.text + "." + member.declName.baseName.text
        if name.contains("`") {
            if isOld { return nil }
            throw Failure(name.hasPrefix("`") ? "unknownDomain" : "unknownSchema")
        }
        guard let known = Schema.all["\(kind.lowercased()) \(name)"] else {
            throw Failure("Paron does not know the schema '\(name)'")
        }
        return (value.trimmed, name, known)
    }

    public static func expansion(
        of node: AttributeSyntax, attachedTo declaration: some DeclGroupSyntax,
        providingExtensionsOf type: some TypeSyntaxProtocol, conformingTo protocols: [TypeSyntax],
        in context: some MacroExpansionContext
    ) throws -> [ExtensionDeclSyntax] {
        guard let (value, name, schema) = try schema(of: node) else { return [] }
        let own = declaration.attributes.compactMap { $0.as(AttributeSyntax.self) }
            .filter { $0.attributeName.trimmedDescription == "available" }
            .map(\.trimmedDescription).joined(separator: " ")
        let available = own.isEmpty ? schema.availability : own
        let modifiers = declaration.modifiers.map { $0.trimmedDescription + " " }.joined()
        let constant = isOld
            ? "__assistantSchema\(kind) = AssistantSchema(\(value))"
            : "__appSchema\(kind) = \"\(name)\""
        var all = ["""
            \(available)
            extension \(type.trimmed): AssistantSchema\(kind) {
                \(modifiers)static let \(constant)
            }
            """]
        // The compiler leaves out what the type conforms to already.
        let missing = protocols.map { $0.trimmedDescription.split(separator: ".").last! }
        for it in ["App\(kind)"] + schema.protocols where missing.contains(Substring(it)) {
            let isForAll = it == "App\(kind)" || kind == "Entity"
            all.append("\(isForAll ? own : available)\nextension \(type.trimmed): \(it) {\n}")
        }
        return all.compactMap { DeclSyntax("\(raw: $0)").as(ExtensionDeclSyntax.self) }
    }
}

/// The same for a type whose properties get an attribute, when the schema has their names.
public protocol SchemaMemberMacro: SchemaMacro, MemberAttributeMacro {
    /// The attributes of a property that needs no other one.
    static var wrappers: [String] { get }
    static func attribute(for variable: VariableDeclSyntax, files: [Substring]) -> AttributeSyntax
}

extension SchemaMemberMacro {
    public static func expansion(
        of node: AttributeSyntax, attachedTo declaration: some DeclGroupSyntax,
        providingAttributesFor member: some DeclSyntaxProtocol, in context: some MacroExpansionContext
    ) throws -> [AttributeSyntax] {
        guard let variable = member.as(VariableDeclSyntax.self),
            let name = variable.bindings.first?.pattern.as(IdentifierPatternSyntax.self),
            // The macro says what is wrong with a schema when it makes the extensions.
            let schema = try? schema(of: node)?.known,
            let files = schema.properties[Substring(name.identifier.text)],
            !variable.modifiers.contains(where: { $0.name.tokenKind == .keyword(.static) })
        else { return [] }
        let own = variable.attributes.compactMap {
            $0.as(AttributeSyntax.self)?.attributeName.as(IdentifierTypeSyntax.self)?.name.text
        }
        return own.contains(where: wrappers.contains) ? [] : [attribute(for: variable, files: files)]
    }
}

public struct AppIntentMacro: SchemaMemberMacro {
    public static let kind = "Intent"
    public static let wrappers = ["Parameter", "IntentParameter"]
    public static func attribute(for _: VariableDeclSyntax, files: [Substring]) -> AttributeSyntax {
        if files.isEmpty { return "@Parameter()" }
        let files = files.map { "." + $0 }.joined(separator: ", ")
        return "@Parameter(supportedContentTypes: [\(raw: files)])"
    }
}

public struct AppEntityMacro: SchemaMemberMacro {
    public static let kind = "Entity"
    public static let wrappers = [
        "Property", "EntityProperty", "ComputedProperty", "DeferredProperty",
    ]
    public static func attribute(for variable: VariableDeclSyntax, files _: [Substring]) -> AttributeSyntax {
        let accessors = Accessors(variable.bindings.first!.accessorBlock)
        if accessors.isAsync { return "@DeferredProperty" }
        return accessors.isComputed ? "@ComputedProperty" : "@Property"
    }
}

public struct AppEnumMacro: SchemaMacro {
    public static let kind = "Enum"
}

public struct AssistantIntentMacros: SchemaMemberMacro {
    public static let kind = "Intent"
    public static let isOld = true
    public static let wrappers = AppIntentMacro.wrappers
    public static func attribute(for _: VariableDeclSyntax, files _: [Substring]) -> AttributeSyntax {
        "@Parameter()"
    }
}

public struct AssistantEntityMacros: SchemaMemberMacro {
    public static let kind = "Entity"
    public static let isOld = true
    public static let wrappers = ["Property", "EntityProperty"]
    public static func attribute(for _: VariableDeclSyntax, files _: [Substring]) -> AttributeSyntax {
        "@Property()"
    }
}

public struct AssistantEnumMacros: SchemaMacro {
    public static let kind = "Enum"
    public static let isOld = true
}
