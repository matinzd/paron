#if canImport(Intents)
import Intents
import CoreLocation
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(OneIntent)
public class OneIntent: INIntent {
    @NSManaged public var string: String?
    @NSManaged public var integer: NSNumber?
    @NSManaged public var decimal: NSNumber?
    @NSManaged public var double: Double
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @NSManaged public var boolean: NSNumber?
    @NSManaged public var date: Date?
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @NSManaged public var dateComponents: DateComponents?
    @NSManaged public var dateComponentsRange: INDateComponentsRange?
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @NSManaged public var timeInterval: NSNumber?
    @NSManaged public var person: INPerson?
    @NSManaged public var placemark: CLPlacemark?
    @NSManaged public var location: CLLocation?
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
    @NSManaged public var image: INImage?
    @NSManaged public var data: Data?
    @NSManaged public var object: Thing?
    @NSManaged public var size: Size
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(OneIntentHandling)
public protocol OneIntentHandling: NSObjectProtocol {
    @available(*, renamed: "handle(intent:)")
    @objc(handleOne:completion:)
    func handle(intent: OneIntent, completion: @escaping (OneIntentResponse) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(handleOne:completion:)
    func handle(intent: OneIntent) async -> OneIntentResponse
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveString(for:)")
    @objc(resolveStringForOne:withCompletion:)
    func resolveString(for intent: OneIntent, with completion: @escaping (INStringResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveStringForOne:withCompletion:)
    func resolveString(for intent: OneIntent) async -> INStringResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveInteger(for:)")
    @objc(resolveIntegerForOne:withCompletion:)
    func resolveInteger(for intent: OneIntent, with completion: @escaping (OneIntegerResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveIntegerForOne:withCompletion:)
    func resolveInteger(for intent: OneIntent) async -> OneIntegerResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveDecimal(for:)")
    @objc(resolveDecimalForOne:withCompletion:)
    func resolveDecimal(for intent: OneIntent, with completion: @escaping (OneDecimalResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveDecimalForOne:withCompletion:)
    func resolveDecimal(for intent: OneIntent) async -> OneDecimalResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveDouble(for:)")
    @objc(resolveDoubleForOne:withCompletion:)
    func resolveDouble(for intent: OneIntent, with completion: @escaping (INDoubleResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveDoubleForOne:withCompletion:)
    func resolveDouble(for intent: OneIntent) async -> INDoubleResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveBoolean(for:)")
    @objc(resolveBooleanForOne:withCompletion:)
    func resolveBoolean(for intent: OneIntent, with completion: @escaping (INBooleanResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveBooleanForOne:withCompletion:)
    func resolveBoolean(for intent: OneIntent) async -> INBooleanResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveDateComponents(for:)")
    @objc(resolveDateComponentsForOne:withCompletion:)
    func resolveDateComponents(for intent: OneIntent, with completion: @escaping (INDateComponentsResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveDateComponentsForOne:withCompletion:)
    func resolveDateComponents(for intent: OneIntent) async -> INDateComponentsResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveDateComponentsRange(for:)")
    @objc(resolveDateComponentsRangeForOne:withCompletion:)
    func resolveDateComponentsRange(for intent: OneIntent, with completion: @escaping (INDateComponentsRangeResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveDateComponentsRangeForOne:withCompletion:)
    func resolveDateComponentsRange(for intent: OneIntent) async -> INDateComponentsRangeResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveTimeInterval(for:)")
    @objc(resolveTimeIntervalForOne:withCompletion:)
    func resolveTimeInterval(for intent: OneIntent, with completion: @escaping (INTimeIntervalResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveTimeIntervalForOne:withCompletion:)
    func resolveTimeInterval(for intent: OneIntent) async -> INTimeIntervalResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolvePerson(for:)")
    @objc(resolvePersonForOne:withCompletion:)
    func resolvePerson(for intent: OneIntent, with completion: @escaping (INPersonResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolvePersonForOne:withCompletion:)
    func resolvePerson(for intent: OneIntent) async -> INPersonResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolvePlacemark(for:)")
    @objc(resolvePlacemarkForOne:withCompletion:)
    func resolvePlacemark(for intent: OneIntent, with completion: @escaping (INPlacemarkResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolvePlacemarkForOne:withCompletion:)
    func resolvePlacemark(for intent: OneIntent) async -> INPlacemarkResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveUrl(for:)")
    @objc(resolveUrlForOne:withCompletion:)
    func resolveUrl(for intent: OneIntent, with completion: @escaping (INURLResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveUrlForOne:withCompletion:)
    func resolveUrl(for intent: OneIntent) async -> INURLResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveFile(for:)")
    @objc(resolveFileForOne:withCompletion:)
    func resolveFile(for intent: OneIntent, with completion: @escaping (INFileResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveFileForOne:withCompletion:)
    func resolveFile(for intent: OneIntent) async -> INFileResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveCurrencyAmount(for:)")
    @objc(resolveCurrencyAmountForOne:withCompletion:)
    func resolveCurrencyAmount(for intent: OneIntent, with completion: @escaping (OneCurrencyAmountResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveCurrencyAmountForOne:withCompletion:)
    func resolveCurrencyAmount(for intent: OneIntent) async -> OneCurrencyAmountResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolvePaymentMethod(for:)")
    @objc(resolvePaymentMethodForOne:withCompletion:)
    func resolvePaymentMethod(for intent: OneIntent, with completion: @escaping (INPaymentMethodResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolvePaymentMethodForOne:withCompletion:)
    func resolvePaymentMethod(for intent: OneIntent) async -> INPaymentMethodResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveDistance(for:)")
    @objc(resolveDistanceForOne:withCompletion:)
    func resolveDistance(for intent: OneIntent, with completion: @escaping (OneDistanceResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveDistanceForOne:withCompletion:)
    func resolveDistance(for intent: OneIntent) async -> OneDistanceResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveEnergy(for:)")
    @objc(resolveEnergyForOne:withCompletion:)
    func resolveEnergy(for intent: OneIntent, with completion: @escaping (OneEnergyResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveEnergyForOne:withCompletion:)
    func resolveEnergy(for intent: OneIntent) async -> OneEnergyResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveMass(for:)")
    @objc(resolveMassForOne:withCompletion:)
    func resolveMass(for intent: OneIntent, with completion: @escaping (OneMassResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveMassForOne:withCompletion:)
    func resolveMass(for intent: OneIntent) async -> OneMassResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveSpeed(for:)")
    @objc(resolveSpeedForOne:withCompletion:)
    func resolveSpeed(for intent: OneIntent, with completion: @escaping (OneSpeedResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveSpeedForOne:withCompletion:)
    func resolveSpeed(for intent: OneIntent) async -> OneSpeedResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveTemperature(for:)")
    @objc(resolveTemperatureForOne:withCompletion:)
    func resolveTemperature(for intent: OneIntent, with completion: @escaping (OneTemperatureResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveTemperatureForOne:withCompletion:)
    func resolveTemperature(for intent: OneIntent) async -> OneTemperatureResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveVolume(for:)")
    @objc(resolveVolumeForOne:withCompletion:)
    func resolveVolume(for intent: OneIntent, with completion: @escaping (OneVolumeResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveVolumeForOne:withCompletion:)
    func resolveVolume(for intent: OneIntent) async -> OneVolumeResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveSpeakableString(for:)")
    @objc(resolveSpeakableStringForOne:withCompletion:)
    func resolveSpeakableString(for intent: OneIntent, with completion: @escaping (INSpeakableStringResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveSpeakableStringForOne:withCompletion:)
    func resolveSpeakableString(for intent: OneIntent) async -> INSpeakableStringResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveObject(for:)")
    @objc(resolveObjectForOne:withCompletion:)
    func resolveObject(for intent: OneIntent, with completion: @escaping (ThingResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveObjectForOne:withCompletion:)
    func resolveObject(for intent: OneIntent) async -> ThingResolutionResult
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveSize(for:)")
    @objc(resolveSizeForOne:withCompletion:)
    func resolveSize(for intent: OneIntent, with completion: @escaping (SizeResolutionResult) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveSizeForOne:withCompletion:)
    func resolveSize(for intent: OneIntent) async -> SizeResolutionResult
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideStringOptionsCollection(for:)")
    @objc(provideStringOptionsCollectionForOne:withCompletion:)
    func provideStringOptionsCollection(for intent: OneIntent, with completion: @escaping (INObjectCollection<NSString>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideStringOptionsCollectionForOne:withCompletion:)
    func provideStringOptionsCollection(for intent: OneIntent) async throws -> INObjectCollection<NSString>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideIntegerOptionsCollection(for:)")
    @objc(provideIntegerOptionsCollectionForOne:withCompletion:)
    func provideIntegerOptionsCollection(for intent: OneIntent, with completion: @escaping (INObjectCollection<Int>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideIntegerOptionsCollectionForOne:withCompletion:)
    func provideIntegerOptionsCollection(for intent: OneIntent) async throws -> INObjectCollection<Int>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideDecimalOptionsCollection(for:)")
    @objc(provideDecimalOptionsCollectionForOne:withCompletion:)
    func provideDecimalOptionsCollection(for intent: OneIntent, with completion: @escaping (INObjectCollection<Double>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideDecimalOptionsCollectionForOne:withCompletion:)
    func provideDecimalOptionsCollection(for intent: OneIntent) async throws -> INObjectCollection<Double>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideDoubleOptionsCollection(for:)")
    @objc(provideDoubleOptionsCollectionForOne:withCompletion:)
    func provideDoubleOptionsCollection(for intent: OneIntent, with completion: @escaping (INObjectCollection<Double>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideDoubleOptionsCollectionForOne:withCompletion:)
    func provideDoubleOptionsCollection(for intent: OneIntent) async throws -> INObjectCollection<Double>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideBooleanOptionsCollection(for:)")
    @objc(provideBooleanOptionsCollectionForOne:withCompletion:)
    func provideBooleanOptionsCollection(for intent: OneIntent, with completion: @escaping (INObjectCollection<NSNumber>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideBooleanOptionsCollectionForOne:withCompletion:)
    func provideBooleanOptionsCollection(for intent: OneIntent) async throws -> INObjectCollection<NSNumber>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideDateOptionsCollection(for:)")
    @objc(provideDateOptionsCollectionForOne:withCompletion:)
    func provideDateOptionsCollection(for intent: OneIntent, with completion: @escaping (INObjectCollection<Date>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideDateOptionsCollectionForOne:withCompletion:)
    func provideDateOptionsCollection(for intent: OneIntent) async throws -> INObjectCollection<Date>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideDateComponentsOptionsCollection(for:)")
    @objc(provideDateComponentsOptionsCollectionForOne:withCompletion:)
    func provideDateComponentsOptionsCollection(for intent: OneIntent, with completion: @escaping (INObjectCollection<NSDateComponents>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideDateComponentsOptionsCollectionForOne:withCompletion:)
    func provideDateComponentsOptionsCollection(for intent: OneIntent) async throws -> INObjectCollection<NSDateComponents>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideDateComponentsRangeOptionsCollection(for:)")
    @objc(provideDateComponentsRangeOptionsCollectionForOne:withCompletion:)
    func provideDateComponentsRangeOptionsCollection(for intent: OneIntent, with completion: @escaping (INObjectCollection<INDateComponentsRange>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideDateComponentsRangeOptionsCollectionForOne:withCompletion:)
    func provideDateComponentsRangeOptionsCollection(for intent: OneIntent) async throws -> INObjectCollection<INDateComponentsRange>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideTimeIntervalOptionsCollection(for:)")
    @objc(provideTimeIntervalOptionsCollectionForOne:withCompletion:)
    func provideTimeIntervalOptionsCollection(for intent: OneIntent, with completion: @escaping (INObjectCollection<NSNumber>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideTimeIntervalOptionsCollectionForOne:withCompletion:)
    func provideTimeIntervalOptionsCollection(for intent: OneIntent) async throws -> INObjectCollection<NSNumber>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "providePersonOptionsCollection(for:)")
    @objc(providePersonOptionsCollectionForOne:withCompletion:)
    func providePersonOptionsCollection(for intent: OneIntent, with completion: @escaping (INObjectCollection<INPerson>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(providePersonOptionsCollectionForOne:withCompletion:)
    func providePersonOptionsCollection(for intent: OneIntent) async throws -> INObjectCollection<INPerson>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "providePlacemarkOptionsCollection(for:)")
    @objc(providePlacemarkOptionsCollectionForOne:withCompletion:)
    func providePlacemarkOptionsCollection(for intent: OneIntent, with completion: @escaping (INObjectCollection<CLPlacemark>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(providePlacemarkOptionsCollectionForOne:withCompletion:)
    func providePlacemarkOptionsCollection(for intent: OneIntent) async throws -> INObjectCollection<CLPlacemark>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideLocationOptionsCollection(for:)")
    @objc(provideLocationOptionsCollectionForOne:withCompletion:)
    func provideLocationOptionsCollection(for intent: OneIntent, with completion: @escaping (INObjectCollection<CLLocation>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideLocationOptionsCollectionForOne:withCompletion:)
    func provideLocationOptionsCollection(for intent: OneIntent) async throws -> INObjectCollection<CLLocation>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideUrlOptionsCollection(for:)")
    @objc(provideUrlOptionsCollectionForOne:withCompletion:)
    func provideUrlOptionsCollection(for intent: OneIntent, with completion: @escaping (INObjectCollection<NSURL>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideUrlOptionsCollectionForOne:withCompletion:)
    func provideUrlOptionsCollection(for intent: OneIntent) async throws -> INObjectCollection<NSURL>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideFileOptionsCollection(for:)")
    @objc(provideFileOptionsCollectionForOne:withCompletion:)
    func provideFileOptionsCollection(for intent: OneIntent, with completion: @escaping (INObjectCollection<INFile>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideFileOptionsCollectionForOne:withCompletion:)
    func provideFileOptionsCollection(for intent: OneIntent) async throws -> INObjectCollection<INFile>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideCurrencyAmountOptionsCollection(for:)")
    @objc(provideCurrencyAmountOptionsCollectionForOne:withCompletion:)
    func provideCurrencyAmountOptionsCollection(for intent: OneIntent, with completion: @escaping (INObjectCollection<INCurrencyAmount>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideCurrencyAmountOptionsCollectionForOne:withCompletion:)
    func provideCurrencyAmountOptionsCollection(for intent: OneIntent) async throws -> INObjectCollection<INCurrencyAmount>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "providePaymentMethodOptionsCollection(for:)")
    @objc(providePaymentMethodOptionsCollectionForOne:withCompletion:)
    func providePaymentMethodOptionsCollection(for intent: OneIntent, with completion: @escaping (INObjectCollection<INPaymentMethod>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(providePaymentMethodOptionsCollectionForOne:withCompletion:)
    func providePaymentMethodOptionsCollection(for intent: OneIntent) async throws -> INObjectCollection<INPaymentMethod>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideDistanceOptionsCollection(for:)")
    @objc(provideDistanceOptionsCollectionForOne:withCompletion:)
    func provideDistanceOptionsCollection(for intent: OneIntent, with completion: @escaping (INObjectCollection<NSMeasurement>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideDistanceOptionsCollectionForOne:withCompletion:)
    func provideDistanceOptionsCollection(for intent: OneIntent) async throws -> INObjectCollection<NSMeasurement>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideEnergyOptionsCollection(for:)")
    @objc(provideEnergyOptionsCollectionForOne:withCompletion:)
    func provideEnergyOptionsCollection(for intent: OneIntent, with completion: @escaping (INObjectCollection<NSMeasurement>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideEnergyOptionsCollectionForOne:withCompletion:)
    func provideEnergyOptionsCollection(for intent: OneIntent) async throws -> INObjectCollection<NSMeasurement>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideMassOptionsCollection(for:)")
    @objc(provideMassOptionsCollectionForOne:withCompletion:)
    func provideMassOptionsCollection(for intent: OneIntent, with completion: @escaping (INObjectCollection<NSMeasurement>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideMassOptionsCollectionForOne:withCompletion:)
    func provideMassOptionsCollection(for intent: OneIntent) async throws -> INObjectCollection<NSMeasurement>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideSpeedOptionsCollection(for:)")
    @objc(provideSpeedOptionsCollectionForOne:withCompletion:)
    func provideSpeedOptionsCollection(for intent: OneIntent, with completion: @escaping (INObjectCollection<NSMeasurement>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideSpeedOptionsCollectionForOne:withCompletion:)
    func provideSpeedOptionsCollection(for intent: OneIntent) async throws -> INObjectCollection<NSMeasurement>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideTemperatureOptionsCollection(for:)")
    @objc(provideTemperatureOptionsCollectionForOne:withCompletion:)
    func provideTemperatureOptionsCollection(for intent: OneIntent, with completion: @escaping (INObjectCollection<NSMeasurement>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideTemperatureOptionsCollectionForOne:withCompletion:)
    func provideTemperatureOptionsCollection(for intent: OneIntent) async throws -> INObjectCollection<NSMeasurement>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideVolumeOptionsCollection(for:)")
    @objc(provideVolumeOptionsCollectionForOne:withCompletion:)
    func provideVolumeOptionsCollection(for intent: OneIntent, with completion: @escaping (INObjectCollection<NSMeasurement>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideVolumeOptionsCollectionForOne:withCompletion:)
    func provideVolumeOptionsCollection(for intent: OneIntent) async throws -> INObjectCollection<NSMeasurement>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideSpeakableStringOptionsCollection(for:)")
    @objc(provideSpeakableStringOptionsCollectionForOne:withCompletion:)
    func provideSpeakableStringOptionsCollection(for intent: OneIntent, with completion: @escaping (INObjectCollection<INSpeakableString>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideSpeakableStringOptionsCollectionForOne:withCompletion:)
    func provideSpeakableStringOptionsCollection(for intent: OneIntent) async throws -> INObjectCollection<INSpeakableString>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideImageOptionsCollection(for:)")
    @objc(provideImageOptionsCollectionForOne:withCompletion:)
    func provideImageOptionsCollection(for intent: OneIntent, with completion: @escaping (INObjectCollection<INImage>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideImageOptionsCollectionForOne:withCompletion:)
    func provideImageOptionsCollection(for intent: OneIntent) async throws -> INObjectCollection<INImage>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideDataOptionsCollection(for:)")
    @objc(provideDataOptionsCollectionForOne:withCompletion:)
    func provideDataOptionsCollection(for intent: OneIntent, with completion: @escaping (INObjectCollection<Data>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideDataOptionsCollectionForOne:withCompletion:)
    func provideDataOptionsCollection(for intent: OneIntent) async throws -> INObjectCollection<Data>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideObjectOptionsCollection(for:)")
    @objc(provideObjectOptionsCollectionForOne:withCompletion:)
    func provideObjectOptionsCollection(for intent: OneIntent, with completion: @escaping (INObjectCollection<Thing>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideObjectOptionsCollectionForOne:withCompletion:)
    func provideObjectOptionsCollection(for intent: OneIntent) async throws -> INObjectCollection<Thing>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideSizeOptionsCollection(for:)")
    @objc(provideSizeOptionsCollectionForOne:withCompletion:)
    func provideSizeOptionsCollection(for intent: OneIntent, with completion: @escaping (INObjectCollection<Int>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideSizeOptionsCollectionForOne:withCompletion:)
    func provideSizeOptionsCollection(for intent: OneIntent) async throws -> INObjectCollection<Int>
    @available(*, renamed: "confirm(intent:)")
    @objc(confirmOne:completion:)
    optional func confirm(intent: OneIntent, completion: @escaping (OneIntentResponse) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(confirmOne:completion:)
    optional func confirm(intent: OneIntent) async -> OneIntentResponse
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultStringForOne:)
    optional func defaultString(for intent: OneIntent) -> String?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultIntegerForOne:)
    optional func defaultInteger(for intent: OneIntent) -> NSNumber?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultDecimalForOne:)
    optional func defaultDecimal(for intent: OneIntent) -> NSNumber?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultDoubleForOne:)
    optional func defaultDouble(for intent: OneIntent) -> Double?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultBooleanForOne:)
    optional func defaultBoolean(for intent: OneIntent) -> NSNumber?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultDateForOne:)
    optional func defaultDate(for intent: OneIntent) -> Date?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultDateComponentsForOne:)
    optional func defaultDateComponents(for intent: OneIntent) -> DateComponents?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultDateComponentsRangeForOne:)
    optional func defaultDateComponentsRange(for intent: OneIntent) -> INDateComponentsRange?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultTimeIntervalForOne:)
    optional func defaultTimeInterval(for intent: OneIntent) -> NSNumber?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultPersonForOne:)
    optional func defaultPerson(for intent: OneIntent) -> INPerson?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultPlacemarkForOne:)
    optional func defaultPlacemark(for intent: OneIntent) -> CLPlacemark?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultLocationForOne:)
    optional func defaultLocation(for intent: OneIntent) -> CLLocation?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultUrlForOne:)
    optional func defaultUrl(for intent: OneIntent) -> URL?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultFileForOne:)
    optional func defaultFile(for intent: OneIntent) -> INFile?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultCurrencyAmountForOne:)
    optional func defaultCurrencyAmount(for intent: OneIntent) -> INCurrencyAmount?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultPaymentMethodForOne:)
    optional func defaultPaymentMethod(for intent: OneIntent) -> INPaymentMethod?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultDistanceForOne:)
    optional func defaultDistance(for intent: OneIntent) -> Measurement<UnitLength>?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultEnergyForOne:)
    optional func defaultEnergy(for intent: OneIntent) -> Measurement<UnitEnergy>?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultMassForOne:)
    optional func defaultMass(for intent: OneIntent) -> Measurement<UnitMass>?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultSpeedForOne:)
    optional func defaultSpeed(for intent: OneIntent) -> Measurement<UnitSpeed>?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultTemperatureForOne:)
    optional func defaultTemperature(for intent: OneIntent) -> Measurement<UnitTemperature>?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultVolumeForOne:)
    optional func defaultVolume(for intent: OneIntent) -> Measurement<UnitVolume>?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultSpeakableStringForOne:)
    optional func defaultSpeakableString(for intent: OneIntent) -> INSpeakableString?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultImageForOne:)
    optional func defaultImage(for intent: OneIntent) -> INImage?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultDataForOne:)
    optional func defaultData(for intent: OneIntent) -> Data?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultObjectForOne:)
    optional func defaultObject(for intent: OneIntent) -> Thing?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultSizeForOne:)
    optional func defaultSize(for intent: OneIntent) -> Size?
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideStringOptionsForOne:withCompletion:)
    optional func provideStringOptions(for intent: OneIntent, with completion: @escaping ([String]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideIntegerOptionsForOne:withCompletion:)
    optional func provideIntegerOptions(for intent: OneIntent, with completion: @escaping ([Int]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideDecimalOptionsForOne:withCompletion:)
    optional func provideDecimalOptions(for intent: OneIntent, with completion: @escaping ([Double]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideDoubleOptionsForOne:withCompletion:)
    optional func provideDoubleOptions(for intent: OneIntent, with completion: @escaping ([Double]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideBooleanOptionsForOne:withCompletion:)
    optional func provideBooleanOptions(for intent: OneIntent, with completion: @escaping ([NSNumber]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideDateOptionsForOne:withCompletion:)
    optional func provideDateOptions(for intent: OneIntent, with completion: @escaping ([Date]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideDateComponentsOptionsForOne:withCompletion:)
    optional func provideDateComponentsOptions(for intent: OneIntent, with completion: @escaping ([DateComponents]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideDateComponentsRangeOptionsForOne:withCompletion:)
    optional func provideDateComponentsRangeOptions(for intent: OneIntent, with completion: @escaping ([INDateComponentsRange]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideTimeIntervalOptionsForOne:withCompletion:)
    optional func provideTimeIntervalOptions(for intent: OneIntent, with completion: @escaping ([NSNumber]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(providePersonOptionsForOne:withCompletion:)
    optional func providePersonOptions(for intent: OneIntent, with completion: @escaping ([INPerson]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(providePlacemarkOptionsForOne:withCompletion:)
    optional func providePlacemarkOptions(for intent: OneIntent, with completion: @escaping ([CLPlacemark]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideLocationOptionsForOne:withCompletion:)
    optional func provideLocationOptions(for intent: OneIntent, with completion: @escaping ([CLLocation]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideUrlOptionsForOne:withCompletion:)
    optional func provideUrlOptions(for intent: OneIntent, with completion: @escaping ([URL]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideFileOptionsForOne:withCompletion:)
    optional func provideFileOptions(for intent: OneIntent, with completion: @escaping ([INFile]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideCurrencyAmountOptionsForOne:withCompletion:)
    optional func provideCurrencyAmountOptions(for intent: OneIntent, with completion: @escaping ([INCurrencyAmount]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(providePaymentMethodOptionsForOne:withCompletion:)
    optional func providePaymentMethodOptions(for intent: OneIntent, with completion: @escaping ([INPaymentMethod]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideDistanceOptionsForOne:withCompletion:)
    optional func provideDistanceOptions(for intent: OneIntent, with completion: @escaping ([Measurement<UnitLength>]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideEnergyOptionsForOne:withCompletion:)
    optional func provideEnergyOptions(for intent: OneIntent, with completion: @escaping ([Measurement<UnitEnergy>]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideMassOptionsForOne:withCompletion:)
    optional func provideMassOptions(for intent: OneIntent, with completion: @escaping ([Measurement<UnitMass>]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideSpeedOptionsForOne:withCompletion:)
    optional func provideSpeedOptions(for intent: OneIntent, with completion: @escaping ([Measurement<UnitSpeed>]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideTemperatureOptionsForOne:withCompletion:)
    optional func provideTemperatureOptions(for intent: OneIntent, with completion: @escaping ([Measurement<UnitTemperature>]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideVolumeOptionsForOne:withCompletion:)
    optional func provideVolumeOptions(for intent: OneIntent, with completion: @escaping ([Measurement<UnitVolume>]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideSpeakableStringOptionsForOne:withCompletion:)
    optional func provideSpeakableStringOptions(for intent: OneIntent, with completion: @escaping ([INSpeakableString]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideImageOptionsForOne:withCompletion:)
    optional func provideImageOptions(for intent: OneIntent, with completion: @escaping ([INImage]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideDataOptionsForOne:withCompletion:)
    optional func provideDataOptions(for intent: OneIntent, with completion: @escaping ([Data]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideObjectOptionsForOne:withCompletion:)
    optional func provideObjectOptions(for intent: OneIntent, with completion: @escaping ([Thing]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideSizeOptionsForOne:withCompletion:)
    optional func provideSizeOptions(for intent: OneIntent, with completion: @escaping ([Int]?, Error?) -> Swift.Void)
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc public enum OneIntentResponseCode: Int {
    case unspecified = 0
    case ready
    case continueInApp
    case inProgress
    case success
    case failure
    case failureRequiringAppLaunch
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(OneIntentResponse)
public class OneIntentResponse: INIntentResponse {
    @objc public fileprivate(set) var code: OneIntentResponseCode = .unspecified
    @objc(initWithCode:userActivity:)
    public convenience init(code: OneIntentResponseCode, userActivity: NSUserActivity?) {
        self.init()
        self.code = code
        self.userActivity = userActivity
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum OneIntegerUnsupportedReason: Int {
    case negativeNumbersNotSupported = 1
    case greaterThanMaximumValue
    case lessThanMinimumValue
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(OneIntegerResolutionResult)
public class OneIntegerResolutionResult: INIntegerResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: OneIntegerUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum OneDecimalUnsupportedReason: Int {
    case negativeNumbersNotSupported = 1
    case greaterThanMaximumValue
    case lessThanMinimumValue
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(OneDecimalResolutionResult)
public class OneDecimalResolutionResult: INDoubleResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: OneDecimalUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum OneCurrencyAmountUnsupportedReason: Int {
    case negativeNumbersNotSupported = 1
    case greaterThanMaximumValue
    case lessThanMinimumValue
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(OneCurrencyAmountResolutionResult)
public class OneCurrencyAmountResolutionResult: INCurrencyAmountResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: OneCurrencyAmountUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum OneDistanceUnsupportedReason: Int {
    case negativeNumbersNotSupported = 1
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(OneDistanceResolutionResult)
public class OneDistanceResolutionResult: INLengthResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: OneDistanceUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum OneEnergyUnsupportedReason: Int {
    case negativeNumbersNotSupported = 1
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(OneEnergyResolutionResult)
public class OneEnergyResolutionResult: INEnergyResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: OneEnergyUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum OneMassUnsupportedReason: Int {
    case negativeNumbersNotSupported = 1
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(OneMassResolutionResult)
public class OneMassResolutionResult: INMassResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: OneMassUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum OneSpeedUnsupportedReason: Int {
    case negativeNumbersNotSupported = 1
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(OneSpeedResolutionResult)
public class OneSpeedResolutionResult: INSpeedResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: OneSpeedUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum OneTemperatureUnsupportedReason: Int {
    case negativeNumbersNotSupported = 1
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(OneTemperatureResolutionResult)
public class OneTemperatureResolutionResult: INTemperatureResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: OneTemperatureUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum OneVolumeUnsupportedReason: Int {
    case negativeNumbersNotSupported = 1
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(OneVolumeResolutionResult)
public class OneVolumeResolutionResult: INVolumeResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: OneVolumeUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
#endif
