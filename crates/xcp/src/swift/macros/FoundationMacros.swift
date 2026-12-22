// `#Predicate`, `#Expression` and `#bundle`, for a host that cannot load Apple's plugin.
//
// The Swift toolchain has a plugin for them too. On Linux, what it writes names the module
// `FoundationEssentials`, which the SDK does not have: there everything is in `Foundation`. So
// this plugin asks that one, and changes the name of the module.

import Glibc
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
    // `xcp` writes `toolchainPlugin`, the path of the library, when it compiles this file.
    guard let library = dlopen(toolchainPlugin, RTLD_LAZY | RTLD_LOCAL),
        let address = dlsym(library, symbol)
    else { throw Failure("the Swift toolchain has no \(toolchainPlugin) with this macro") }
    typealias Accessor = @convention(c) (Int) -> UnsafeRawPointer
    let metadata = unsafeBitCast(address, to: Accessor.self)(0)
    guard let type = unsafeBitCast(metadata, to: Any.Type.self) as? any ExpressionExpander.Type else {
        throw Failure("\(toolchainPlugin) has another kind of macro than this version of xcp knows")
    }
    return type
}

private final class ModuleRenamer: SyntaxRewriter {
    override func visit(_ token: TokenSyntax) -> TokenSyntax {
        guard token.tokenKind == .identifier("FoundationEssentials") else { return token }
        return token.with(\.tokenKind, .identifier("Foundation"))
    }
}

private func expand(
    _ symbol: String, _ node: some FreestandingMacroExpansionSyntax,
    _ context: some MacroExpansionContext
) throws -> ExprSyntax {
    let expansion = try original(symbol).expansion(of: node, in: context)
    return ModuleRenamer().rewrite(expansion).cast(ExprSyntax.self)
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
