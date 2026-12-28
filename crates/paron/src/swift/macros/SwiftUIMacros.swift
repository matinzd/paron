// The macros of SwiftUI, for a host that cannot load Apple's plugin.
//
// `@State`, `@Entry` and `@Animatable` are macros in the SDK. Their plugin is a library for
// macOS, so on Linux `paron` compiles this one with the user's own Swift toolchain. The
// expansions are the ones that Apple's plugin gives: `swiftc -dump-macro-expansions` on a
// Mac shows them, and `docs/SWIFT.md` says how to compare.

import SwiftDiagnostics
import SwiftSyntax
import SwiftSyntaxBuilder
import SwiftSyntaxMacros

struct Failure: Error, CustomStringConvertible {
    let description: String
    init(_ description: String) { self.description = description }
}

struct Message: DiagnosticMessage, FixItMessage, NoteMessage {
    let message: String
    let severity: DiagnosticSeverity
    var diagnosticID: MessageID { MessageID(domain: "paron", id: message) }
    var fixItID: MessageID { diagnosticID }
    var noteID: MessageID { diagnosticID }
}

/// The one variable that an attached macro is on.
struct Property {
    let declaration: VariableDeclSyntax
    let binding: PatternBindingSyntax
    /// The name without backticks.
    let name: String

    init(_ declaration: some DeclSyntaxProtocol, macro: String) throws {
        guard let variable = declaration.as(VariableDeclSyntax.self),
            variable.bindingSpecifier.tokenKind == .keyword(.var)
        else { throw Failure("'@\(macro)' can only be applied to a 'var' declaration") }
        guard let binding = variable.bindings.first, variable.bindings.count == 1,
            let pattern = binding.pattern.as(IdentifierPatternSyntax.self)
        else { throw Failure("Expected an identifier for the property") }
        self.declaration = variable
        self.binding = binding
        self.name = pattern.identifier.text.filter { $0 != "`" }
        self.isQuoted = pattern.identifier.text.hasPrefix("`")
    }

    private let isQuoted: Bool

    /// The name with something in front, in backticks where the property has them.
    func prefixed(_ prefix: String) -> String {
        isQuoted ? "`\(prefix)\(name)`" : prefix + name
    }

    /// The declared type. `T!` stores a `T?`.
    var type: TypeSyntax? {
        guard let type = binding.typeAnnotation?.type.trimmed else { return nil }
        if let implicit = type.as(ImplicitlyUnwrappedOptionalTypeSyntax.self) {
            return "\(implicit.wrappedType.trimmed)?"
        }
        return type
    }

    var isOptional: Bool { type?.is(OptionalTypeSyntax.self) ?? false }

    /// The value after `=`, or `nil` for an optional without one.
    var initialValue: ExprSyntax? {
        if let value = binding.initializer?.value.trimmed { return value }
        return isOptional ? "nil" : nil
    }

    /// `public`, `private` and so on, but not `private(set)`.
    var access: String? {
        let levels = ["open", "public", "package", "internal", "fileprivate", "private"]
        return declaration.modifiers.first { it in
            it.detail == nil && levels.contains(it.name.text)
        }?.name.text
    }

    var isStatic: Bool {
        declaration.modifiers.contains { ["static", "class"].contains($0.name.text) }
    }

    /// The `willSet` or `didSet` of the property.
    func observer(_ keyword: Keyword) -> AccessorDeclSyntax? {
        guard case .accessors(let accessors) = binding.accessorBlock?.accessors else { return nil }
        return accessors.first { $0.accessorSpecifier.tokenKind == .keyword(keyword) }
    }

    /// Whether the property has a getter of its own.
    var isComputed: Bool {
        guard let block = binding.accessorBlock else { return false }
        return !(observer(.willSet) != nil || observer(.didSet) != nil)
            || block.accessors.is(CodeBlockItemListSyntax.self)
    }
}

func isInClass(_ context: some MacroExpansionContext) -> Bool {
    guard let outer = context.lexicalContext.first else { return false }
    return outer.is(ClassDeclSyntax.self) || outer.is(ActorDeclSyntax.self)
}

// MARK: - State

/// What `@State` stores, and how.
///
/// A private property with an initial value goes into a storage that computes the value when
/// it is first needed. Any other is a plain `State`, as in the SDKs before iOS 27.
struct StateProperty {
    let property: Property
    let value: ExprSyntax?
    let isLazy: Bool
    /// An optional without a value, which an initializer may give one.
    let isImplicit: Bool

