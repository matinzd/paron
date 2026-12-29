#if canImport(Intents)
import Intents
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(OwnName)
internal class OwnName: INIntent {
    @NSManaged internal var URLString: String?
    @NSManaged internal var élan: String?
    @NSManaged internal var wIDx: NSNumber?
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(OwnNameHandling)
internal protocol OwnNameHandling: NSObjectProtocol {
    @available(*, renamed: "handle(intent:)")
    @objc(handlelowerCase:completion:)
    func handle(intent: OwnName, completion: @escaping (OwnNameResponse) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(handlelowerCase:completion:)
    func handle(intent: OwnName) async -> OwnNameResponse
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveURLString(for:)")
    @objc(resolveURLStringForlowerCase:withCompletion:)
    func resolveURLString(for intent: OwnName, with completion: @escaping (INStringResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveURLStringForlowerCase:withCompletion:)
    func resolveURLString(for intent: OwnName) async -> INStringResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveÉlan(for:)")
    @objc(resolveÉlanForlowerCase:withCompletion:)
    func resolveÉlan(for intent: OwnName, with completion: @escaping (INStringResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveÉlanForlowerCase:withCompletion:)
    func resolveÉlan(for intent: OwnName) async -> INStringResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveWIDx(for:)")
    @objc(resolveWIDxForlowerCase:withCompletion:)
    func resolveWIDx(for intent: OwnName, with completion: @escaping (ZZLowerCaseWIDxResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveWIDxForlowerCase:withCompletion:)
    func resolveWIDx(for intent: OwnName) async -> ZZLowerCaseWIDxResolutionResult
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideÉlanOptionsCollection(for:)")
    @objc(provideÉlanOptionsCollectionForlowerCase:withCompletion:)
    func provideÉlanOptionsCollection(for intent: OwnName, with completion: @escaping (INObjectCollection<NSString>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideÉlanOptionsCollectionForlowerCase:withCompletion:)
    func provideÉlanOptionsCollection(for intent: OwnName) async throws -> INObjectCollection<NSString>
    @available(*, renamed: "confirm(intent:)")
    @objc(confirmlowerCase:completion:)
    optional func confirm(intent: OwnName, completion: @escaping (OwnNameResponse) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(confirmlowerCase:completion:)
    optional func confirm(intent: OwnName) async -> OwnNameResponse
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultÉlanForlowerCase:)
    optional func defaultÉlan(for intent: OwnName) -> String?
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideÉlanOptionsForlowerCase:withCompletion:)
    optional func provideÉlanOptions(for intent: OwnName, with completion: @escaping ([String]?, Error?) -> Swift.Void)
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc internal enum OwnNameResponseCode: Int {
    case unspecified = 0
    case ready
    case continueInApp
    case inProgress
    case success
    case failure
    case failureRequiringAppLaunch
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(OwnNameResponse)
internal class OwnNameResponse: INIntentResponse {
    @objc internal fileprivate(set) var code: OwnNameResponseCode = .unspecified
    @objc(initWithCode:userActivity:)
    internal convenience init(code: OwnNameResponseCode, userActivity: NSUserActivity?) {
        self.init()
        self.code = code
        self.userActivity = userActivity
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc internal enum ZZLowerCaseWIDxUnsupportedReason: Int {
    case negativeNumbersNotSupported = 1
    case greaterThanMaximumValue
    case lessThanMinimumValue
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(ZZLowerCaseWIDxResolutionResult)
internal class ZZLowerCaseWIDxResolutionResult: INIntegerResolutionResult {
    @objc(unsupportedForReason:)
    internal class func unsupported(forReason reason: ZZLowerCaseWIDxUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
#endif
