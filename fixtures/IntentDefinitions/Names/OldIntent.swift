#if canImport(Intents)
import Intents
@available(iOS, introduced: 12.0, deprecated: 12.0, message: "OldQuiet is deprecated. Please use Quiet instead. You can update this by tapping the warning icon next to this enum in the Intent Definition file", renamed: "Quiet")
@available(watchOS, introduced: 5.0, deprecated: 5.0, message: "OldQuiet is deprecated. Please use Quiet instead. You can update this by tapping the warning icon next to this enum in the Intent Definition file", renamed: "Quiet")
@objc public enum OldQuiet: Int {
    case `unknown` = 0
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(OldIntent)
public class OldIntent: INIntent {
    @NSManaged public var quiet: OldQuiet
    @NSManaged public var quiets: [Int]
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(OldIntentHandling)
public protocol OldIntentHandling: NSObjectProtocol {
    @available(*, renamed: "handle(intent:)")
    @objc(handleOld:completion:)
    func handle(intent: OldIntent, completion: @escaping (OldIntentResponse) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(handleOld:completion:)
    func handle(intent: OldIntent) async -> OldIntentResponse
    @available(*, renamed: "confirm(intent:)")
    @objc(confirmOld:completion:)
    optional func confirm(intent: OldIntent, completion: @escaping (OldIntentResponse) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(confirmOld:completion:)
    optional func confirm(intent: OldIntent) async -> OldIntentResponse
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc public enum OldIntentResponseCode: Int {
    case unspecified = 0
    case ready
    case continueInApp
    case inProgress
    case success
    case failure
    case failureRequiringAppLaunch
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(OldIntentResponse)
public class OldIntentResponse: INIntentResponse {
    @objc public fileprivate(set) var code: OldIntentResponseCode = .unspecified
    @objc(initWithCode:userActivity:)
    public convenience init(code: OldIntentResponseCode, userActivity: NSUserActivity?) {
        self.init()
        self.code = code
        self.userActivity = userActivity
    }
}
#endif
