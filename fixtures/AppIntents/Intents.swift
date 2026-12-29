// What the description of an intent says about the intent itself.
import AppIntents
import SwiftUI

struct Smallest: AppIntent {
    static let title: LocalizedStringResource = "Smallest"
    func perform() async throws -> some IntentResult { .result() }
}

struct Flags: AppIntent {
    static var title: LocalizedStringResource { "Fl\"a\\gs\n" }
    static let description: IntentDescription? = "It is \"plain\"."
    static let openAppWhenRun: Bool = true
    static let isDiscoverable = false
    static let authenticationPolicy: IntentAuthenticationPolicy = .requiresAuthentication
    static let persistentIdentifier = "flags.of.an.intent"
    static let mine = 5
    @Dependency var store: Int
    @AppStorage("x") var stored = 1
    let note = "x"
    init() {}
    func perform() async throws -> some IntentResult { .result() }
}

struct Policies: AppIntent {
    static let title: LocalizedStringResource = "Policies"
    static let openAppWhenRun = false
    static let isDiscoverable = true
    static let authenticationPolicy = IntentAuthenticationPolicy.alwaysAllowed
    func perform() async throws -> some IntentResult { .result() }
}

struct Texts: AppIntent {
    static let title = LocalizedStringResource(
        "key", defaultValue: "Value \(1)", table: "Table", locale: Locale(identifier: "de"),
        comment: "For the translators")
    static let description = IntentDescription(
        LocalizedStringResource("long", defaultValue: "A long text"),
        categoryName: LocalizedStringResource("category", bundle: Bundle.main),
        searchKeywords: ["one", LocalizedStringResource("two", table: "Other")],
        resultValueName: "Result")
    static let authenticationPolicy = IntentAuthenticationPolicy.requiresLocalDeviceAuthentication
    func perform() async throws -> some IntentResult { .result() }
}

struct Lines: AppIntent {
    static let title: LocalizedStringResource = """
        a \("b")
        "c" \u{1F600} é
        """
    static let description: IntentDescription? = nil
    func perform() async throws -> some IntentResult { .result() }
}

struct Literal: AppIntent {
    static let title = LocalizedStringResource(stringLiteral: "Literal")
    static let description = IntentDescription("Text", resultValueName: nil)
    func perform() async throws -> some IntentResult { .result() }
}

enum Outer {
    struct Nested: SystemIntent {
        static let title: LocalizedStringResource = "Nested"
        func perform() async throws -> some IntentResult { .result() }
    }
}

final class Reference: AppIntent {
    required init() {}
    class var title: LocalizedStringResource { "Reference" }
    func perform() async throws -> some IntentResult { .result() }
}

// The results of an intent.

struct Nothing: AppIntent {
    static let title: LocalizedStringResource = "Nothing"
    func perform() async throws -> IntentResultContainer<Never, Never, Never, Never> { .result() }
}

struct FullValue: AppIntent {
    static let title: LocalizedStringResource = "Full value"
    func perform() async throws -> IntentResultContainer<Set<String>, Never, Never, Never> {
        .result(value: [])
    }
}

struct FullEverything: AppIntent {
    static let title: LocalizedStringResource = "Full everything"
    func perform() async throws -> IntentResultContainer<
        Measurement<UnitLength>?, Nothing, Text, IntentDialog
    > { fatalError() }
}

struct FullDialog: AppIntent {
    static let title: LocalizedStringResource = "Full dialog"
    func perform() async throws -> IntentResultContainer<Never, Never, Never, IntentDialog> {
        .result(dialog: "Now")
    }
}

struct Everything: AppIntent {
    static let title: LocalizedStringResource = "Everything"
    func perform() async throws -> some ReturnsValue<Date> & ProvidesDialog & ShowsSnippetView {
        .result(value: .now, dialog: "Now", view: Text("Now"))
    }
}

struct Opens: AppIntent {
    static let title: LocalizedStringResource = "Opens"
    func perform() async throws -> some ReturnsValue<Int?> & OpensIntent {
        .result(value: 1, opensIntent: Smallest())
    }
}

struct Many: AppIntent {
    static let title: LocalizedStringResource = "Many"
    func perform() async throws -> some ReturnsValue<[String]> { .result(value: ["a"]) }
}

struct ManyOrNone: AppIntent {
    static let title: LocalizedStringResource = "Many or none"
    func perform() async throws -> some ReturnsValue<[URL?]> { .result(value: []) }
}
