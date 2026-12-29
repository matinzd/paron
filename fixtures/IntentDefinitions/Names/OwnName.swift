#if canImport(Intents)
import Intents
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(OwnName)
public class OwnName: INIntent {
    @NSManaged public var URLString: String?
    @NSManaged public var élan: String?
    @NSManaged public var wIDx: NSNumber?
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(OwnNameHandling)
public protocol OwnNameHandling: NSObjectProtocol {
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
    func resolveWIDx(for intent: OwnName, with completion: @escaping (LowerCaseWIDxResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveWIDxForlowerCase:withCompletion:)
    func resolveWIDx(for intent: OwnName) async -> LowerCaseWIDxResolutionResult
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
@objc public enum OwnNameResponseCode: Int {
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
public class OwnNameResponse: INIntentResponse {
    @objc public fileprivate(set) var code: OwnNameResponseCode = .unspecified
    @objc(initWithCode:userActivity:)
    public convenience init(code: OwnNameResponseCode, userActivity: NSUserActivity?) {
        self.init()
        self.code = code
        self.userActivity = userActivity
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum LowerCaseWIDxUnsupportedReason: Int {
    case negativeNumbersNotSupported = 1
    case greaterThanMaximumValue
    case lessThanMinimumValue
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(LowerCaseWIDxResolutionResult)
public class LowerCaseWIDxResolutionResult: INIntegerResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: LowerCaseWIDxUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
#endif