    init(_ node: AttributeSyntax, _ declaration: some DeclSyntaxProtocol) throws {
        property = try Property(declaration, macro: "State")
        var value = property.initialValue
        if case .argumentList(let arguments) = node.arguments, let argument = arguments.first {
            if property.binding.initializer != nil {
                let label = argument.label?.text ?? "wrappedValue"
                throw Failure("Extra argument '\(label)' in call.`")
            }
            value = argument.expression.trimmed
        }
        self.value = value
        isImplicit = property.binding.initializer == nil && node.arguments == nil
        isLazy = value != nil && ["private", "fileprivate"].contains(property.access)
    }

    var storage: String { property.prefixed(isLazy ? "__" : "_") }
}

public struct StateMacro: PeerMacro, AccessorMacro {
    public static func expansion(
        of node: AttributeSyntax,
        providingPeersOf declaration: some DeclSyntaxProtocol,
        in context: some MacroExpansionContext
    ) throws -> [DeclSyntax] {
        let state = try StateProperty(node, declaration)
        let property = state.property
        if property.isComputed { return [] }
        let storageAccess = isInClass(context) ? "" : "private "
        let access = property.access.map { $0 + " " } ?? ""
        let (wrapper, projected) = (property.prefixed("_"), property.prefixed("$"))

        guard let value = state.value else {
            guard let type = property.type else { throw Failure("type annotation missing in pattern") }
            return [
                "\(raw: storageAccess)var \(raw: wrapper): SwiftUICore.State<\(type)>",
                """
                \(raw: access)var \(raw: projected): SwiftUICore.Binding<\(type)> {
                    \(raw: wrapper).projectedValue
                }
                """,
            ]
        }
        let generic = property.type.map { "<\($0)>" } ?? ""
        let plain = "SwiftUICore.State\(generic)(initialValue: \(value))"
        guard state.isLazy else {
            return [
                "\(raw: storageAccess)var \(raw: wrapper) = \(raw: plain)",
                """
                @SwiftUICore._PropertyWrapperProjectedValue
                \(raw: access)var \(raw: projected) = \(raw: plain).projectedValue
                """,
            ]
        }

        // The closure is what makes the storage lazy: the other `_makeStorage` takes a value.
        var make = "SwiftUICore.State._makeStorage({ \(value) })"
        var initial = "\(value)"
        if let type = property.type {
            make = "SwiftUICore.State._makeStorage(({ let value: \(type) = \(value)\nreturn value }))"
            initial = "{ let x: \(type) = \(value)\nreturn x }()"
        }
        // An optional without a value has the eager form here.
        let stored = state.isImplicit ? "SwiftUICore.State._makeStorage(initialValue: \(initial))" : make
        // The two texts travel in an attribute, and a base64 text needs no escapes.
        let unique = context.makeUniqueName("_initialStoredValue_")
        return [
            "\(raw: storageAccess)var \(raw: state.storage) = \(raw: make)",
            """
            @SwiftUICore._StatePropertyWrapperStorage(initialValue: "\(raw: Base64.encode(unique.text))")
            \(raw: storageAccess)var \(raw: wrapper): SwiftUICore.State<_>! = SwiftUICore._stateNil(of: { \(raw: plain) })
            """,
            """
            @SwiftUICore._StateProjectedValue
            \(raw: access)var \(raw: projected) = \(raw: plain).projectedValue
            """,
            """
            @SwiftUICore._StateInitialStoredValue("\(raw: Base64.encode(stored))")
            private static var \(unique) = (SwiftUICore.State._makeStorage(initialValue: \(raw: initial)))
            """,
        ]
    }

