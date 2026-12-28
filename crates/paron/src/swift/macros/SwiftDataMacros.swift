// The macros of SwiftData, for a host that cannot load Apple's plugin.
//
// The plugin of `@Model`, `@Query` and the others is a library for macOS, so on Linux `paron`
// compiles this one with the user's own Swift toolchain. The expansions and the messages are
// the ones that Apple's plugin gives: `docs/SWIFT.md` says how to compare.

import SwiftDiagnostics
import SwiftSyntax
import SwiftSyntaxBuilder
import SwiftSyntaxMacros

struct Message: DiagnosticMessage, FixItMessage {
    let message: String
    var severity = DiagnosticSeverity.error
    var diagnosticID: MessageID { MessageID(domain: "paron", id: message) }
    var fixItID: MessageID { diagnosticID }
}

extension MacroExpansionContext {
    func error(_ node: some SyntaxProtocol, _ message: String) {
        diagnose(Diagnostic(node: node, message: Message(message: message)))
    }

    func warn(_ node: some SyntaxProtocol, _ message: String, fixIts: [FixIt] = []) {
        let message = Message(message: message, severity: .warning)
        diagnose(Diagnostic(node: node, message: message, fixIts: fixIts))
    }
}

extension AttributeSyntax {
    /// The name, but only without a module: Apple's plugin does not see `@SwiftData.Attribute`.
    var plainName: String? { attributeName.as(IdentifierTypeSyntax.self)?.name.text }

    /// Whether the arguments have an option such as `.transformable(by:)`.
    func has(option: String) -> Bool { arguments?.description.contains(".\(option)") ?? false }
}

extension VariableDeclSyntax {
    /// The name of the first variable, without backticks.
    var name: String? {
        bindings.first?.pattern.as(IdentifierPatternSyntax.self)?.identifier.text
            .filter { $0 != "`" }
    }

    var isStatic: Bool {
        modifiers.contains { ["static", "class"].contains($0.name.text) }
    }

    var isComputed: Bool {
        guard let block = bindings.first?.accessorBlock else { return false }
        guard case .accessors(let accessors) = block.accessors else { return true }
        return accessors.contains { $0.accessorSpecifier.tokenKind == .keyword(.get) }
    }

    /// `?` or `!`, where the type ends with it.
    var optionalMark: String {
        guard let type = bindings.first?.typeAnnotation?.type else { return "" }
        if type.is(OptionalTypeSyntax.self) { return "?" }
        return type.is(ImplicitlyUnwrappedOptionalTypeSyntax.self) ? "!" : ""
    }

    var defaultValue: ExprSyntax? { bindings.first?.initializer?.value.trimmed }

    func attribute(_ name: String) -> AttributeSyntax? {
        attributes.lazy.compactMap { $0.as(AttributeSyntax.self) }.first { $0.plainName == name }
    }

    /// Whether SwiftData stores the property.
    var isPersisted: Bool {
        name != nil && !isStatic && !isComputed && attribute("Transient") == nil
    }
}

/// `public ` or `package `, where the declaration has it.
private func access(of declaration: some DeclGroupSyntax, _ levels: Set<String>) -> String {
    let level = declaration.modifiers.first { $0.detail == nil && levels.contains($0.name.text) }
    return level.map { $0.name.text + " " } ?? ""
}

/// The `@available` attributes of a type, for an extension of it.
private func availability(of declaration: some DeclGroupSyntax) -> String {
    let attributes = declaration.attributes.compactMap { $0.as(AttributeSyntax.self) }
        .filter { $0.plainName == "available" }
    return attributes.map { "\($0.trimmed)\n" }.joined()
}

// MARK: - Model

