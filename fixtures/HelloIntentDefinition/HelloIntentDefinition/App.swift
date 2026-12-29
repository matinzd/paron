import Intents
import SwiftUI

final class OrderHandler: NSObject, OrderDrinkIntentHandling {
    static let drinks = [Drink(identifier: "tea", display: "Tea"), Drink(identifier: "juice", display: "Juice")]

    func provideDrinkOptionsCollection(for intent: OrderDrinkIntent) async throws -> INObjectCollection<Drink> {
        INObjectCollection(items: Self.drinks)
    }

    func resolveDrink(for intent: OrderDrinkIntent) async -> DrinkResolutionResult {
        intent.drink.map { .success(with: $0) } ?? .disambiguation(with: Self.drinks)
    }

    func resolveSize(for intent: OrderDrinkIntent) async -> SizeResolutionResult {
        .success(with: intent.size == .unknown ? .small : intent.size)
    }

    func resolveCount(for intent: OrderDrinkIntent) async -> OrderDrinkCountResolutionResult {
        guard let count = intent.count?.intValue else { return .needsValue() }
        return count > 5 ? .unsupported(forReason: .soldOut) : .success(with: count)
    }

    func handle(intent: OrderDrinkIntent) async -> OrderDrinkIntentResponse {
        guard let drink = intent.drink else { return OrderDrinkIntentResponse(code: .closed, userActivity: nil) }
        return .success(drink: drink, minutes: 3)
    }
}

/// What the system knows about the intent comes from the compiled definition.
func report() async -> String {
    let intent = OrderDrinkIntent()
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