    public static func expansion(
        of node: AttributeSyntax,
        providingAccessorsOf declaration: some DeclSyntaxProtocol,
        in context: some MacroExpansionContext
    ) throws -> [AccessorDeclSyntax] {
        let state = try StateProperty(node, declaration)
        if state.property.isComputed { return [] }
        let storage = state.storage
        var accessors: [AccessorDeclSyntax] = []
        if !state.isLazy {
            accessors.append(
                """
                @storageRestrictions(initializes: \(raw: storage))
                init(initialValue) {
                    \(raw: storage) = SwiftUICore.State(initialValue: initialValue)
                }
                """)
        } else if state.isImplicit {
            accessors.append(
                """
                @storageRestrictions(initializes: \(raw: storage))
                init(initialValue) {
                    \(raw: storage) = SwiftUICore.State._makeStorage(initialValue: initialValue)
                }
                """)
        }
        accessors.append("get { \(raw: storage).wrappedValue }")

        var body: [String] = []
        if let observer = state.property.observer(.willSet), let block = observer.body {
            let name = observer.parameters?.name.text ?? "newValue"
            body.append("({ \(name) in \(block.statements.trimmed)\n })(newValue)")
        }
        let assign = "\(storage).wrappedValue = newValue"
        if let observer = state.property.observer(.didSet), let block = observer.body {
            let name = observer.parameters?.name.text ?? "oldValue"
            let isUsed = block.statements.tokens(viewMode: .sourceAccurate).contains { $0.text == name }
            if isUsed {
                let old = context.makeUniqueName("_oldValue_")
                body.append("let \(old) = \(storage).wrappedValue")
                body.append(assign)
                body.append("({ \(name) in \(block.statements.trimmed)\n })(\(old))")
            } else {
                body.append(assign)
                body.append("({ \(block.statements.trimmed)\n })()")
            }
        } else {
            body.append(assign)
        }
        let mutation = isInClass(context) ? "" : "nonmutating "
        accessors.append("\(raw: mutation)set {\n\(raw: body.joined(separator: "\n"))\n}")
        return accessors
    }
}

/// The text of the first argument of an attribute.
func argument(of node: AttributeSyntax) throws -> String {
    guard case .argumentList(let arguments) = node.arguments,
        let literal = arguments.first?.expression.as(StringLiteralExprSyntax.self),
        let text = literal.representedLiteralValue
    else { throw Failure("'\(node.attributeName.trimmed)' needs a string") }
    return text
}

/// `_a`, for the initializers that assign a whole `State` to it.
public struct StatePropertyWrapperStorageMacro: AccessorMacro {
    public static func expansion(
        of node: AttributeSyntax,
        providingAccessorsOf declaration: some DeclSyntaxProtocol,
        in context: some MacroExpansionContext
    ) throws -> [AccessorDeclSyntax] {
        let storage = try Property(declaration, macro: "State").prefixed("_")
        guard let initial = Base64.decode(try argument(of: node)) else {
            throw Failure("the initial value of '@State' cannot be read")
        }
        return [
            """
            @storageRestrictions(initializes: \(raw: storage))
            init(initialValue) {
                if initialValue == nil {
                    \(raw: storage) = Self.\(raw: initial)
                } else {
                    \(raw: storage) = SwiftUICore.State._makeStorage(initialValue: initialValue.wrappedValue)
                }
            }
            """,
            "get { SwiftUICore.State(initialValue: \(raw: storage).wrappedValue) }",
            """
            set {
                if newValue != nil {
                    \(raw: storage) = SwiftUICore.State._makeStorage(initialValue: newValue.wrappedValue)
                }
            }
            """,
        ]
    }
}

public struct StateInitialStoredValueMacro: AccessorMacro {
    public static func expansion(
        of node: AttributeSyntax,
        providingAccessorsOf declaration: some DeclSyntaxProtocol,
        in context: some MacroExpansionContext
    ) throws -> [AccessorDeclSyntax] {
        guard let value = Base64.decode(try argument(of: node)) else {
            throw Failure("the initial value of '@State' cannot be read")
        }
        return ["get { \(raw: value) }"]
    }
}

/// `$a`, whose name says which storage it reads.
private func projection(_ declaration: some DeclSyntaxProtocol, from prefix: String) throws
    -> [AccessorDeclSyntax]
{
    let property = try Property(declaration, macro: "State")
    let quote = property.prefixed("").hasPrefix("`") ? "`" : ""
    let storage = quote + prefix + property.name.dropFirst() + quote
    return ["get { \(raw: storage).projectedValue }"]
}

public struct StateProjectedValueMacro: AccessorMacro {
    public static func expansion(
        of node: AttributeSyntax,
        providingAccessorsOf declaration: some DeclSyntaxProtocol,
        in context: some MacroExpansionContext
    ) throws -> [AccessorDeclSyntax] {
        try projection(declaration, from: "__")
    }
}

