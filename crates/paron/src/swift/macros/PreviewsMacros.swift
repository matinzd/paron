// `#Preview` and `@Previewable`, for a host that cannot load Apple's plugin.
//
// Every SwiftUI file that Xcode writes ends with a `#Preview`, and it is compiled into the
// app. See `SwiftUIMacros.swift` for how the expansions were found.

import SwiftSyntax
import SwiftSyntaxBuilder
import SwiftSyntaxMacros

struct Failure: Error, CustomStringConvertible {
    let description: String
    init(_ description: String) { self.description = description }
}

extension DeclarationMacro {
    /// An `@available` on a preview is for its content, and not for the registry.
    public static var propagateFreestandingMacroAttributes: Bool { false }
}

/// How the closure with the content of a preview is rewritten.
enum Content {
    case swiftUI
    /// A `UIView` or a `UIViewController`.
    case kit
    /// A widget, or a preview with arguments.
    case asWritten
}

/// The registry that Xcode looks for, with the call of `Preview` in it.
func registry(
    of node: some FreestandingMacroExpansionSyntax, _ content: Content,
    in context: some MacroExpansionContext
) throws -> [DeclSyntax] {
    guard let location = context.location(of: node.pound, at: .afterLeadingTrivia, filePathMode: .fileID)
    else { throw Failure("'#Preview' has no place in a file") }
    let name = context.makeUniqueName("PreviewRegistry")
    var preview = "\(try call(node, content))"
    if let platforms = newerPlatforms(of: node) {
        preview = """
            if #available(\(platforms), *) {
                \(preview)
            } else {
                throw DeveloperToolsSupport.PreviewUnavailable()
            }
            """
    }
    return [
        """
        @available(iOS 17.0, macOS 14.0, tvOS 17.0, visionOS 1.0, watchOS 10.0, *)
        nonisolated struct \(name): DeveloperToolsSupport.PreviewRegistry {
            static var fileID: String {
                \(location.file)
            }
            static var line: Int {
                \(location.line)
            }
            static var column: Int {
                \(location.column)
            }

            @MainActor static func makePreview() throws -> DeveloperToolsSupport.Preview {
                \(raw: preview)
            }
        }
        """
    ]
}

private func call(_ node: some FreestandingMacroExpansionSyntax, _ content: Content) throws
    -> FunctionCallExprSyntax
{
    var arguments = node.arguments
    var trailing = node.trailingClosure
    if let closure = trailing {
        trailing = try rewrite(closure, content)
    } else if let index = arguments.firstIndex(where: { $0.label?.text == "body" }),
        let closure = arguments[index].expression.as(ClosureExprSyntax.self)
    {
        arguments[index].expression = ExprSyntax(try rewrite(closure, content))
    }
    let hasParentheses = !arguments.isEmpty || trailing == nil
    return FunctionCallExprSyntax(
        calledExpression: "DeveloperToolsSupport.Preview" as ExprSyntax,
        leftParen: hasParentheses ? .leftParenToken() : nil,
        arguments: arguments,
        rightParen: hasParentheses ? .rightParenToken() : nil,
        trailingClosure: trailing?.with(\.leadingTrivia, .space),
        additionalTrailingClosures: node.additionalTrailingClosures)
}

