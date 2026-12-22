public struct Greeting {
    public let text: String

    public init(to name: String) {
        text = prefix + name
    }
}