public struct ProjectedValueMacro: AccessorMacro {
    public static func expansion(
        of node: AttributeSyntax,
        providingAccessorsOf declaration: some DeclSyntaxProtocol,
        in context: some MacroExpansionContext
    ) throws -> [AccessorDeclSyntax] {
        try projection(declaration, from: "_")
    }
}

// MARK: - Entry

public struct EntryMacro: PeerMacro, AccessorMacro {
    /// The protocol of the key, by the type that is extended.
    static let keys = [
        "EnvironmentValues": "SwiftUICore.EnvironmentKey",
        "Transaction": "SwiftUICore.TransactionKey",
        "ContainerValues": "SwiftUICore.ContainerValueKey",
        "FocusedValues": "SwiftUI.FocusedValueKey",
    ]

    private static func check(
        _ declaration: some DeclSyntaxProtocol, _ context: some MacroExpansionContext
    ) throws -> (Property, key: String) {
        let property = try Property(declaration, macro: "Entry")
        let extended = context.lexicalContext.first?.as(ExtensionDeclSyntax.self)?.extendedType
        let name = extended.flatMap { type in
            type.as(MemberTypeSyntax.self)?.name.text ?? type.as(IdentifierTypeSyntax.self)?.name.text
        }
        guard let key = name.flatMap({ keys[$0] }) else {
            throw Failure(
                "'@Entry' macro can only attach to var declarations inside extensions of "
                    + "EnvironmentValues, ContainerValues, Transaction, or FocusedValues")
        }
        if property.isStatic { throw Failure("'@Entry' cannot be applied to a static member") }
        if property.isComputed { throw Failure("'@Entry' can only be applied to a stored property") }
        for (keyword, name) in [(Keyword.willSet, "willSet"), (.didSet, "didSet")] {
            guard let observer = property.observer(keyword) else { continue }
            let message = Message(message: "'\(name)' has no effect on '@Entry'", severity: .warning)
            context.diagnose(Diagnostic(node: observer, message: message))
        }
        return (property, key)
    }

    public static func expansion(
        of node: AttributeSyntax,
        providingPeersOf declaration: some DeclSyntaxProtocol,
        in context: some MacroExpansionContext
    ) throws -> [DeclSyntax] {
        let (property, key) = try check(declaration, context)
        let name = property.prefixed("__Key_")
        if key == "SwiftUI.FocusedValueKey" {
            guard let type = property.type else {
                throw Failure("Property missing a type annotation")
            }
            guard let optional = type.as(OptionalTypeSyntax.self) else {
                throw Failure("custom 'FocusedValues' entry must be Optional")
            }
            warnAboutClosure(optional.wrappedType, nil, property, context)
            return [
                """
                private struct \(raw: name): \(raw: key) {
                    typealias Value = \(optional.wrappedType.trimmed)
                }
                """
            ]
        }
        guard let value = property.initialValue else {
            throw Failure("Property missing a default value")
        }
        warnAboutClosure(property.type, value, property, context)
        let type = property.type.map { ": \($0)" } ?? ""
        var check = ""
        // A call may make a new object each time, which the SDK wants to look at.
        if value.is(FunctionCallExprSyntax.self),
            let place = context.location(of: declaration, at: .afterLeadingTrivia, filePathMode: .fileID)
        {
            check = """

                #sourceLocation(file: \(place.file), line: \(place.line))
                private static let _typeCheck: Void = #_SwiftUIEntryTypeCheck(Value.self, macroName: "Entry", propertyName: "\(property.name)")
                #sourceLocation()
                """
        }
        return [
            """
            private struct \(raw: name): \(raw: key) {
                @SwiftUICore.__EntryDefaultValue
                static var defaultValue\(raw: type) = \(value)\(raw: check)
            }
            """
        ]
    }

    public static func expansion(
        of node: AttributeSyntax,
        providingAccessorsOf declaration: some DeclSyntaxProtocol,
        in context: some MacroExpansionContext
    ) throws -> [AccessorDeclSyntax] {
        // The other half of the macro reports what is wrong with the declaration.
        guard let property = try? Property(declaration, macro: "Entry"), !property.isComputed
        else { return [] }
        let name = property.prefixed("__Key_")
        return [
            "get { self[\(raw: name).self] }",
            "set { self[\(raw: name).self] = newValue }",
            "_modify { yield &self[\(raw: name).self] }",
        ]
    }