public struct PersistentModelMacro: MemberMacro, MemberAttributeMacro, ExtensionMacro {
    public static func expansion(
        of node: AttributeSyntax,
        providingMembersOf declaration: some DeclGroupSyntax,
        conformingTo protocols: [TypeSyntax],
        in context: some MacroExpansionContext
    ) throws -> [DeclSyntax] {
        guard let name = declaration.asProtocol(NamedDeclSyntax.self)?.name.text else { return [] }
        // The base class of a subclass has all the conformances already.
        let isSubclass = protocols.isEmpty
        checkType(declaration, name, node, isSubclass: isSubclass, context)

        let variables = declaration.memberBlock.members.compactMap {
            $0.decl.as(VariableDeclSyntax.self)
        }
        for variable in variables { check(variable, context) }
        let persisted = variables.filter(\.isPersisted)
        let names = persisted.compactMap(\.name)

        let access = access(of: declaration, ["public", "package"])
        let isFinal = declaration.modifiers.contains { $0.name.tokenKind == .keyword(.final) }
        let required = isFinal && !isSubclass ? "" : "required "
        let clear = names.map { "_\($0) = _SwiftDataNoType()" }.joined(separator: "\n  ")

        var members: [DeclSyntax] = [
            """
            @Transient
            private var _$backingData: any SwiftData.BackingData<\(raw: name)> = \(raw: name).createBackingData()
            """
        ]
        if !isSubclass {
            members.append(
                """
                public var persistentBackingData: any SwiftData.BackingData<\(raw: name)> {
                    get { return _$backingData }
                    set { _$backingData = newValue }
                }
                """)
        }
        members += [
            """
            \(raw: isSubclass ? "override " : "")\(raw: access)class var schemaMetadata: [SwiftData.Schema.PropertyMetadata] {
              \(raw: metadata(of: persisted, in: declaration, name, variables, context))
            }
            """,
            isSubclass
                ? """
                \(raw: required)\(raw: access)init(backingData: any SwiftData.BackingData<Root>) {
                  \(raw: clear)
                  _$backingData = backingData._generateCurrentClassBackingData()
                  super.init(backingData: backingData._superClassBackingData(of: \(raw: name).self))
                }
                """
                : """
                \(raw: required)\(raw: access)init(backingData: any SwiftData.BackingData<\(raw: name)>) {
                  \(raw: clear)
                  self.persistentBackingData = backingData
                }
                """,
            "@Transient private let _$observationRegistrar = Observation.ObservationRegistrar()",
            """
            internal nonisolated func access<_M>(
                keyPath: KeyPath<\(raw: name), _M>
            ) {
              _$observationRegistrar.access(self, keyPath: keyPath)
            }
            """,
            """
            internal nonisolated func withMutation<_M, _MR>(
              keyPath: KeyPath<\(raw: name), _M>,
              _ mutation: () throws -> _MR
            ) rethrows -> _MR {
              try _$observationRegistrar.withMutation(of: self, keyPath: keyPath, mutation)
            }
            """,
            "struct _SwiftDataNoType {}",
        ]
        return members
    }

    /// The body of `schemaMetadata`.
    private static func metadata(
        of persisted: [VariableDeclSyntax], in declaration: some DeclGroupSyntax, _ name: String,
        _ variables: [VariableDeclSyntax], _ context: some MacroExpansionContext
    ) -> String {
        let properties = persisted.map { variable in
            let property = variable.name!
            let attribute = variable.attribute("Attribute") ?? variable.attribute("Relationship")
            var metadata = "nil"
            if let attribute {
                let arguments = attribute.arguments.map { "\($0.trimmed)" } ?? ""
                metadata = "SwiftData.Schema.\(attribute.plainName!)(\(arguments))"
            }
            let value = variable.defaultValue.map { "\($0)" } ?? "nil"
            return "SwiftData.Schema.PropertyMetadata(name: \"\(property)\", "
                + "keypath: \\\(name).\(property), defaultValue: \(value), metadata: \(metadata))"
        }
        let list = "[\n    \(properties.joined(separator: ",\n    "))\n  ]"

        let others = ["Index", "Unique"].compactMap { kind -> String? in
            let macros = declaration.memberBlock.members.compactMap {
                $0.decl.as(MacroExpansionDeclSyntax.self)
            }.filter { $0.macroName.text == kind }
            guard let macro = macros.first else { return nil }
            if macros.count > 1 {
                context.error(macros[1], "#\(kind) can only be used once per PersistentModel")
            }
            checkKeyPaths(of: macro, name, variables, context)
            let arguments = "\(macro.genericArgumentClause?.trimmedDescription ?? "")"
                + "(\(macro.arguments.trimmed))"
            return """
                if #available(macOS 15, iOS 18, tvOS 18, watchOS 11, visionOS 2, *) {
                    otherProperties.append(
                      SwiftData.Schema.PropertyMetadata(name: "SwiftData.Schema.\(kind)", keypath: \\SwiftData.Schema.encodingVersion, defaultValue: nil, metadata: SwiftData.Schema.\(kind)\(arguments)))
                  }
                """
        }
        if others.isEmpty { return "return \(list)" }
        return """
            let storedProperties = \(list)
              var otherProperties = [SwiftData.Schema.PropertyMetadata]()
              \(others.joined(separator: "\n  "))
              return storedProperties + otherProperties
            """
    }

