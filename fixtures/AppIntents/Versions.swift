// The versions of the systems that have an intent.
import AppIntents

@available(iOS 17.2, *)
struct Intent1: AppIntent {
    static let title: LocalizedStringResource = "Intent"
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 18, macOS 15, *)
struct Intent2: AppIntent {
    static let title: LocalizedStringResource = "Intent"
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 17.0, macOS 14, *)
struct Intent3: AppIntent {
    static let title: LocalizedStringResource = "Intent"
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 16, macOS 14, *)
struct Intent4: AppIntent {
    static let title: LocalizedStringResource = "Intent"
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 16.1, macOS 14, watchOS 9, *)
struct Intent5: AppIntent {
    static let title: LocalizedStringResource = "Intent"
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 17.4, macOS 13, *)
struct Intent6: AppIntent {
    static let title: LocalizedStringResource = "Intent"
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 17.1, macOS 14.1, watchOS 10.1, tvOS 17.1, *)
struct Intent7: AppIntent {
    static let title: LocalizedStringResource = "Intent"
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 17, macOS 14.0, watchOS 10, tvOS 17, visionOS 1, *)
struct Intent8: AppIntent {
    static let title: LocalizedStringResource = "Intent"
    func perform() async throws -> some IntentResult { .result() }
}

@available(macOS 14, tvOS 17, *)
struct Intent9: AppIntent {
    static let title: LocalizedStringResource = "Intent"
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 17.0.1, macOS 14.1.2, *)
struct Intent10: AppIntent {
    static let title: LocalizedStringResource = "Intent"
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 17.10, *)
struct Intent11: AppIntent {
    static let title: LocalizedStringResource = "Intent"
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS, introduced: 18, deprecated: 19, obsoleted: 26, message: "Old")
struct Intent12: AppIntent {
    static let title: LocalizedStringResource = "Intent"
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 17.0, *)
@available(iOS, deprecated: 18)
@available(macOS, unavailable)
struct Intent13: AppIntent {
    static let title: LocalizedStringResource = "Intent"
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS, unavailable)
struct Intent14: AppIntent {
    static let title: LocalizedStringResource = "Intent"
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS, deprecated)
struct Intent15: AppIntent {
    static let title: LocalizedStringResource = "Intent"
    func perform() async throws -> some IntentResult { .result() }
}

@available(*, unavailable)
struct Intent16: AppIntent {
    static let title: LocalizedStringResource = "Intent"
    func perform() async throws -> some IntentResult { .result() }
}

@available(*, deprecated, message: "Old")
struct Intent17: AppIntent {
    static let title: LocalizedStringResource = "Intent"
    func perform() async throws -> some IntentResult { .result() }
}

@available(macCatalyst 18, iOSApplicationExtension 18, *)
struct Intent18: AppIntent {
    static let title: LocalizedStringResource = "Intent"
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 18, macOS 15, *)
@available(iOS 17.1, macOS 14.1, *)
struct Intent19: AppIntent {
    static let title: LocalizedStringResource = "Intent"
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 17.1, macOS 14.1, *)
@available(iOS 18, macOS 15, *)
struct Intent20: AppIntent {
    static let title: LocalizedStringResource = "Intent"
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 17.1, macOS 15, *)
@available(iOS, introduced: 17.4, deprecated: 18)
struct Intent21: AppIntent {
    static let title: LocalizedStringResource = "Intent"
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 17.10, *)
@available(iOS 17.2, *)
struct Intent22: AppIntent {
    static let title: LocalizedStringResource = "Intent"
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 17.0.1, *)
@available(iOS 18, *)
struct Intent23: AppIntent {
    static let title: LocalizedStringResource = "Intent"
    func perform() async throws -> some IntentResult { .result() }
}
