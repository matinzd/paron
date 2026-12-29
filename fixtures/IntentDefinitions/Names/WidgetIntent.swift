#if canImport(Intents)
import Intents
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(WidgetIntent)
public class WidgetIntent: INIntent {
    @NSManaged public var place: AppPlace?
    @NSManaged public var level: AppLevel
    @NSManaged public var hidden: AppPlace?
    @NSManaged public var asked: AppPlace?
    @NSManaged public var contact: INPerson?
    @NSManaged public var person: String?
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(WidgetIntentHandling)
public protocol WidgetIntentHandling: NSObjectProtocol {
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveLevel(for:)")
    @objc(resolveLevelForWidget:withCompletion:)
    func resolveLevel(for intent: WidgetIntent, with completion: @escaping (AppLevelResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveLevelForWidget:withCompletion:)
    func resolveLevel(for intent: WidgetIntent) async -> AppLevelResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveAsked(for:)")
    @objc(resolveAskedForWidget:withCompletion:)
    func resolveAsked(for intent: WidgetIntent, with completion: @escaping (AppPlaceResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveAskedForWidget:withCompletion:)
    func resolveAsked(for intent: WidgetIntent) async -> AppPlaceResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveContact(for:)")
    @objc(resolveContactForWidget:withCompletion:)
    func resolveContact(for intent: WidgetIntent, with completion: @escaping (INPersonResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveContactForWidget:withCompletion:)
    func resolveContact(for intent: WidgetIntent) async -> INPersonResolutionResult
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "providePlaceOptionsCollection(for:searchTerm:)")
    @objc(providePlaceOptionsCollectionForWidget:searchTerm:withCompletion:)
    func providePlaceOptionsCollection(for intent: WidgetIntent, searchTerm: String?, with completion: @escaping (INObjectCollection<AppPlace>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(providePlaceOptionsCollectionForWidget:searchTerm:withCompletion:)
    func providePlaceOptionsCollection(for intent: WidgetIntent, searchTerm: String?) async throws -> INObjectCollection<AppPlace>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "providePersonOptionsCollection(for:searchTerm:)")
    @objc(providePersonOptionsCollectionForWidget:searchTerm:withCompletion:)
    func providePersonOptionsCollection(for intent: WidgetIntent, searchTerm: String?, with completion: @escaping (INObjectCollection<NSString>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(providePersonOptionsCollectionForWidget:searchTerm:withCompletion:)
    func providePersonOptionsCollection(for intent: WidgetIntent, searchTerm: String?) async throws -> INObjectCollection<NSString>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideLevelOptionsCollection(for:)")
    @objc(provideLevelOptionsCollectionForWidget:withCompletion:)
    func provideLevelOptionsCollection(for intent: WidgetIntent, with completion: @escaping (INObjectCollection<Int>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideLevelOptionsCollectionForWidget:withCompletion:)
    func provideLevelOptionsCollection(for intent: WidgetIntent) async throws -> INObjectCollection<Int>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideAskedOptionsCollection(for:)")
    @objc(provideAskedOptionsCollectionForWidget:withCompletion:)
    func provideAskedOptionsCollection(for intent: WidgetIntent, with completion: @escaping (INObjectCollection<AppPlace>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideAskedOptionsCollectionForWidget:withCompletion:)
    func provideAskedOptionsCollection(for intent: WidgetIntent) async throws -> INObjectCollection<AppPlace>
    @available(*, renamed: "confirm(intent:)")
    @objc(confirmWidget:completion:)
    optional func confirm(intent: WidgetIntent, completion: @escaping (WidgetIntentResponse) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(confirmWidget:completion:)
    optional func confirm(intent: WidgetIntent) async -> WidgetIntentResponse
    @available(*, renamed: "handle(intent:)")
    @objc(handleWidget:completion:)
    optional func handle(intent: WidgetIntent, completion: @escaping (WidgetIntentResponse) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(handleWidget:completion:)
    optional func handle(intent: WidgetIntent) async -> WidgetIntentResponse
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultPlaceForWidget:)
    optional func defaultPlace(for intent: WidgetIntent) -> AppPlace?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultLevelForWidget:)
    optional func defaultLevel(for intent: WidgetIntent) -> AppLevel?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultAskedForWidget:)
    optional func defaultAsked(for intent: WidgetIntent) -> AppPlace?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultPersonForWidget:)
    optional func defaultPerson(for intent: WidgetIntent) -> String?
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(providePlaceOptionsForWidget:withCompletion:)
    optional func providePlaceOptions(for intent: WidgetIntent, with completion: @escaping ([AppPlace]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideLevelOptionsForWidget:withCompletion:)
    optional func provideLevelOptions(for intent: WidgetIntent, with completion: @escaping ([Int]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideAskedOptionsForWidget:withCompletion:)
    optional func provideAskedOptions(for intent: WidgetIntent, with completion: @escaping ([AppPlace]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(providePersonOptionsForWidget:withCompletion:)
    optional func providePersonOptions(for intent: WidgetIntent, with completion: @escaping ([String]?, Error?) -> Swift.Void)
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc public enum WidgetIntentResponseCode: Int {
    case unspecified = 0
    case ready
    case continueInApp
    case inProgress
    case success
    case failure
    case failureRequiringAppLaunch
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(WidgetIntentResponse)
public class WidgetIntentResponse: INIntentResponse {
    @objc public fileprivate(set) var code: WidgetIntentResponseCode = .unspecified
    @objc(initWithCode:userActivity:)
    public convenience init(code: WidgetIntentResponseCode, userActivity: NSUserActivity?) {
        self.init()
        self.code = code
        self.userActivity = userActivity
    }
}
#endif