    public static func expansion(
        of node: AttributeSyntax,
        attachedTo declaration: some DeclGroupSyntax,
        providingAttributesFor member: some DeclSyntaxProtocol,
        in context: some MacroExpansionContext
    ) throws -> [AttributeSyntax] {
        guard let variable = member.as(VariableDeclSyntax.self), variable.isPersisted
        else { return [] }
        let isTransformable = variable.attribute("Attribute")?.has(option: "transformable") ?? false
        return [isTransformable ? "@_TransformablePersistedProperty" : "@_PersistedProperty"]
    }

    public static func expansion(
        of node: AttributeSyntax,
        attachedTo declaration: some DeclGroupSyntax,
        providingExtensionsOf type: some TypeSyntaxProtocol,
        conformingTo protocols: [TypeSyntax],
        in context: some MacroExpansionContext
    ) throws -> [ExtensionDeclSyntax] {
        if protocols.isEmpty { return [] }
        let message = "PersistentModels are not Sendable, consider utilizing a ModelActor or use "
            + "\(type.trimmed)'s persistentModelID instead"
        let start = "\(availability(of: declaration))extension \(type.trimmed): nonisolated"
        return [
            try ExtensionDeclSyntax("\(raw: start) SwiftData.PersistentModel {}"),
            try ExtensionDeclSyntax("\(raw: start) Observation.Observable {}"),
            try ExtensionDeclSyntax(
                """
                @available(swift, deprecated: 5.9, message: "\(raw: message)")
                @available(*, unavailable, message: "\(raw: message)")
                extension \(type.trimmed): Sendable {}
                """),
        ]
    }

    // MARK: What a model may be

    private static func checkType(
        _ declaration: some DeclGroupSyntax, _ name: String, _ node: AttributeSyntax,
        isSubclass: Bool, _ context: some MacroExpansionContext
    ) {
        let kinds: [(SyntaxKind, String)] = [
            (.structDecl, "struct"), (.enumDecl, "enumeration"), (.actorDecl, "actor"),
        ]
        if let (_, kind) = kinds.first(where: { $0.0 == declaration.kind }) {
            context.error(node, "'@Model' cannot be applied to \(kind) type '\(name)'")
        }
        if let generics = declaration.as(ClassDeclSyntax.self)?.genericParameterClause {
            context.error(
                node,
                "'@Model' cannot be applied to a class '\(name)' with a generic clause "
                    + "'\(generics.trimmed)'")
        }
        if !declaration.memberBlock.members.contains(where: { $0.decl.is(InitializerDeclSyntax.self) }) {
            context.error(declaration, "@Model requires an initializer be provided for '\(name)'")
        }
        if isSubclass { checkAvailability(declaration, context) }
    }

    /// A subclass needs the systems of 2025, and must say so.
    private static func checkAvailability(
        _ declaration: some DeclGroupSyntax, _ context: some MacroExpansionContext
    ) {
        let platforms = ["iOS", "macOS", "tvOS", "watchOS", "visionOS"]
        let versions = declaration.attributes.flatMap { attribute -> [PlatformVersionSyntax] in
            guard case .availability(let list)? = attribute.as(AttributeSyntax.self)?.arguments
            else { return [] }
            return list.compactMap {
                guard case .availabilityVersionRestriction(let it) = $0.argument else { return nil }
                return platforms.contains(it.platform.text) ? it : nil
            }
        }
        if versions.isEmpty {
            context.error(
                declaration,
                "A PersistentModel Subclass is required to have platform availability specified")
        }
        for it in versions where Int(it.version?.major.text ?? "") ?? 0 < 26 {
            context.error(
                declaration,
                "A PersistentModel Subclass requires \(it.platform.text) 26.0 or greater")
        }
    }

