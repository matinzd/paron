#if canImport(Intents)
import Intents
@available(iOS, introduced: 12.0, deprecated: 12.0, message: "ZZOldQuiet is deprecated. Please use ZZQuiet instead. You can update this by tapping the warning icon next to this enum in the Intent Definition file", renamed: "ZZQuiet")
@available(watchOS, introduced: 5.0, deprecated: 5.0, message: "ZZOldQuiet is deprecated. Please use ZZQuiet instead. You can update this by tapping the warning icon next to this enum in the Intent Definition file", renamed: "ZZQuiet")
@objc internal enum ZZOldQuiet: Int {
    case `unknown` = 0
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(ZZOldIntent)
internal class ZZOldIntent: INIntent {
    @NSManaged internal var quiet: ZZOldQuiet
    @NSManaged internal var quiets: [Int]
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(ZZOldIntentHandling)
internal protocol ZZOldIntentHandling: NSObjectProtocol {
    @available(*, renamed: "handle(intent:)")
    @objc(handleOld:completion:)
    func handle(intent: ZZOldIntent, completion: @escaping (ZZOldIntentResponse) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(handleOld:completion:)
    func handle(intent: ZZOldIntent) async -> ZZOldIntentResponse
    @available(*, renamed: "confirm(intent:)")
    @objc(confirmOld:completion:)
    optional func confirm(intent: ZZOldIntent, completion: @escaping (ZZOldIntentResponse) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(confirmOld:completion:)
    optional func confirm(intent: ZZOldIntent) async -> ZZOldIntentResponse
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc internal enum ZZOldIntentResponseCode: Int {
    case unspecified = 0
    case ready
    case continueInApp
    case inProgress
    case success
    case failure
    case failureRequiringAppLaunch
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(ZZOldIntentResponse)
internal class ZZOldIntentResponse: INIntentResponse {
    @objc internal fileprivate(set) var code: ZZOldIntentResponseCode = .unspecified
    @objc(initWithCode:userActivity:)
    internal convenience init(code: ZZOldIntentResponseCode, userActivity: NSUserActivity?) {
        self.init()
        self.code = code
        self.userActivity = userActivity
    }
}
#endif
