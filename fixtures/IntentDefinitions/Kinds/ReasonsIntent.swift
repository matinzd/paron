#if canImport(Intents)
import Intents
import CoreLocation
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(ReasonsIntent)
public class ReasonsIntent: INIntent {
    @NSManaged public var string: String?
    @NSManaged public var integer: NSNumber?
    @NSManaged public var decimal: NSNumber?
    @NSManaged public var double: Double
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @NSManaged public var boolean: NSNumber?
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @NSManaged public var dateComponents: DateComponents?
    @NSManaged public var dateComponentsRange: INDateComponentsRange?
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @NSManaged public var timeInterval: NSNumber?
    @NSManaged public var person: INPerson?
    @NSManaged public var placemark: CLPlacemark?
    @NSManaged public var url: URL?
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @NSManaged public var file: INFile?
    @available(iOS 12.0, macOS 12.0, watchOS 5.0, *)
    @NSManaged public var currencyAmount: INCurrencyAmount?
    @NSManaged public var paymentMethod: INPaymentMethod?
    @NSManaged public var distance: Measurement<UnitLength>?
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @NSManaged public var energy: Measurement<UnitEnergy>?
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @NSManaged public var mass: Measurement<UnitMass>?
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @NSManaged public var speed: Measurement<UnitSpeed>?
    @NSManaged public var temperature: Measurement<UnitTemperature>?
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @NSManaged public var volume: Measurement<UnitVolume>?
    @NSManaged public var speakableString: INSpeakableString?
    @NSManaged public var object: Thing?
    @NSManaged public var size: Size
    @NSManaged public var notAsked: String?
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(ReasonsIntentHandling)
public protocol ReasonsIntentHandling: NSObjectProtocol {
    @available(*, renamed: "handle(intent:)")
    @objc(handleReasons:completion:)
    func handle(intent: ReasonsIntent, completion: @escaping (ReasonsIntentResponse) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(handleReasons:completion:)
    func handle(intent: ReasonsIntent) async -> ReasonsIntentResponse
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveString(for:)")
    @objc(resolveStringForReasons:withCompletion:)
    func resolveString(for intent: ReasonsIntent, with completion: @escaping (ReasonsStringResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveStringForReasons:withCompletion:)
    func resolveString(for intent: ReasonsIntent) async -> ReasonsStringResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveInteger(for:)")
    @objc(resolveIntegerForReasons:withCompletion:)
    func resolveInteger(for intent: ReasonsIntent, with completion: @escaping (ReasonsIntegerResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveIntegerForReasons:withCompletion:)
    func resolveInteger(for intent: ReasonsIntent) async -> ReasonsIntegerResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveDecimal(for:)")
    @objc(resolveDecimalForReasons:withCompletion:)
    func resolveDecimal(for intent: ReasonsIntent, with completion: @escaping (ReasonsDecimalResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveDecimalForReasons:withCompletion:)
    func resolveDecimal(for intent: ReasonsIntent) async -> ReasonsDecimalResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveDouble(for:)")
    @objc(resolveDoubleForReasons:withCompletion:)
    func resolveDouble(for intent: ReasonsIntent, with completion: @escaping (ReasonsDoubleResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveDoubleForReasons:withCompletion:)
    func resolveDouble(for intent: ReasonsIntent) async -> ReasonsDoubleResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveBoolean(for:)")
    @objc(resolveBooleanForReasons:withCompletion:)
    func resolveBoolean(for intent: ReasonsIntent, with completion: @escaping (ReasonsBooleanResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveBooleanForReasons:withCompletion:)
    func resolveBoolean(for intent: ReasonsIntent) async -> ReasonsBooleanResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveDateComponents(for:)")
    @objc(resolveDateComponentsForReasons:withCompletion:)
    func resolveDateComponents(for intent: ReasonsIntent, with completion: @escaping (ReasonsDateComponentsResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveDateComponentsForReasons:withCompletion:)
    func resolveDateComponents(for intent: ReasonsIntent) async -> ReasonsDateComponentsResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveDateComponentsRange(for:)")
    @objc(resolveDateComponentsRangeForReasons:withCompletion:)
    func resolveDateComponentsRange(for intent: ReasonsIntent, with completion: @escaping (ReasonsDateComponentsRangeResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveDateComponentsRangeForReasons:withCompletion:)
    func resolveDateComponentsRange(for intent: ReasonsIntent) async -> ReasonsDateComponentsRangeResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveTimeInterval(for:)")
    @objc(resolveTimeIntervalForReasons:withCompletion:)
    func resolveTimeInterval(for intent: ReasonsIntent, with completion: @escaping (ReasonsTimeIntervalResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveTimeIntervalForReasons:withCompletion:)
    func resolveTimeInterval(for intent: ReasonsIntent) async -> ReasonsTimeIntervalResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolvePerson(for:)")
    @objc(resolvePersonForReasons:withCompletion:)
    func resolvePerson(for intent: ReasonsIntent, with completion: @escaping (ReasonsPersonResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolvePersonForReasons:withCompletion:)
    func resolvePerson(for intent: ReasonsIntent) async -> ReasonsPersonResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolvePlacemark(for:)")
    @objc(resolvePlacemarkForReasons:withCompletion:)
    func resolvePlacemark(for intent: ReasonsIntent, with completion: @escaping (ReasonsPlacemarkResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolvePlacemarkForReasons:withCompletion:)
    func resolvePlacemark(for intent: ReasonsIntent) async -> ReasonsPlacemarkResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveUrl(for:)")
    @objc(resolveUrlForReasons:withCompletion:)
    func resolveUrl(for intent: ReasonsIntent, with completion: @escaping (ReasonsUrlResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveUrlForReasons:withCompletion:)
    func resolveUrl(for intent: ReasonsIntent) async -> ReasonsUrlResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveFile(for:)")
    @objc(resolveFileForReasons:withCompletion:)
    func resolveFile(for intent: ReasonsIntent, with completion: @escaping (ReasonsFileResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveFileForReasons:withCompletion:)
    func resolveFile(for intent: ReasonsIntent) async -> ReasonsFileResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveCurrencyAmount(for:)")
    @objc(resolveCurrencyAmountForReasons:withCompletion:)
    func resolveCurrencyAmount(for intent: ReasonsIntent, with completion: @escaping (ReasonsCurrencyAmountResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveCurrencyAmountForReasons:withCompletion:)
    func resolveCurrencyAmount(for intent: ReasonsIntent) async -> ReasonsCurrencyAmountResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolvePaymentMethod(for:)")
    @objc(resolvePaymentMethodForReasons:withCompletion:)
    func resolvePaymentMethod(for intent: ReasonsIntent, with completion: @escaping (ReasonsPaymentMethodResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolvePaymentMethodForReasons:withCompletion:)
    func resolvePaymentMethod(for intent: ReasonsIntent) async -> ReasonsPaymentMethodResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveDistance(for:)")
    @objc(resolveDistanceForReasons:withCompletion:)
    func resolveDistance(for intent: ReasonsIntent, with completion: @escaping (ReasonsDistanceResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveDistanceForReasons:withCompletion:)
    func resolveDistance(for intent: ReasonsIntent) async -> ReasonsDistanceResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveEnergy(for:)")
    @objc(resolveEnergyForReasons:withCompletion:)
    func resolveEnergy(for intent: ReasonsIntent, with completion: @escaping (ReasonsEnergyResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveEnergyForReasons:withCompletion:)
    func resolveEnergy(for intent: ReasonsIntent) async -> ReasonsEnergyResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveMass(for:)")
    @objc(resolveMassForReasons:withCompletion:)
    func resolveMass(for intent: ReasonsIntent, with completion: @escaping (ReasonsMassResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveMassForReasons:withCompletion:)
    func resolveMass(for intent: ReasonsIntent) async -> ReasonsMassResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveSpeed(for:)")
    @objc(resolveSpeedForReasons:withCompletion:)
    func resolveSpeed(for intent: ReasonsIntent, with completion: @escaping (ReasonsSpeedResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveSpeedForReasons:withCompletion:)
    func resolveSpeed(for intent: ReasonsIntent) async -> ReasonsSpeedResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveTemperature(for:)")
    @objc(resolveTemperatureForReasons:withCompletion:)
    func resolveTemperature(for intent: ReasonsIntent, with completion: @escaping (ReasonsTemperatureResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveTemperatureForReasons:withCompletion:)
    func resolveTemperature(for intent: ReasonsIntent) async -> ReasonsTemperatureResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveVolume(for:)")
    @objc(resolveVolumeForReasons:withCompletion:)
    func resolveVolume(for intent: ReasonsIntent, with completion: @escaping (ReasonsVolumeResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveVolumeForReasons:withCompletion:)
    func resolveVolume(for intent: ReasonsIntent) async -> ReasonsVolumeResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveSpeakableString(for:)")
    @objc(resolveSpeakableStringForReasons:withCompletion:)
    func resolveSpeakableString(for intent: ReasonsIntent, with completion: @escaping (ReasonsSpeakableStringResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveSpeakableStringForReasons:withCompletion:)
    func resolveSpeakableString(for intent: ReasonsIntent) async -> ReasonsSpeakableStringResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveObject(for:)")
    @objc(resolveObjectForReasons:withCompletion:)
    func resolveObject(for intent: ReasonsIntent, with completion: @escaping (ReasonsObjectResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveObjectForReasons:withCompletion:)
    func resolveObject(for intent: ReasonsIntent) async -> ReasonsObjectResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveSize(for:)")
    @objc(resolveSizeForReasons:withCompletion:)
    func resolveSize(for intent: ReasonsIntent, with completion: @escaping (ReasonsSizeResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveSizeForReasons:withCompletion:)
    func resolveSize(for intent: ReasonsIntent) async -> ReasonsSizeResolutionResult
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "providePaymentMethodOptionsCollection(for:)")
    @objc(providePaymentMethodOptionsCollectionForReasons:withCompletion:)
    func providePaymentMethodOptionsCollection(for intent: ReasonsIntent, with completion: @escaping (INObjectCollection<INPaymentMethod>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(providePaymentMethodOptionsCollectionForReasons:withCompletion:)
    func providePaymentMethodOptionsCollection(for intent: ReasonsIntent) async throws -> INObjectCollection<INPaymentMethod>
    @available(*, renamed: "confirm(intent:)")
    @objc(confirmReasons:completion:)
    optional func confirm(intent: ReasonsIntent, completion: @escaping (ReasonsIntentResponse) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(confirmReasons:completion:)
    optional func confirm(intent: ReasonsIntent) async -> ReasonsIntentResponse
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultPaymentMethodForReasons:)
    optional func defaultPaymentMethod(for intent: ReasonsIntent) -> INPaymentMethod?
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(providePaymentMethodOptionsForReasons:withCompletion:)
    optional func providePaymentMethodOptions(for intent: ReasonsIntent, with completion: @escaping ([INPaymentMethod]?, Error?) -> Swift.Void)
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc public enum ReasonsIntentResponseCode: Int {
    case unspecified = 0
    case ready
    case continueInApp
    case inProgress
    case success
    case failure
    case failureRequiringAppLaunch
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(ReasonsIntentResponse)
public class ReasonsIntentResponse: INIntentResponse {
    @objc public fileprivate(set) var code: ReasonsIntentResponseCode = .unspecified
    @objc(initWithCode:userActivity:)
    public convenience init(code: ReasonsIntentResponseCode, userActivity: NSUserActivity?) {
        self.init()
        self.code = code
        self.userActivity = userActivity
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum ReasonsStringUnsupportedReason: Int {
    case tooFar = 1
    case tooSoon
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(ReasonsStringResolutionResult)
public class ReasonsStringResolutionResult: INStringResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: ReasonsStringUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum ReasonsIntegerUnsupportedReason: Int {
    case negativeNumbersNotSupported = 1
    case greaterThanMaximumValue
    case lessThanMinimumValue
    case tooFar
    case tooSoon
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(ReasonsIntegerResolutionResult)
public class ReasonsIntegerResolutionResult: INIntegerResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: ReasonsIntegerUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum ReasonsDecimalUnsupportedReason: Int {
    case negativeNumbersNotSupported = 1
    case greaterThanMaximumValue
    case lessThanMinimumValue
    case tooFar
    case tooSoon
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(ReasonsDecimalResolutionResult)
public class ReasonsDecimalResolutionResult: INDoubleResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: ReasonsDecimalUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum ReasonsDoubleUnsupportedReason: Int {
    case tooFar = 1
    case tooSoon
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(ReasonsDoubleResolutionResult)
public class ReasonsDoubleResolutionResult: INDoubleResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: ReasonsDoubleUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum ReasonsBooleanUnsupportedReason: Int {
    case tooFar = 1
    case tooSoon
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(ReasonsBooleanResolutionResult)
public class ReasonsBooleanResolutionResult: INBooleanResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: ReasonsBooleanUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum ReasonsDateComponentsUnsupportedReason: Int {
    case tooFar = 1
    case tooSoon
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(ReasonsDateComponentsResolutionResult)
public class ReasonsDateComponentsResolutionResult: INDateComponentsResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: ReasonsDateComponentsUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum ReasonsDateComponentsRangeUnsupportedReason: Int {
    case tooFar = 1
    case tooSoon
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(ReasonsDateComponentsRangeResolutionResult)
public class ReasonsDateComponentsRangeResolutionResult: INDateComponentsRangeResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: ReasonsDateComponentsRangeUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum ReasonsTimeIntervalUnsupportedReason: Int {
    case tooFar = 1
    case tooSoon
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(ReasonsTimeIntervalResolutionResult)
public class ReasonsTimeIntervalResolutionResult: INTimeIntervalResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: ReasonsTimeIntervalUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum ReasonsPersonUnsupportedReason: Int {
    case tooFar = 1
    case tooSoon
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(ReasonsPersonResolutionResult)
public class ReasonsPersonResolutionResult: INPersonResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: ReasonsPersonUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum ReasonsPlacemarkUnsupportedReason: Int {
    case tooFar = 1
    case tooSoon
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(ReasonsPlacemarkResolutionResult)
public class ReasonsPlacemarkResolutionResult: INPlacemarkResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: ReasonsPlacemarkUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum ReasonsUrlUnsupportedReason: Int {
    case tooFar = 1
    case tooSoon
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(ReasonsUrlResolutionResult)
public class ReasonsUrlResolutionResult: INURLResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: ReasonsUrlUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum ReasonsFileUnsupportedReason: Int {
    case tooFar = 1
    case tooSoon
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(ReasonsFileResolutionResult)
public class ReasonsFileResolutionResult: INFileResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: ReasonsFileUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum ReasonsCurrencyAmountUnsupportedReason: Int {
    case negativeNumbersNotSupported = 1
    case greaterThanMaximumValue
    case lessThanMinimumValue
    case tooFar
    case tooSoon
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(ReasonsCurrencyAmountResolutionResult)
public class ReasonsCurrencyAmountResolutionResult: INCurrencyAmountResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: ReasonsCurrencyAmountUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum ReasonsPaymentMethodUnsupportedReason: Int {
    case tooFar = 1
    case tooSoon
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(ReasonsPaymentMethodResolutionResult)
public class ReasonsPaymentMethodResolutionResult: INPaymentMethodResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: ReasonsPaymentMethodUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum ReasonsDistanceUnsupportedReason: Int {
    case negativeNumbersNotSupported = 1
    case tooFar
    case tooSoon
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(ReasonsDistanceResolutionResult)
public class ReasonsDistanceResolutionResult: INLengthResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: ReasonsDistanceUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum ReasonsEnergyUnsupportedReason: Int {
    case negativeNumbersNotSupported = 1
    case tooFar
    case tooSoon
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(ReasonsEnergyResolutionResult)
public class ReasonsEnergyResolutionResult: INEnergyResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: ReasonsEnergyUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum ReasonsMassUnsupportedReason: Int {
    case negativeNumbersNotSupported = 1
    case tooFar
    case tooSoon
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(ReasonsMassResolutionResult)
public class ReasonsMassResolutionResult: INMassResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: ReasonsMassUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum ReasonsSpeedUnsupportedReason: Int {
    case negativeNumbersNotSupported = 1
    case tooFar
    case tooSoon
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(ReasonsSpeedResolutionResult)
public class ReasonsSpeedResolutionResult: INSpeedResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: ReasonsSpeedUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum ReasonsTemperatureUnsupportedReason: Int {
    case negativeNumbersNotSupported = 1
    case tooFar
    case tooSoon
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(ReasonsTemperatureResolutionResult)
public class ReasonsTemperatureResolutionResult: INTemperatureResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: ReasonsTemperatureUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum ReasonsVolumeUnsupportedReason: Int {
    case negativeNumbersNotSupported = 1
    case tooFar
    case tooSoon
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(ReasonsVolumeResolutionResult)
public class ReasonsVolumeResolutionResult: INVolumeResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: ReasonsVolumeUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum ReasonsSpeakableStringUnsupportedReason: Int {
    case tooFar = 1
    case tooSoon
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(ReasonsSpeakableStringResolutionResult)
public class ReasonsSpeakableStringResolutionResult: INSpeakableStringResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: ReasonsSpeakableStringUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum ReasonsObjectUnsupportedReason: Int {
    case tooFar = 1
    case tooSoon
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(ReasonsObjectResolutionResult)
public class ReasonsObjectResolutionResult: ThingResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: ReasonsObjectUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum ReasonsSizeUnsupportedReason: Int {
    case tooFar = 1
    case tooSoon
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(ReasonsSizeResolutionResult)
public class ReasonsSizeResolutionResult: SizeResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: ReasonsSizeUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
#endif