    private static func check(
        _ variable: VariableDeclSyntax, _ context: some MacroExpansionContext
    ) {
        guard let name = variable.name, let binding = variable.bindings.first else { return }
        let needsValue = variable.optionalMark.isEmpty && variable.defaultValue == nil
        if variable.isComputed {
            for attribute in ["Attribute", "Relationship"].compactMap({ variable.attribute($0) }) {
                let message = Message(message: "Remove @\(attribute.plainName!)")
                let removal = FixIt.Change.replace(
                    oldNode: Syntax(attribute), newNode: Syntax(AttributeListSyntax([])))
                context.warn(
                    attribute,
                    "@\(attribute.plainName!) has no effect on computed property '\(name)'",
                    fixIts: [FixIt(message: message, changes: [removal])])
            }
            return
        }
        if variable.isStatic { return }
        if variable.attribute("Transient") != nil {
            if needsValue {
                context.error(
                    variable,
                    "@Transient requires non-optional property '\(name)' to have a default value")
            }
            return
        }
        if name == "description" {
            context.error(binding, "A stored property cannot be named '\(name)'")
        }
        if variable.defaultValue?.firstToken(viewMode: .sourceAccurate)?.tokenKind == .period {
            context.error(
                binding, "A default value requires a fully qualified domain named value")
        }
        guard let attribute = variable.attribute("Attribute") else { return }
        if variable.attribute("Relationship") != nil {
            context.error(attribute, "@Attribute and @Relationship cannot be composed")
        }
        if needsValue && attribute.has(option: "ephemeral") {
            context.warn(
                variable,
                "@Attribute(.ephemeral) requires non-optional property '\(name)' to have a "
                    + "default value; this will be an error in a future version")
        }
    }

    // MARK: #Unique and #Index

    private static func checkKeyPaths(
        of macro: MacroExpansionDeclSyntax, _ model: String, _ variables: [VariableDeclSyntax],
        _ context: some MacroExpansionContext
    ) {
        let kind = macro.macroName.text
        let (one, use) = kind == "Unique"
            ? ("constraint", "an Unique Constraint") : ("index", "an Index")
        if let type = macro.genericArgumentClause?.arguments.first, type.trimmedDescription != model {
            context.error(
                type,
                "#\(kind) is constrained to another PersistentModel - '\(type.trimmed)' "
                    + "expected - '\(model)'")
        }
        var seen: Set<String> = []
        for argument in macro.arguments {
            // `[\.a]`, or `.binary([\.a])` in an index.
            let call = argument.expression.as(FunctionCallExprSyntax.self)
            let list = call?.arguments.first?.expression ?? argument.expression
            guard let paths = list.as(ArrayExprSyntax.self) else {
                if call == nil {
                    context.error(
                        list, "#\(kind) expects an Array Expression with Keypaths - \(list.trimmed)")
                }
                continue
            }
            if !seen.insert(paths.trimmedDescription).inserted {
                context.error(paths, "#\(kind) has a duplicate \(one) - \(paths.trimmed)")
            }
            for path in paths.elements.compactMap({ $0.expression.as(KeyPathExprSyntax.self) }) {
                for component in path.components {
                    guard let property = component.component.as(KeyPathPropertyComponentSyntax.self)
                    else {
                        // Apple's plugin crashes here.
                        context.error(
                            component,
                            "#\(kind) takes only names of properties, and not '\(path.trimmed)'")
                        break
                    }
                    let name = property.declName.baseName.text.filter { $0 != "`" }
                    let variable = variables.first { $0.name == name }
                    if variable?.isPersisted == true { continue }
                    var state = "non-stored"
                    if let variable, variable.isComputed || !variable.isStatic {
                        state = variable.isComputed ? "computed" : "transient"
                    }
                    context.error(
                        property,
                        "A \(state) property - \(name) - cannot be used in \(use)")
                }
            }
        }
    }
}

// MARK: - Properties

private func storage(of declaration: some DeclSyntaxProtocol) -> [DeclSyntax] {
    guard let variable = declaration.as(VariableDeclSyntax.self), let name = variable.name
    else { return [] }
    let value = variable.defaultValue == nil ? "" : " = _SwiftDataNoType()"
    return [
        """
        @Transient
        private var _\(raw: name): _SwiftDataNoType\(raw: variable.optionalMark)\(raw: value)
        """
    ]
}