private func rewrite(_ closure: ClosureExprSyntax, _ content: Content) throws -> ClosureExprSyntax {
    var closure = closure
    let statements = closure.statements
    if case .asWritten = content { return closure }

    // The properties with `@Previewable` become properties of a view around the content.
    let previewable = statements.compactMap { statement -> VariableDeclSyntax? in
        guard let variable = statement.item.as(VariableDeclSyntax.self) else { return nil }
        return variable.attributes.contains(where: isPreviewable) ? variable : nil
    }
    if case .swiftUI = content, !previewable.isEmpty {
        let properties = previewable.map { variable -> String in
            let others = variable.attributes.filter { !isPreviewable($0) }
            return "\(variable.with(\.attributes, others).trimmed)"
        }
        let rest = statements.filter { statement in
            guard let variable = statement.item.as(VariableDeclSyntax.self) else { return true }
            return !previewable.contains(variable)
        }
        closure.statements = """
            struct __P_Previewable_Transform_Wrapper: SwiftUI.View {
                \(raw: properties.joined(separator: "\n"))

                var body: some SwiftUI.View {
                    \(rest.trimmed)
                }
            }
            return __P_Previewable_Transform_Wrapper()
            """
        return closure
    }
    switch content {
    case .swiftUI:
        closure.statements = """
            func __b_buildView(@SwiftUI.ViewBuilder body: () -> any SwiftUI.View) -> any SwiftUI.View {
                body()
            }
            return __b_buildView {
                \(statements.trimmed)
            }
            """
    case .kit:
        closure.statements = """
            @resultBuilder struct __B_Builder<Content> {
                static func buildBlock(_ content: Content) -> Content {
                    content
                }
            }
            func __b_buildContent<Content>(@__B_Builder<Content> build: () -> Content) -> Content {
                build()
            }
            return __b_buildContent {
                \(statements.trimmed)
            }
            """
    case .asWritten:
        break
    }
    return closure
}

private func isPreviewable(_ attribute: AttributeListSyntax.Element) -> Bool {
    guard case .attribute(let attribute) = attribute else { return false }
    return attribute.attributeName.trimmedDescription.split(separator: ".").last == "Previewable"
}

/// The platforms of an `@available` on the preview that are newer than previews are.
private func newerPlatforms(of node: some FreestandingMacroExpansionSyntax) -> String? {
    let first = ["iOS": 17, "macOS": 14, "tvOS": 17, "visionOS": 1, "watchOS": 10]
    guard let attributes = node.as(MacroExpansionDeclSyntax.self)?.attributes else { return nil }
    var platforms: [String] = []
    for case .attribute(let attribute) in attributes {
        guard case .availability(let arguments) = attribute.arguments else { continue }
        for case .availabilityVersionRestriction(let platform) in arguments.map(\.argument) {
            guard let version = platform.version else { continue }
            let major = Int(version.major.text) ?? 0
            let minor = version.components.first?.number.text ?? "0"
            let isNewer = (major, Int(minor) ?? 0) > (first[platform.platform.text] ?? 0, 0)
            if isNewer { platforms.append("\(platform.platform.text) \(major).\(minor)") }
        }
    }
    return platforms.isEmpty ? nil : platforms.joined(separator: ", ")
}

public struct SwiftUIView: DeclarationMacro {
    public static func expansion(
        of node: some FreestandingMacroExpansionSyntax, in context: some MacroExpansionContext
    ) throws -> [DeclSyntax] {
        try registry(of: node, .swiftUI, in: context)
    }
}

public struct KitViewMacro: DeclarationMacro {
    public static func expansion(
        of node: some FreestandingMacroExpansionSyntax, in context: some MacroExpansionContext
    ) throws -> [DeclSyntax] {
        try registry(of: node, .kit, in: context)
    }
}

/// The previews of WidgetKit.
public struct Common: DeclarationMacro {
    public static func expansion(
        of node: some FreestandingMacroExpansionSyntax, in context: some MacroExpansionContext
    ) throws -> [DeclSyntax] {
        try registry(of: node, .asWritten, in: context)
    }
}

/// The previews of a `UIView` with `arguments:`.
public struct PreviewCommonGroup: DeclarationMacro {
    public static func expansion(
        of node: some FreestandingMacroExpansionSyntax, in context: some MacroExpansionContext
    ) throws -> [DeclSyntax] {
        try registry(of: node, .asWritten, in: context)
    }
}

/// The previews of a SwiftUI view with `arguments:`.
public struct SwiftUIViewGroup_1: DeclarationMacro {
    public static func expansion(
        of node: some FreestandingMacroExpansionSyntax, in context: some MacroExpansionContext
    ) throws -> [DeclSyntax] {
        try registry(of: node, .asWritten, in: context)
    }
}

/// `#Preview` reads this attribute. Alone it does nothing.
public struct Previewable: PeerMacro {
    public static func expansion(
        of node: AttributeSyntax,
        providingPeersOf declaration: some DeclSyntaxProtocol,
        in context: some MacroExpansionContext
    ) throws -> [DeclSyntax] {
        []
    }
}
