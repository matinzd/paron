import Intents
import SwiftUI

final class OrderHandler: NSObject, HIDOrderDrinkIntentHandling {
    static let drinks = [HIDDrink(identifier: "tea", display: "Tea"), HIDDrink(identifier: "juice", display: "Juice")]

    func provideDrinkOptionsCollection(for intent: HIDOrderDrinkIntent) async throws -> INObjectCollection<HIDDrink> {
        INObjectCollection(items: Self.drinks)
    }

    func resolveDrink(for intent: HIDOrderDrinkIntent) async -> HIDDrinkResolutionResult {
        intent.drink.map { .success(with: $0) } ?? .disambiguation(with: Self.drinks)
    }

    func resolveSize(for intent: HIDOrderDrinkIntent) async -> HIDSizeResolutionResult {
        .success(with: intent.size == .unknown ? .small : intent.size)
    }

    func resolveCount(for intent: HIDOrderDrinkIntent) async -> HIDOrderDrinkCountResolutionResult {
        guard let count = intent.count?.intValue else { return .needsValue() }
        return count > 5 ? .unsupported(forReason: .soldOut) : .success(with: count)
    }

    func handle(intent: HIDOrderDrinkIntent) async -> HIDOrderDrinkIntentResponse {
        guard let drink = intent.drink else { return HIDOrderDrinkIntentResponse(code: .closed, userActivity: nil) }
        return .success(drink: drink, minutes: 3)
    }
}

/// What the system knows about the intent comes from the compiled definition.
func report() async -> String {
    let intent = HIDOrderDrinkIntent()
    intent.drink = OrderHandler.drinks[0]
    intent.drink?.price = 2.5
    intent.size = .large
    intent.count = 2
    let response = await OrderHandler().handle(intent: intent)
    let result = await OrderHandler().resolveCount(for: intent)
    return [
        intent.intentDescription ?? "no description",
        INShortcut(intent: intent) == nil ? "no shortcut" : "shortcut",
        "price \(intent.drink?.price ?? 0), size \(intent.size.rawValue), count \(intent.count ?? 0)",
        "response \(response.code.rawValue): \(response.minutes ?? 0) minutes",
        "result \(type(of: result))",
    ].joined(separator: "\n")
}

@main
struct HelloIntentDefinitionApp: App {
    @State private var text = ""

    var body: some Scene {
        WindowGroup {
            Text(verbatim: text).task { text = await report() }
        }
    }
}