private func accessors(
    of declaration: some DeclSyntaxProtocol, get: String, set: String
) -> [AccessorDeclSyntax] {
    guard let variable = declaration.as(VariableDeclSyntax.self), let name = variable.name
    else { return [] }
    let accessors: [AccessorDeclSyntax] = [
        #"""
        @storageRestrictions(accesses: _$backingData, initializes: _\#(raw: name))
        init(initialValue) {
            _$backingData.\#(raw: set)(forKey: \.\#(raw: name), to: initialValue)
            _\#(raw: name) = _SwiftDataNoType()
        }
        """#,
        #"""
        get {
            _$observationRegistrar.access(self, keyPath: \.\#(raw: name))
            return self.\#(raw: get)(forKey: \.\#(raw: name))
        }
        """#,
        #"""
        set {
            _$observationRegistrar.withMutation(of: self, keyPath: \.\#(raw: name)) {
                self.\#(raw: set)(forKey: \.\#(raw: name), to: newValue)
            }
        }
        """#,
    ]
    let isConstant = variable.bindingSpecifier.tokenKind == .keyword(.let)
    return isConstant ? Array(accessors.dropLast()) : accessors
}

public struct PersistedPropertyMacro: PeerMacro, AccessorMacro {
    public static func expansion(
        of node: AttributeSyntax,
        providingPeersOf declaration: some DeclSyntaxProtocol,
        in context: some MacroExpansionContext
    ) throws -> [DeclSyntax] { storage(of: declaration) }

    public static func expansion(
        of node: AttributeSyntax,
        providingAccessorsOf declaration: some DeclSyntaxProtocol,
        in context: some MacroExpansionContext
    ) throws -> [AccessorDeclSyntax] {
        accessors(of: declaration, get: "getValue", set: "setValue")
    }
}

public struct TransformablePersistedPropertyMacro: PeerMacro, AccessorMacro {
    public static func expansion(
        of node: AttributeSyntax,
        providingPeersOf declaration: some DeclSyntaxProtocol,
        in context: some MacroExpansionContext
    ) throws -> [DeclSyntax] { storage(of: declaration) }

    public static func expansion(
        of node: AttributeSyntax,
        providingAccessorsOf declaration: some DeclSyntaxProtocol,
        in context: some MacroExpansionContext
    ) throws -> [AccessorDeclSyntax] {
        accessors(of: declaration, get: "getTransformableValue", set: "setTransformableValue")
    }
}

/// `@Attribute` and `@Relationship` make nothing: `@Model` reads them.
private func checkUse(
    of node: AttributeSyntax, _ name: String, on declaration: some DeclSyntaxProtocol,
    _ context: some MacroExpansionContext
) {
    if let outer = context.lexicalContext.first, !outer.is(ClassDeclSyntax.self) {
        context.warn(node, "@\(name) can only be used within a class")
    }
    guard let variable = declaration.as(VariableDeclSyntax.self) else {
        return context.warn(node, "@\(name) can only be used with a persistable property")
    }
    if variable.isStatic || variable.isComputed {
        context.warn(node, "@\(name) can only be used with a stored property")
    }
}

public struct AttributePropertyMacro: PeerMacro {
    public static func expansion(
        of node: AttributeSyntax,
        providingPeersOf declaration: some DeclSyntaxProtocol,
        in context: some MacroExpansionContext
    ) throws -> [DeclSyntax] {
        checkUse(of: node, "Attribute", on: declaration, context)
        return []
    }
}

public struct RelationshipPropertyMacro: PeerMacro {
    public static func expansion(
        of node: AttributeSyntax,
        providingPeersOf declaration: some DeclSyntaxProtocol,
        in context: some MacroExpansionContext
    ) throws -> [DeclSyntax] {
        checkUse(of: node, "Relationship", on: declaration, context)
        return []
    }
}

public struct TransientPropertyMacro: PeerMacro {
    public static func expansion(
        of node: AttributeSyntax,
        providingPeersOf declaration: some DeclSyntaxProtocol,
        in context: some MacroExpansionContext
    ) throws -> [DeclSyntax] { [] }
}

/// `#Unique` and `#Index` make nothing either.
private func checkPlace(
    of node: some FreestandingMacroExpansionSyntax, _ context: some MacroExpansionContext
) {
    if context.lexicalContext.first?.is(ClassDeclSyntax.self) != true {
        context.error(node, "#\(node.macroName.text) can only be used within a class")
    }
}

public struct UniqueConstraintsMacro: DeclarationMacro {
    public static func expansion(
        of node: some FreestandingMacroExpansionSyntax, in context: some MacroExpansionContext
    ) throws -> [DeclSyntax] {
        checkPlace(of: node, context)
        return []
    }
}

public struct IndexMacro: DeclarationMacro {
    public static func expansion(
        of node: some FreestandingMacroExpansionSyntax, in context: some MacroExpansionContext
    ) throws -> [DeclSyntax] {
        checkPlace(of: node, context)
        return []
    }
}

// MARK: - ModelActor

public struct PersistentModelActorMacro: MemberMacro, ExtensionMacro {
    public static func expansion(
        of node: AttributeSyntax,
        providingMembersOf declaration: some DeclGroupSyntax,
        conformingTo protocols: [TypeSyntax],
        in context: some MacroExpansionContext
    ) throws -> [DeclSyntax] {
        let access = access(of: declaration, ["public"])
        return [
            "\(raw: access)nonisolated let modelExecutor: any SwiftData.ModelExecutor",
            "\(raw: access)nonisolated let modelContainer: SwiftData.ModelContainer",
            """
            \(raw: access)init(modelContainer: SwiftData.ModelContainer) {
                let modelContext = ModelContext(modelContainer)
                self.modelExecutor = DefaultSerialModelExecutor(modelContext: modelContext)
                self.modelContainer = modelContainer
            }
            """,
        ]
    }

    public static func expansion(
        of node: AttributeSyntax,
        attachedTo declaration: some DeclGroupSyntax,
        providingExtensionsOf type: some TypeSyntaxProtocol,
        conformingTo protocols: [TypeSyntax],
        in context: some MacroExpansionContext
    ) throws -> [ExtensionDeclSyntax] {
        if protocols.isEmpty { return [] }
        let availability = availability(of: declaration)
        return [
            try ExtensionDeclSyntax(
                "\(raw: availability)extension \(type.trimmed): SwiftData.ModelActor {}")
        ]
    }
}

// MARK: - Query

public struct QueryMacro: PeerMacro, AccessorMacro {
    public static func expansion(
        of node: AttributeSyntax,
        providingPeersOf declaration: some DeclSyntaxProtocol,
        in context: some MacroExpansionContext
    ) throws -> [DeclSyntax] {
        guard let variable = declaration.as(VariableDeclSyntax.self) else {
            context.error(node, "@Query can only be applied to a 'var' declaration")
            return []
        }
        guard let binding = variable.bindings.first, variable.bindings.count == 1 else {
            context.error(
                node, "@Query can only be applied to a 'var' declaration with a simple name")
            return []
        }
        guard let name = variable.name else {
            context.error(binding, "Expected an identifier for the property")
            return []
        }
        guard let type = binding.typeAnnotation?.type else {
            context.error(binding, "Property missing a type annotation")
            return []
        }
        var arguments = LabeledExprListSyntax()
        if case .argumentList(let list) = node.arguments { arguments = list }

        var element = "\(type.trimmed).Element"
        if let sections = type.as(IdentifierTypeSyntax.self), sections.name.text == "SectionedResults",
            let first = sections.genericArgumentClause?.arguments.first
        {
            guard arguments.contains(where: { $0.label?.text == "sectionBy" }) else {
                context.error(
                    type,
                    "'sectionBy:' is required when the result type is 'SectionedResults' \u{2014} "
                        + "use @Query(sort:sectionBy:) var \(name): SectionedResults<Element, String>")
                return []
            }
            element = first.argument.trimmedDescription
        }
        return [
            """
            private(set) var _\(raw: name): SwiftData.Query<\(raw: element), \(type.trimmed)> = .init(\(arguments.trimmed))
            """
        ]
    }

    public static func expansion(
        of node: AttributeSyntax,
        providingAccessorsOf declaration: some DeclSyntaxProtocol,
        in context: some MacroExpansionContext
    ) throws -> [AccessorDeclSyntax] {
        guard let variable = declaration.as(VariableDeclSyntax.self), variable.bindings.count == 1,
            let name = variable.name
        else { return [] }
        return ["get { _\(raw: name).wrappedValue }"]
    }
}
