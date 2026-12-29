#if canImport(Intents)
import Intents
@available(iOS, introduced: 12.0, deprecated: 12.0, message: "SayQuiet is deprecated. Please use Quiet instead. You can update this by tapping the warning icon next to this enum in the Intent Definition file", renamed: "Quiet")
@available(watchOS, introduced: 5.0, deprecated: 5.0, message: "SayQuiet is deprecated. Please use Quiet instead. You can update this by tapping the warning icon next to this enum in the Intent Definition file", renamed: "Quiet")
@objc public enum SayQuiet: Int {
    case `unknown` = 0
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(SayIntent)
public class SayIntent: INIntent {
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(SayIntentHandling)
public protocol SayIntentHandling: NSObjectProtocol {
    @available(*, renamed: "handle(intent:)")
    @objc(handleSay:completion:)
    func handle(intent: SayIntent, completion: @escaping (SayIntentResponse) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(handleSay:completion:)
    func handle(intent: SayIntent) async -> SayIntentResponse
    @available(*, renamed: "confirm(intent:)")
    @objc(confirmSay:completion:)
    optional func confirm(intent: SayIntent, completion: @escaping (SayIntentResponse) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(confirmSay:completion:)
    optional func confirm(intent: SayIntent) async -> SayIntentResponse
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc public enum SayIntentResponseCode: Int {
    case unspecified = 0
    case ready
    case continueInApp
    case inProgress
    case success
    case failure
    case failureRequiringAppLaunch
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    case later = 100
    case placeOnly
    case nothing
    case amountOnly
    case withAmount
    case textAndAmount
    case text
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(SayIntentResponse)
public class SayIntentResponse: INIntentResponse {
    @available(iOS 12.0, macOS 12.0, watchOS 5.0, *)
    @NSManaged public var amount: INCurrencyAmount?
    @NSManaged public var text: String?
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @NSManaged public var flag: NSNumber?
    @NSManaged public var place: AppPlace?
    @NSManaged public var quiet: SayQuiet
    @objc public fileprivate(set) var code: SayIntentResponseCode = .unspecified
    @objc(initWithCode:userActivity:)
    public convenience init(code: SayIntentResponseCode, userActivity: NSUserActivity?) {
        self.init()
        self.code = code
        self.userActivity = userActivity
    }
    @available(iOS 12.0, macOS 12.0, watchOS 5.0, *)
    @objc(successIntentResponseWithAmount:text:)
    public static func success(amount: INCurrencyAmount, text: String) -> SayIntentResponse {
        let intentResponse = SayIntentResponse(code: .success, userActivity: nil)
        intentResponse.amount = amount
        intentResponse.text = text
        return intentResponse
    }
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(laterIntentResponseWithPlace:text:flag:)
    public static func later(place: AppPlace, text: String, flag: NSNumber) -> SayIntentResponse {
        let intentResponse = SayIntentResponse(code: .later, userActivity: nil)
        intentResponse.place = place
        intentResponse.text = text
        intentResponse.place = place
        intentResponse.flag = flag
        return intentResponse
    }
    @objc(placeOnlyIntentResponseWithPlace:)
    public static func placeOnly(place: AppPlace) -> SayIntentResponse {
        let intentResponse = SayIntentResponse(code: .placeOnly, userActivity: nil)
        intentResponse.place = place
        return intentResponse
    }
    @available(iOS 12.0, macOS 12.0, watchOS 5.0, *)
    @objc(amountOnlyIntentResponseWithText:amount:)
    public static func amountOnly(text: String, amount: INCurrencyAmount) -> SayIntentResponse {
        let intentResponse = SayIntentResponse(code: .amountOnly, userActivity: nil)
        intentResponse.text = text
        intentResponse.amount = amount
        return intentResponse
    }
    @available(iOS 12.0, macOS 12.0, watchOS 5.0, *)
    @objc(withAmountIntentResponseWithAmount:text:)
    public static func withAmount(_ amount: INCurrencyAmount, text: String) -> SayIntentResponse {
        let intentResponse = SayIntentResponse(code: .withAmount, userActivity: nil)
        intentResponse.amount = amount
        intentResponse.text = text
        return intentResponse
    }
    @available(iOS 12.0, macOS 12.0, watchOS 5.0, *)
    @objc(textAndAmountIntentResponseWithText:amount:)
    public static func textAndAmount(text: String, amount: INCurrencyAmount) -> SayIntentResponse {
        let intentResponse = SayIntentResponse(code: .textAndAmount, userActivity: nil)
        intentResponse.text = text
        intentResponse.amount = amount
        return intentResponse
    }
    @objc(textIntentResponseWithText:)
    public static func text(text: String) -> SayIntentResponse {
        let intentResponse = SayIntentResponse(code: .text, userActivity: nil)
        intentResponse.text = text
        return intentResponse
    }
}
#endif