    private static func warnAboutClosure(
        _ type: TypeSyntax?, _ value: ExprSyntax?, _ property: Property,
        _ context: some MacroExpansionContext
    ) {
        var type = type
        while let inner = type {
            if let optional = inner.as(OptionalTypeSyntax.self) {
                type = optional.wrappedType
            } else if let attributed = inner.as(AttributedTypeSyntax.self) {
                type = attributed.baseType
            } else if let tuple = inner.as(TupleTypeSyntax.self), tuple.elements.count == 1 {
                type = tuple.elements.first?.type
            } else {
                break
            }
        }
        let isClosure =
            type?.is(FunctionTypeSyntax.self) ?? (value?.is(ClosureExprSyntax.self) ?? false)
        guard isClosure else { return }
        let node = property.binding.typeAnnotation.map { Syntax($0.type) }
            ?? property.binding.initializer.map { Syntax($0.value) } ?? Syntax(property.binding)
        let text = "Storing a closure in '@Entry var \(property.name)' may invalidate dependents "
            + "on every update because closures may not be comparable."
        context.diagnose(Diagnostic(node: node, message: Message(message: text, severity: .warning)))
    }
}

public struct EntryDefaultValueMacro: AccessorMacro {
    public static func expansion(
        of node: AttributeSyntax,
        providingAccessorsOf declaration: some DeclSyntaxProtocol,
        in context: some MacroExpansionContext
    ) throws -> [AccessorDeclSyntax] {
        guard let value = try Property(declaration, macro: "Entry").initialValue else {
            throw Failure("Property missing a default value")
        }
        return ["get { \(value) }"]
    }
}

/// The SDK picks this one by the type of an entry. Apple's plugin expands it to nothing.
public struct EntryTypeCheckMacro: ExpressionMacro {
    public static func expansion(
        of node: some FreestandingMacroExpansionSyntax, in context: some MacroExpansionContext
    ) throws -> ExprSyntax { "()" }
}

/// The same for a class.
public struct EntryTypeCheckClassMacro: ExpressionMacro {
    public static func expansion(
        of node: some FreestandingMacroExpansionSyntax, in context: some MacroExpansionContext
    ) throws -> ExprSyntax { "()" }
}

// MARK: - Animatable

/// The properties that `@Animatable` animates: every variable that is stored.
private func animatedProperties(of declaration: some DeclGroupSyntax) -> [PatternBindingSyntax] {
    declaration.memberBlock.members.flatMap { member -> [PatternBindingSyntax] in
        guard let variable = member.decl.as(VariableDeclSyntax.self),
            variable.bindingSpecifier.tokenKind == .keyword(.var),
            !variable.modifiers.contains(where: { $0.name.tokenKind == .keyword(.lazy) }),
            !variable.attributes.contains(where: isAnimatableIgnored)
        else { return [] }
        return variable.bindings.filter { binding in
            guard binding.pattern.is(IdentifierPatternSyntax.self) else { return false }
            guard case .accessors(let accessors) = binding.accessorBlock?.accessors else {
                return binding.accessorBlock == nil
            }
            let observers: [TokenKind] = [.keyword(.willSet), .keyword(.didSet)]
            return accessors.allSatisfy { observers.contains($0.accessorSpecifier.tokenKind) }
        }
    }
}

private func isAnimatableIgnored(_ attribute: AttributeListSyntax.Element) -> Bool {
    let name = attribute.as(AttributeSyntax.self)?.attributeName.trimmedDescription ?? ""
    return ["", "SwiftUI.", "SwiftUICore."].contains { $0 + "AnimatableIgnored" == name }
}

/// Report a macro that does nothing on `declaration`, and offer to take it away.
private func diagnoseUseless(
    _ node: AttributeSyntax, on declaration: some DeclSyntaxProtocol, _ text: String,
    _ severity: DiagnosticSeverity, _ context: some MacroExpansionContext
) {
    let removal = Message(message: "Remove '@\(node.attributeName.trimmed)'", severity: .note)
    let change = FixIt.Change.replace(
        oldNode: Syntax(node), newNode: Syntax(AttributeListSyntax([])))
    context.diagnose(
        Diagnostic(
            node: declaration, message: Message(message: text, severity: severity),
            fixIts: [FixIt(message: removal, changes: [change])]))
}

