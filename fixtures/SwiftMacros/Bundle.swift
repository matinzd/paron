import Foundation

#if os(Linux)
// Only Apple's Foundation declares it.
@freestanding(expression) macro bundle() -> Bundle =
    #externalMacro(module: "FoundationMacros", type: "BundleMacro")
#endif

func f() {
    _ = #bundle
}
