#if canImport(Intents)
import Intents
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(ZZWidgetIntent)
internal class ZZWidgetIntent: INIntent {
    @NSManaged internal var place: AppPlace?
    @NSManaged internal var level: AppLevel
    @NSManaged internal var hidden: AppPlace?
    @NSManaged internal var asked: AppPlace?
    @NSManaged internal var contact: INPerson?
    @NSManaged internal var person: String?
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(ZZWidgetIntentHandling)
internal protocol ZZWidgetIntentHandling: NSObjectProtocol {
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveLevel(for:)")
    @objc(resolveLevelForWidget:withCompletion:)
    func resolveLevel(for intent: ZZWidgetIntent, with completion: @escaping (AppLevelResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveLevelForWidget:withCompletion:)
    func resolveLevel(for intent: ZZWidgetIntent) async -> AppLevelResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveAsked(for:)")
    @objc(resolveAskedForWidget:withCompletion:)
    func resolveAsked(for intent: ZZWidgetIntent, with completion: @escaping (AppPlaceResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveAskedForWidget:withCompletion:)
    func resolveAsked(for intent: ZZWidgetIntent) async -> AppPlaceResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveContact(for:)")
    @objc(resolveContactForWidget:withCompletion:)
    func resolveContact(for intent: ZZWidgetIntent, with completion: @escaping (INPersonResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveContactForWidget:withCompletion:)
    func resolveContact(for intent: ZZWidgetIntent) async -> INPersonResolutionResult
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "providePlaceOptionsCollection(for:searchTerm:)")
    @objc(providePlaceOptionsCollectionForWidget:searchTerm:withCompletion:)
    func providePlaceOptionsCollection(for intent: ZZWidgetIntent, searchTerm: String?, with completion: @escaping (INObjectCollection<AppPlace>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(providePlaceOptionsCollectionForWidget:searchTerm:withCompletion:)
    func providePlaceOptionsCollection(for intent: ZZWidgetIntent, searchTerm: String?) async throws -> INObjectCollection<AppPlace>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "providePersonOptionsCollection(for:searchTerm:)")
    @objc(providePersonOptionsCollectionForWidget:searchTerm:withCompletion:)
    func providePersonOptionsCollection(for intent: ZZWidgetIntent, searchTerm: String?, with completion: @escaping (INObjectCollection<NSString>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(providePersonOptionsCollectionForWidget:searchTerm:withCompletion:)
    func providePersonOptionsCollection(for intent: ZZWidgetIntent, searchTerm: String?) async throws -> INObjectCollection<NSString>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideLevelOptionsCollection(for:)")
    @objc(provideLevelOptionsCollectionForWidget:withCompletion:)
    func provideLevelOptionsCollection(for intent: ZZWidgetIntent, with completion: @escaping (INObjectCollection<Int>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideLevelOptionsCollectionForWidget:withCompletion:)
    func provideLevelOptionsCollection(for intent: ZZWidgetIntent) async throws -> INObjectCollection<Int>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideAskedOptionsCollection(for:)")
    @objc(provideAskedOptionsCollectionForWidget:withCompletion:)
    func provideAskedOptionsCollection(for intent: ZZWidgetIntent, with completion: @escaping (INObjectCollection<AppPlace>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideAskedOptionsCollectionForWidget:withCompletion:)
    func provideAskedOptionsCollection(for intent: ZZWidgetIntent) async throws -> INObjectCollection<AppPlace>
    @available(*, renamed: "confirm(intent:)")
    @objc(confirmWidget:completion:)
    optional func confirm(intent: ZZWidgetIntent, completion: @escaping (ZZWidgetIntentResponse) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(confirmWidget:completion:)
    optional func confirm(intent: ZZWidgetIntent) async -> ZZWidgetIntentResponse
    @available(*, renamed: "handle(intent:)")
    @objc(handleWidget:completion:)
    optional func handle(intent: ZZWidgetIntent, completion: @escaping (ZZWidgetIntentResponse) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(handleWidget:completion:)
    optional func handle(intent: ZZWidgetIntent) async -> ZZWidgetIntentResponse
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultPlaceForWidget:)
    optional func defaultPlace(for intent: ZZWidgetIntent) -> AppPlace?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultLevelForWidget:)
    optional func defaultLevel(for intent: ZZWidgetIntent) -> AppLevel?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultAskedForWidget:)
    optional func defaultAsked(for intent: ZZWidgetIntent) -> AppPlace?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultPersonForWidget:)
    optional func defaultPerson(for intent: ZZWidgetIntent) -> String?
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(providePlaceOptionsForWidget:withCompletion:)
    optional func providePlaceOptions(for intent: ZZWidgetIntent, with completion: @escaping ([AppPlace]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideLevelOptionsForWidget:withCompletion:)
    optional func provideLevelOptions(for intent: ZZWidgetIntent, with completion: @escaping ([Int]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideAskedOptionsForWidget:withCompletion:)
    optional func provideAskedOptions(for intent: ZZWidgetIntent, with completion: @escaping ([AppPlace]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(providePersonOptionsForWidget:withCompletion:)
    optional func providePersonOptions(for intent: ZZWidgetIntent, with completion: @escaping ([String]?, Error?) -> Swift.Void)
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc internal enum ZZWidgetIntentResponseCode: Int {
    case unspecified = 0
    case ready
    case continueInApp
    case inProgress
    case success
    case failure
    case failureRequiringAppLaunch
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(ZZWidgetIntentResponse)
internal class ZZWidgetIntentResponse: INIntentResponse {
    @objc internal fileprivate(set) var code: ZZWidgetIntentResponseCode = .unspecified
    @objc(initWithCode:userActivity:)
    internal convenience init(code: ZZWidgetIntentResponseCode, userActivity: NSUserActivity?) {
        self.init()
        self.code = code
        self.userActivity = userActivity
    }
}
#endif
