// What the expansion of `#Preview` needs.
public struct PreviewTrait<T> {}
public struct Preview {
    public struct ViewTraits {}
    public init() {}
}
extension PreviewTrait where T == Preview.ViewTraits {
    public static var portrait: Self { Self() }
    public static var landscapeLeft: Self { Self() }
    public static var sizeThatFitsLayout: Self { Self() }
}
public struct PreviewUnavailable: Error { public init() {} }
public protocol PreviewRegistry {
    static var fileID: String { get }
    static var line: Int { get }
    static var column: Int { get }
    @MainActor static func makePreview() throws -> Preview
}
@resultBuilder public struct PreviewMacroBodyBuilder<Content> {
    public static func buildBlock(_ content: Content) -> Content { content }
}
