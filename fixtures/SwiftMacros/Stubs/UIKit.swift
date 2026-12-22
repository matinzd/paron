import DeveloperToolsSupport

public struct UIColor { public static let red = UIColor() }
@MainActor open class UIView {
    public init() {}
    public var backgroundColor: UIColor?
}
@MainActor open class UIViewController {
    public init() {}
    public var view = UIView()
}

extension Preview {
    @MainActor public init(
        _ name: String? = nil, traits: PreviewTrait<ViewTraits>...,
        body: @escaping @MainActor () -> UIView
    ) { self.init() }
    @MainActor public init(
        _ name: String? = nil, traits: PreviewTrait<ViewTraits>...,
        body: @escaping @MainActor () -> UIViewController
    ) { self.init() }
}
@freestanding(declaration)
public macro Preview(
    _ name: String? = nil, traits: PreviewTrait<Preview.ViewTraits>...,
    @PreviewMacroBodyBuilder<UIView> body: @escaping @MainActor () -> UIView
) = #externalMacro(module: "PreviewsMacros", type: "KitViewMacro")
@freestanding(declaration)
public macro Preview(
    _ name: String? = nil, traits: PreviewTrait<Preview.ViewTraits>...,
    @PreviewMacroBodyBuilder<UIViewController> body: @escaping @MainActor () -> UIViewController
) = #externalMacro(module: "PreviewsMacros", type: "KitViewMacro")