/// What `@Animatable` tells `#_SwiftUIAnimatableDataProperty`, in the text of an argument.
struct AnimatableContext {
    /// The name of the variable with the data.
    var name: String
    /// A string literal, with its quotes.
    var file: String
    var properties: [(name: String, line: String)]

    /// JSON, as in Apple's plugin.
    var text: String {
        let properties = properties.map { #"{"name":"\#($0.name)","line":"\#($0.line)"}"# }
        let file = file.map { #""\"#.contains($0) ? "\\\($0)" : "\($0)" }.joined()
        return #"{"animatableDataName":"\#(name)","fileName":"\#(file)","#
            + #""varDecls":[\#(properties.joined(separator: ","))]}"#
    }

    init(name: String, file: String, properties: [(name: String, line: String)]) {
        (self.name, self.file, self.properties) = (name, file, properties)
    }

    /// Read what `text` wrote. The strings in it are enough: their order is known.
    init?(_ text: String) {
        var strings: [String] = []
        var current: String?
        var isEscaped = false
        for character in text {
            guard let open = current else {
                if character == "\"" { current = "" }
                continue
            }
            if !isEscaped && character == "\\" {
                isEscaped = true
            } else if !isEscaped && character == "\"" {
                strings.append(open)
                current = nil
            } else {
                current = open + String(character)
                isEscaped = false
            }
        }
        guard strings.count >= 5, strings.count % 4 == 1 else { return nil }
        name = strings[1]
        file = strings[3]
        properties = stride(from: 5, to: strings.count, by: 4).map {
            (name: strings[$0 + 1], line: strings[$0 + 3])
        }
    }
}

public struct AnimatableValuesMacro: MemberMacro, ExtensionMacro {
    public static func expansion(
        of node: AttributeSyntax,
        providingMembersOf declaration: some DeclGroupSyntax,
        conformingTo protocols: [TypeSyntax],
        in context: some MacroExpansionContext
    ) throws -> [DeclSyntax] {
        if declaration.is(ActorDeclSyntax.self) {
            let text = "'@Animatable' macro cannot attach to actors."
            diagnoseUseless(node, on: declaration, text, .error, context)
            return []
        }
        let hasData = declaration.memberBlock.members.contains { member in
            member.decl.as(VariableDeclSyntax.self)?.bindings.contains {
                $0.pattern.trimmedDescription == "animatableData"
            } ?? false
        }
        if hasData {
            let text = "'@Animatable' macro has no effect on types with 'animatableData' property."
            diagnoseUseless(node, on: declaration, text, .warning, context)
            return []
        }
        let properties = animatedProperties(of: declaration)
        guard let first = properties.first else {
            let text = "'@Animatable' macro has no effect; it can only attach to types with "
                + "animatable properties."
            diagnoseUseless(node, on: declaration, text, .error, context)
            return []
        }
        func place(_ binding: PatternBindingSyntax) -> AbstractSourceLocation? {
            context.location(of: binding, at: .afterLeadingTrivia, filePathMode: .filePath)
        }
        let data = AnimatableContext(
            name: context.makeUniqueName("_animatableData").text,
            file: place(first)?.file.description ?? "\"\"",
            properties: properties.map {
                ($0.pattern.trimmedDescription, place($0)?.line.description ?? "1")
            })
        let access = declaration.modifiers.first { modifier in
            modifier.detail == nil
                && ["open", "public", "package", "internal", "fileprivate", "private"]
                    .contains(modifier.name.text)
        }?.name.text
        // A private member of a private type would be too private for the protocol.
        let modifier = access.map { ($0 == "private" ? "fileprivate" : $0) + " " } ?? ""
        return [
            """
            #_SwiftUIAnimatableDataProperty(animatableMacroContext: #"\(raw: data.text)"#, kind: SwiftUICore._animatableMacroKind())
            """,
            """
            \(raw: modifier)nonisolated var animatableData: some VectorArithmetic {
                get { \(raw: data.name) }
                set {
                    nonisolated func inferType<T, U>(_ t: T) -> U { t as! U }
                    \(raw: data.name) = inferType(newValue)
                }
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
        let availability = declaration.attributes
            .filter { $0.as(AttributeSyntax.self)?.attributeName.trimmedDescription == "available" }
            .map { "\($0.trimmed)\n" }.joined()
        return [
            try ExtensionDeclSyntax(
                """
                \(raw: availability)extension \(type.trimmed): nonisolated SwiftUICore.Animatable {}
                """)
        ]
    }
}

public struct AnimatableIgnoredMacro: AccessorMacro {
    public static func expansion(
        of node: AttributeSyntax,
        providingAccessorsOf declaration: some DeclSyntaxProtocol,
        in context: some MacroExpansionContext
    ) throws -> [AccessorDeclSyntax] {
        let outer = context.lexicalContext.first?.asProtocol(WithAttributesSyntax.self)
        let isAnimatable = outer?.attributes.contains { attribute in
            attribute.as(AttributeSyntax.self)?.attributeName.trimmedDescription
                .split(separator: ".").last == "Animatable"
        }
        if isAnimatable != true {
            let text = "'@AnimatableIgnored' macro has no effect outside of an '@Animatable' type."
            diagnoseUseless(node, on: declaration, text, .warning, context)
        }
        return []
    }
}

/// The variable behind `animatableData`. Its closure is only there for the type of it.
private func animatableDataProperty(
    _ node: some FreestandingMacroExpansionSyntax, macro: String,
    value: ([String]) -> String
) throws -> [DeclSyntax] {
    guard let literal = node.arguments.first?.expression.as(StringLiteralExprSyntax.self),
        let text = literal.representedLiteralValue, let data = AnimatableContext(text)
    else { throw Failure("'#\(node.macroName.text)' is only for the use of '@Animatable'") }
    let types = data.properties.map { name, line in
        """
        #sourceLocation(file: \(data.file), line: \(line))
        let \(name) = #_SwiftUIAnimatableProperty(Self[_animatableType: \\.\(name)])
        #sourceLocation()
        """
    }
    return [
        """
        @SwiftUICore.\(raw: macro)
        private nonisolated var \(raw: data.name) = {
            \(raw: types.joined(separator: "\n"))
            return \(raw: value(data.properties.map(\.name)))
        }()
        """
    ]
}

private final class KeyPaths: SyntaxVisitor {
    var names: [String] = []

    override func visit(_ node: KeyPathExprSyntax) -> SyntaxVisitorContinueKind {
        names.append(node.components.trimmedDescription.filter { $0 != "." })
        return .skipChildren
    }
}

/// The names of the properties, from the key paths in the closure of the variable.
private func animatedNames(
    in declaration: some DeclSyntaxProtocol, _ context: some MacroExpansionContext
) -> [String]? {
    let visitor = KeyPaths(viewMode: .sourceAccurate)
    visitor.walk(declaration)
    if visitor.names.isEmpty {
        let text = "'@_AnimatableData' macro did not discover any key paths to animated properties."
        context.diagnose(
            Diagnostic(node: declaration, message: Message(message: text, severity: .error)))
        return nil
    }
    return visitor.names
}

private func animatableAccessors(
    _ names: [String], value: String, places: [String]
) -> [AccessorDeclSyntax] {
    let reads = names.map { "let \($0) = self[_animatableValue: \\.\($0)]" }
    let writes = zip(names, places).map { "self[_animatableValue: \\.\($0)] = newValue\($1)" }
    return [
        "get {\n\(raw: reads.joined(separator: "\n"))\nreturn \(raw: value)\n}",
        "set {\n\(raw: writes.joined(separator: "\n"))\n}",
    ]
}

// iOS 26 and later have a type for any number of values.

private func values(_ names: [String]) -> String {
    "SwiftUICore.AnimatableValues(\(names.joined(separator: ", ")))"
}

public struct AnimatableValuesDataPropertyMacro: DeclarationMacro {
    public static func expansion(
        of node: some FreestandingMacroExpansionSyntax, in context: some MacroExpansionContext
    ) throws -> [DeclSyntax] {
        try animatableDataProperty(node, macro: "_AnimatableData", value: values)
    }
}

public struct AnimatableValuesDataMacro: AccessorMacro {
    public static func expansion(
        of node: AttributeSyntax,
        providingAccessorsOf declaration: some DeclSyntaxProtocol,
        in context: some MacroExpansionContext
    ) throws -> [AccessorDeclSyntax] {
        guard let names = animatedNames(in: declaration, context) else { return [] }
        let places = names.count == 1 ? [".value"] : names.indices.map { ".value.\($0)" }
        return animatableAccessors(names, value: values(names), places: places)
    }
}

// The versions before have pairs, and pairs of pairs.

/// `alone` is what follows a value that is next to a pair.
private func pairs(_ names: ArraySlice<String>, alone: String) -> String {
    if names.count == 1 { return names.first! + alone }
    let half = names.startIndex + names.count / 2
    // Two values are as they are: `AnimatablePair` takes two types too.
    let alone = names.count == 2 ? "" : alone
    let (first, second) = (names[..<half], names[half...])
    return "SwiftUICore.AnimatablePair(\(pairs(first, alone: alone)), \(pairs(second, alone: alone)))"
}

/// Where in the pairs each value is.
private func pairPlaces(_ count: Int) -> [String] {
    if count == 1 { return [""] }
    return pairPlaces(count / 2).map { ".first" + $0 }
        + pairPlaces(count - count / 2).map { ".second" + $0 }
}

public struct AnimatablePairDataPropertyMacro: DeclarationMacro {
    public static func expansion(
        of node: some FreestandingMacroExpansionSyntax, in context: some MacroExpansionContext
    ) throws -> [DeclSyntax] {
        try animatableDataProperty(node, macro: "_AnimatablePairData") {
            pairs($0[...], alone: ".zero")
        }
    }
}

public struct AnimatablePairDataMacro: AccessorMacro {
    public static func expansion(
        of node: AttributeSyntax,
        providingAccessorsOf declaration: some DeclSyntaxProtocol,
        in context: some MacroExpansionContext
    ) throws -> [AccessorDeclSyntax] {
        guard let names = animatedNames(in: declaration, context) else { return [] }
        return animatableAccessors(
            names, value: pairs(names[...], alone: ""), places: pairPlaces(names.count))
    }
}

/// The SDK picks this one for a property that can be animated, and the next for any other.
public struct AnimatablePropertyMacro: ExpressionMacro {
    public static func expansion(
        of node: some FreestandingMacroExpansionSyntax, in context: some MacroExpansionContext
    ) throws -> ExprSyntax {
        guard let type = node.arguments.first?.expression else {
            throw Failure("'#\(node.macroName.text)' needs a type")
        }
        return type.trimmed
    }
}

public struct InvalidAnimatablePropertyMacro: ExpressionMacro {
    public static func expansion(
        of node: some FreestandingMacroExpansionSyntax, in context: some MacroExpansionContext
    ) throws -> ExprSyntax {
        let notes = [
            "Mark this property with '@AnimatableIgnored'.",
            "Conform the type of this property to 'Animatable' or 'VectorArithmetic'.",
        ]
        context.diagnose(
            Diagnostic(
                node: node,
                message: Message(
                    message: "Cannot automatically synthesize 'animatableData'.", severity: .error),
                notes: notes.map {
                    Note(node: Syntax(node), message: Message(message: $0, severity: .note))
                }))
        return "EmptyAnimatableData.self"
    }
}

// MARK: - Base64

/// Foundation has this, but the plugin would load all of it for two short functions.
enum Base64 {
    private static let alphabet = Array(
        "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/".utf8)

    static func encode(_ text: String) -> String {
        let bytes = Array(text.utf8)
        var out: [UInt8] = []
        for start in stride(from: 0, to: bytes.count, by: 3) {
            let group = bytes[start..<min(start + 3, bytes.count)]
            let bits = group.reduce(0) { $0 << 8 | Int($1) } << (8 * (3 - group.count))
            for place in 0..<4 {
                let digit = alphabet[bits >> (18 - 6 * place) & 63]
                out.append(place <= group.count ? digit : UInt8(ascii: "="))
            }
        }
        return String(decoding: out, as: UTF8.self)
    }

    static func decode(_ text: String) -> String? {
        var (out, bits, count): ([UInt8], Int, Int) = ([], 0, 0)
        for character in text.utf8 where character != UInt8(ascii: "=") {
            guard let digit = alphabet.firstIndex(of: character) else { return nil }
            bits = (bits << 6 | digit) & 0xFFFFFF
            count += 6
            if count >= 8 {
                count -= 8
                out.append(UInt8(bits >> count & 0xFF))
            }
        }
        return String(decoding: out, as: UTF8.self)
    }
}
