#if canImport(Intents)
import Intents
@available(iOS, introduced: 12.0, deprecated: 12.0, message: "ZZSayQuiet is deprecated. Please use ZZQuiet instead. You can update this by tapping the warning icon next to this enum in the Intent Definition file", renamed: "ZZQuiet")
@available(watchOS, introduced: 5.0, deprecated: 5.0, message: "ZZSayQuiet is deprecated. Please use ZZQuiet instead. You can update this by tapping the warning icon next to this enum in the Intent Definition file", renamed: "ZZQuiet")
@objc internal enum ZZSayQuiet: Int {
    case `unknown` = 0
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(ZZSayIntent)
internal class ZZSayIntent: INIntent {
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(ZZSayIntentHandling)
internal protocol ZZSayIntentHandling: NSObjectProtocol {
    @available(*, renamed: "handle(intent:)")
    @objc(handleSay:completion:)
    func handle(intent: ZZSayIntent, completion: @escaping (ZZSayIntentResponse) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(handleSay:completion:)
    func handle(intent: ZZSayIntent) async -> ZZSayIntentResponse
    @available(*, renamed: "confirm(intent:)")
    @objc(confirmSay:completion:)
    optional func confirm(intent: ZZSayIntent, completion: @escaping (ZZSayIntentResponse) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(confirmSay:completion:)
    optional func confirm(intent: ZZSayIntent) async -> ZZSayIntentResponse
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc internal enum ZZSayIntentResponseCode: Int {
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
@objc(ZZSayIntentResponse)
internal class ZZSayIntentResponse: INIntentResponse {
    @available(iOS 12.0, macOS 12.0, watchOS 5.0, *)
    @NSManaged internal var amount: INCurrencyAmount?
    @NSManaged internal var text: String?
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @NSManaged internal var flag: NSNumber?
    @NSManaged internal var place: AppPlace?
    @NSManaged internal var quiet: ZZSayQuiet
    @objc internal fileprivate(set) var code: ZZSayIntentResponseCode = .unspecified
    @objc(initWithCode:userActivity:)
    internal convenience init(code: ZZSayIntentResponseCode, userActivity: NSUserActivity?) {
        self.init()
        self.code = code
        self.userActivity = userActivity
    }
    @available(iOS 12.0, macOS 12.0, watchOS 5.0, *)
    @objc(successIntentResponseWithAmount:text:)
    internal static func success(amount: INCurrencyAmount, text: String) -> ZZSayIntentResponse {
        let intentResponse = ZZSayIntentResponse(code: .success, userActivity: nil)
        intentResponse.amount = amount
        intentResponse.text = text
        return intentResponse
    }
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(laterIntentResponseWithPlace:text:flag:)
    internal static func later(place: AppPlace, text: String, flag: NSNumber) -> ZZSayIntentResponse {
        let intentResponse = ZZSayIntentResponse(code: .later, userActivity: nil)
        intentResponse.place = place
        intentResponse.text = text
        intentResponse.place = place
        intentResponse.flag = flag
        return intentResponse
    }
    @objc(placeOnlyIntentResponseWithPlace:)
    internal static func placeOnly(place: AppPlace) -> ZZSayIntentResponse {
        let intentResponse = ZZSayIntentResponse(code: .placeOnly, userActivity: nil)
        intentResponse.place = place
        return intentResponse
    }
    @available(iOS 12.0, macOS 12.0, watchOS 5.0, *)
    @objc(amountOnlyIntentResponseWithText:amount:)
    internal static func amountOnly(text: String, amount: INCurrencyAmount) -> ZZSayIntentResponse {
        let intentResponse = ZZSayIntentResponse(code: .amountOnly, userActivity: nil)
        intentResponse.text = text
        intentResponse.amount = amount
        return intentResponse
    }
    @available(iOS 12.0, macOS 12.0, watchOS 5.0, *)
    @objc(withAmountIntentResponseWithAmount:text:)
    internal static func withAmount(_ amount: INCurrencyAmount, text: String) -> ZZSayIntentResponse {
        let intentResponse = ZZSayIntentResponse(code: .withAmount, userActivity: nil)
        intentResponse.amount = amount
        intentResponse.text = text
        return intentResponse
    }
    @available(iOS 12.0, macOS 12.0, watchOS 5.0, *)
    @objc(textAndAmountIntentResponseWithText:amount:)
    internal static func textAndAmount(text: String, amount: INCurrencyAmount) -> ZZSayIntentResponse {
        let intentResponse = ZZSayIntentResponse(code: .textAndAmount, userActivity: nil)
        intentResponse.text = text
        intentResponse.amount = amount
        return intentResponse
    }
    @objc(textIntentResponseWithText:)
    internal static func text(text: String) -> ZZSayIntentResponse {
        let intentResponse = ZZSayIntentResponse(code: .text, userActivity: nil)
        intentResponse.text = text
        return intentResponse
    }
}
#endif
