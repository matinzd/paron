// The macros of App Intents, for a host that cannot load Apple's plugin.
//
// The plugin of `@ComputedProperty`, `@UnionValue` and the others is a library for macOS, so on
// Linux `paron` compiles this one with the user's own Swift toolchain. The expansions and the
// messages are the ones that Apple's plugin gives: `docs/SWIFT.md` says how to compare.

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
        in context: some MacroExpansionContext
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

        let accessors = Accessors(binding.accessorBlock)
        guard accessors.isComputed else {
            throw Failure("Stored properties are not supported for @\(macro), use @Property")
        }
        let owner = context.lexicalContext.first.flatMap { outer in
            outer.as(StructDeclSyntax.self).map { (false, $0.name.text) }
                ?? outer.as(ClassDeclSyntax.self).map { (true, $0.name.text) }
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

/// `@ComputedProperty` and `@DeferredProperty`: Shortcuts reads the value from the getter.
public struct EntityPropertyMacro: PeerMacro, AccessorMacro {
    public static func expansion(
        of node: AttributeSyntax, providingPeersOf declaration: some DeclSyntaxProtocol,
        in context: some MacroExpansionContext
    ) throws -> [DeclSyntax] {
        let property = try ComputedVariable(node, declaration, in: context)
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

    /// The property has its accessors already. Only its mistakes count here.
    public static func expansion(
        of node: AttributeSyntax, providingAccessorsOf declaration: some DeclSyntaxProtocol,
        in context: some MacroExpansionContext
    ) throws -> [AccessorDeclSyntax] {
        _ = try ComputedVariable(node, declaration, in: context)
        return []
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

    var resolver: String { UnionCase.name(of: type) + "Resolver" }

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
    /// The systems whose version 27 has `AppUnionValue`.
    private static let systems = ["macOS", "iOS", "watchOS", "tvOS", "visionOS"]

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

        let unavailable = Set(available.compactMap(unavailableSystem))
        let versions = systems.filter { !unavailable.contains($0) }.map { "@available(\($0) 27.0, *)" }
        let not = unavailable.sorted().map { "@available(\($0), unavailable)" }
        let names = union.name.plain + "Cases"
        // Apple's plugin leaves out `package`, and its code does not compile.
        let exported = ["public ", "package "].contains(access) ? access : ""
        let provider: DeclSyntax = """
            \(raw: (versions + not).joined(separator: " ")) nonisolated extension \(raw: type): \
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

    /// `macOS` in `@available(macOS, unavailable)`.
    private static func unavailableSystem(_ attribute: AttributeSyntax) -> String? {
        guard case .availability(let list) = attribute.arguments else { return nil }
        let parts = list.map { $0.argument.trimmedDescription }
        return parts.count > 1 && parts[0] != "*" && parts[1] == "unavailable" ? parts[0] : nil
    }
}
