// `#Predicate`, `#Expression` and `#bundle`, for a host that cannot load Apple's plugin.
//
// The Swift toolchain has a plugin for them too. On Linux, what it writes names the module
// `FoundationEssentials`, which the SDK does not have: there everything is in `Foundation`. So
// this plugin asks that one, and changes the name of the module.

import Glibc
import SwiftDiagnostics
import SwiftSyntax
import SwiftSyntaxBuilder
import SwiftSyntaxMacros

struct Failure: Error, CustomStringConvertible {
    let description: String
    init(_ description: String) { self.description = description }
}

/// One of the macros here has the same name as the protocol.
public typealias ExpressionExpander = SwiftSyntaxMacros.ExpressionMacro

/// A macro of the toolchain's plugin. `symbol` is the function that gives its type.
private func original(_ symbol: String) throws -> any ExpressionExpander.Type {
    // `paron` writes `toolchainPlugin`, the path of the library, when it compiles this file.
    guard let library = dlopen(toolchainPlugin, RTLD_LAZY | RTLD_LOCAL),
        let address = dlsym(library, symbol)
    else { throw Failure("the Swift toolchain has no \(toolchainPlugin) with this macro") }
    typealias Accessor = @convention(c) (Int) -> UnsafeRawPointer
    let metadata = unsafeBitCast(address, to: Accessor.self)(0)
    guard let type = unsafeBitCast(metadata, to: Any.Type.self) as? any ExpressionExpander.Type else {
        throw Failure("\(toolchainPlugin) has another kind of macro than this version of paron knows")
    }
    return type
}

private final class ModuleRenamer: SyntaxRewriter {
    override func visit(_ token: TokenSyntax) -> TokenSyntax {
        guard token.tokenKind == .identifier("FoundationEssentials") else { return token }
        return token.with(\.tokenKind, .identifier("Foundation"))
    }
}

/// The functions on strings that only Apple's plugin accepts. All take one argument.
private let localized = ["localizedStandardContains", "localizedCompare", "caseInsensitiveCompare"]

private let marker = "_paron_"

/// Write `a.localizedCompare(b)` as `a.contains(b).contains(_paron_localizedCompare)`, which the
/// toolchain's plugin accepts.
private final class LocalizedHider: SyntaxRewriter {
    var found = false

    override func visit(_ node: FunctionCallExprSyntax) -> ExprSyntax {
        let node = super.visit(node).cast(FunctionCallExprSyntax.self)
        guard var member = node.calledExpression.as(MemberAccessExprSyntax.self),
            localized.contains(member.declName.baseName.text), node.arguments.count == 1,
            node.arguments.first?.label == nil, node.trailingClosure == nil
        else { return ExprSyntax(node) }
        found = true
        let name = member.declName.baseName.text
        member.declName.baseName = .identifier("contains")
        let call = node.with(\.calledExpression, ExprSyntax(member)).with(\.trailingTrivia, [])
        return "\(call).contains(\(raw: marker + name))\(node.trailingTrivia)"
    }
}

/// Put the names back: the call around has the name of the function as its last argument.
private final class LocalizedRestorer: SyntaxRewriter {
    override func visit(_ node: FunctionCallExprSyntax) -> ExprSyntax {
        guard let last = node.arguments.last?.expression.as(FunctionCallExprSyntax.self),
            let name = last.arguments.first?.expression.trimmedDescription, name.hasPrefix(marker),
            var call = node.arguments.first?.expression.as(FunctionCallExprSyntax.self),
            var member = call.calledExpression.as(MemberAccessExprSyntax.self)
        else { return super.visit(node) }
        member.declName.baseName = .identifier("build_" + name.dropFirst(marker.count))
        call.calledExpression = ExprSyntax(member)
        return super.visit(call)
    }
}

private func expand(
    _ symbol: String, _ node: some FreestandingMacroExpansionSyntax,
    _ context: some MacroExpansionContext
) throws -> ExprSyntax {
    let macro = try original(symbol)
    let hider = LocalizedHider()
    let hidden = hider.rewrite(node).cast(MacroExpansionExprSyntax.self)
    let expansion: ExprSyntax
    do {
        expansion = hider.found
            ? try macro.expansion(of: hidden, in: context)
            : try macro.expansion(of: node, in: context)
    } catch where hider.found {
        // The errors must have their places, which only the code of the user has.
        do {
            return try macro.expansion(of: node, in: context)
        } catch let error as DiagnosticsError {
            let others = error.diagnostics.filter { diagnostic in
                !localized.contains { diagnostic.message.contains("\($0)(") }
            }
            throw others.isEmpty ? error : DiagnosticsError(diagnostics: others)
        }
    }
    let restored = LocalizedRestorer().rewrite(expansion)
    return ModuleRenamer().rewrite(restored).cast(ExprSyntax.self)
}

public struct PredicateMacro: ExpressionExpander {
    public static func expansion(
        of node: some FreestandingMacroExpansionSyntax, in context: some MacroExpansionContext
    ) throws -> ExprSyntax { try expand("$s16FoundationMacros14PredicateMacroVMa", node, context) }
}

public struct ExpressionMacro: ExpressionExpander {
    public static func expansion(
        of node: some FreestandingMacroExpansionSyntax, in context: some MacroExpansionContext
    ) throws -> ExprSyntax { try expand("$s16FoundationMacros15ExpressionMacroVMa", node, context) }
}

public struct BundleMacro: ExpressionExpander {
    public static func expansion(
        of node: some FreestandingMacroExpansionSyntax, in context: some MacroExpansionContext
    ) throws -> ExprSyntax { try expand("$s16FoundationMacros11BundleMacroVMa", node, context) }
}
