#if canImport(Intents)
import Intents
import CoreLocation
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(ManyIntent)
public class ManyIntent: INIntent {
    @NSManaged public var string: [String]?
    @NSManaged public var integer: [Int]?
    @NSManaged public var decimal: [Double]?
    @NSManaged public var double: [Double]
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @NSManaged public var boolean: [NSNumber]?
    @NSManaged public var date: [Date]?
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @NSManaged public var dateComponents: [DateComponents]?
    @NSManaged public var dateComponentsRange: [INDateComponentsRange]?
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @NSManaged public var timeInterval: [NSNumber]?
    @NSManaged public var person: [INPerson]?
    @NSManaged public var placemark: [CLPlacemark]?
    @NSManaged public var location: [CLLocation]?
    @NSManaged public var url: [URL]?
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @NSManaged public var file: [INFile]?
    @available(iOS 12.0, macOS 12.0, watchOS 5.0, *)
    @NSManaged public var currencyAmount: [INCurrencyAmount]?
    @NSManaged public var paymentMethod: [INPaymentMethod]?
    @NSManaged public var distance: [Measurement<UnitLength>]?
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @NSManaged public var energy: [Measurement<UnitEnergy>]?
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @NSManaged public var mass: [Measurement<UnitMass>]?
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @NSManaged public var speed: [Measurement<UnitSpeed>]?
    @NSManaged public var temperature: [Measurement<UnitTemperature>]?
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @NSManaged public var volume: [Measurement<UnitVolume>]?
    @NSManaged public var speakableString: [INSpeakableString]?
    @NSManaged public var image: [INImage]?
    @NSManaged public var data: [Data]?
    @NSManaged public var object: [Thing]?
    @NSManaged public var size: [Int]
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(ManyIntentHandling)
public protocol ManyIntentHandling: NSObjectProtocol {
    @available(*, renamed: "handle(intent:)")
    @objc(handleMany:completion:)
    func handle(intent: ManyIntent, completion: @escaping (ManyIntentResponse) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(handleMany:completion:)
    func handle(intent: ManyIntent) async -> ManyIntentResponse
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveString(for:)")
    @objc(resolveStringForMany:withCompletion:)
    func resolveString(for intent: ManyIntent, with completion: @escaping ([INStringResolutionResult]) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveStringForMany:withCompletion:)
    func resolveString(for intent: ManyIntent) async -> [INStringResolutionResult]
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveInteger(for:)")
    @objc(resolveIntegerForMany:withCompletion:)
    func resolveInteger(for intent: ManyIntent, with completion: @escaping ([ManyIntegerResolutionResult]) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveIntegerForMany:withCompletion:)
    func resolveInteger(for intent: ManyIntent) async -> [ManyIntegerResolutionResult]
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveDecimal(for:)")
    @objc(resolveDecimalForMany:withCompletion:)
    func resolveDecimal(for intent: ManyIntent, with completion: @escaping ([ManyDecimalResolutionResult]) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveDecimalForMany:withCompletion:)
    func resolveDecimal(for intent: ManyIntent) async -> [ManyDecimalResolutionResult]
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveDouble(for:)")
    @objc(resolveDoubleForMany:withCompletion:)
    func resolveDouble(for intent: ManyIntent, with completion: @escaping ([INDoubleResolutionResult]) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveDoubleForMany:withCompletion:)
    func resolveDouble(for intent: ManyIntent) async -> [INDoubleResolutionResult]
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveBoolean(for:)")
    @objc(resolveBooleanForMany:withCompletion:)
    func resolveBoolean(for intent: ManyIntent, with completion: @escaping ([INBooleanResolutionResult]) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveBooleanForMany:withCompletion:)
    func resolveBoolean(for intent: ManyIntent) async -> [INBooleanResolutionResult]
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveDateComponents(for:)")
    @objc(resolveDateComponentsForMany:withCompletion:)
    func resolveDateComponents(for intent: ManyIntent, with completion: @escaping ([INDateComponentsResolutionResult]) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveDateComponentsForMany:withCompletion:)
    func resolveDateComponents(for intent: ManyIntent) async -> [INDateComponentsResolutionResult]
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveDateComponentsRange(for:)")
    @objc(resolveDateComponentsRangeForMany:withCompletion:)
    func resolveDateComponentsRange(for intent: ManyIntent, with completion: @escaping ([INDateComponentsRangeResolutionResult]) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveDateComponentsRangeForMany:withCompletion:)
    func resolveDateComponentsRange(for intent: ManyIntent) async -> [INDateComponentsRangeResolutionResult]
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveTimeInterval(for:)")
    @objc(resolveTimeIntervalForMany:withCompletion:)
    func resolveTimeInterval(for intent: ManyIntent, with completion: @escaping ([INTimeIntervalResolutionResult]) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveTimeIntervalForMany:withCompletion:)
    func resolveTimeInterval(for intent: ManyIntent) async -> [INTimeIntervalResolutionResult]
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolvePerson(for:)")
    @objc(resolvePersonForMany:withCompletion:)
    func resolvePerson(for intent: ManyIntent, with completion: @escaping ([INPersonResolutionResult]) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolvePersonForMany:withCompletion:)
    func resolvePerson(for intent: ManyIntent) async -> [INPersonResolutionResult]
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolvePlacemark(for:)")
    @objc(resolvePlacemarkForMany:withCompletion:)
    func resolvePlacemark(for intent: ManyIntent, with completion: @escaping ([INPlacemarkResolutionResult]) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolvePlacemarkForMany:withCompletion:)
    func resolvePlacemark(for intent: ManyIntent) async -> [INPlacemarkResolutionResult]
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveUrl(for:)")
    @objc(resolveUrlForMany:withCompletion:)
    func resolveUrl(for intent: ManyIntent, with completion: @escaping ([INURLResolutionResult]) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveUrlForMany:withCompletion:)
    func resolveUrl(for intent: ManyIntent) async -> [INURLResolutionResult]
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveFile(for:)")
    @objc(resolveFileForMany:withCompletion:)
    func resolveFile(for intent: ManyIntent, with completion: @escaping ([INFileResolutionResult]) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveFileForMany:withCompletion:)
    func resolveFile(for intent: ManyIntent) async -> [INFileResolutionResult]
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveCurrencyAmount(for:)")
    @objc(resolveCurrencyAmountForMany:withCompletion:)
    func resolveCurrencyAmount(for intent: ManyIntent, with completion: @escaping ([ManyCurrencyAmountResolutionResult]) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveCurrencyAmountForMany:withCompletion:)
    func resolveCurrencyAmount(for intent: ManyIntent) async -> [ManyCurrencyAmountResolutionResult]
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolvePaymentMethod(for:)")
    @objc(resolvePaymentMethodForMany:withCompletion:)
    func resolvePaymentMethod(for intent: ManyIntent, with completion: @escaping ([INPaymentMethodResolutionResult]) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolvePaymentMethodForMany:withCompletion:)
    func resolvePaymentMethod(for intent: ManyIntent) async -> [INPaymentMethodResolutionResult]
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveDistance(for:)")
    @objc(resolveDistanceForMany:withCompletion:)
    func resolveDistance(for intent: ManyIntent, with completion: @escaping ([ManyDistanceResolutionResult]) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveDistanceForMany:withCompletion:)
    func resolveDistance(for intent: ManyIntent) async -> [ManyDistanceResolutionResult]
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveEnergy(for:)")
    @objc(resolveEnergyForMany:withCompletion:)
    func resolveEnergy(for intent: ManyIntent, with completion: @escaping ([ManyEnergyResolutionResult]) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveEnergyForMany:withCompletion:)
    func resolveEnergy(for intent: ManyIntent) async -> [ManyEnergyResolutionResult]
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveMass(for:)")
    @objc(resolveMassForMany:withCompletion:)
    func resolveMass(for intent: ManyIntent, with completion: @escaping ([ManyMassResolutionResult]) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveMassForMany:withCompletion:)
    func resolveMass(for intent: ManyIntent) async -> [ManyMassResolutionResult]
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveSpeed(for:)")
    @objc(resolveSpeedForMany:withCompletion:)
    func resolveSpeed(for intent: ManyIntent, with completion: @escaping ([ManySpeedResolutionResult]) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveSpeedForMany:withCompletion:)
    func resolveSpeed(for intent: ManyIntent) async -> [ManySpeedResolutionResult]
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveTemperature(for:)")
    @objc(resolveTemperatureForMany:withCompletion:)
    func resolveTemperature(for intent: ManyIntent, with completion: @escaping ([ManyTemperatureResolutionResult]) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveTemperatureForMany:withCompletion:)
    func resolveTemperature(for intent: ManyIntent) async -> [ManyTemperatureResolutionResult]
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveVolume(for:)")
    @objc(resolveVolumeForMany:withCompletion:)
    func resolveVolume(for intent: ManyIntent, with completion: @escaping ([ManyVolumeResolutionResult]) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveVolumeForMany:withCompletion:)
    func resolveVolume(for intent: ManyIntent) async -> [ManyVolumeResolutionResult]
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveSpeakableString(for:)")
    @objc(resolveSpeakableStringForMany:withCompletion:)
    func resolveSpeakableString(for intent: ManyIntent, with completion: @escaping ([INSpeakableStringResolutionResult]) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveSpeakableStringForMany:withCompletion:)
    func resolveSpeakableString(for intent: ManyIntent) async -> [INSpeakableStringResolutionResult]
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveObject(for:)")
    @objc(resolveObjectForMany:withCompletion:)
    func resolveObject(for intent: ManyIntent, with completion: @escaping ([ThingResolutionResult]) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveObjectForMany:withCompletion:)
    func resolveObject(for intent: ManyIntent) async -> [ThingResolutionResult]
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @available(*, renamed: "resolveSize(for:)")
    @objc(resolveSizeForMany:withCompletion:)
    func resolveSize(for intent: ManyIntent, with completion: @escaping ([SizeResolutionResult]) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(resolveSizeForMany:withCompletion:)
    func resolveSize(for intent: ManyIntent) async -> [SizeResolutionResult]
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideStringOptionsCollection(for:searchTerm:)")
    @objc(provideStringOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideStringOptionsCollection(for intent: ManyIntent, searchTerm: String?, with completion: @escaping (INObjectCollection<NSString>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideStringOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideStringOptionsCollection(for intent: ManyIntent, searchTerm: String?) async throws -> INObjectCollection<NSString>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideIntegerOptionsCollection(for:searchTerm:)")
    @objc(provideIntegerOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideIntegerOptionsCollection(for intent: ManyIntent, searchTerm: String?, with completion: @escaping (INObjectCollection<Int>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideIntegerOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideIntegerOptionsCollection(for intent: ManyIntent, searchTerm: String?) async throws -> INObjectCollection<Int>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideDecimalOptionsCollection(for:searchTerm:)")
    @objc(provideDecimalOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideDecimalOptionsCollection(for intent: ManyIntent, searchTerm: String?, with completion: @escaping (INObjectCollection<Double>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideDecimalOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideDecimalOptionsCollection(for intent: ManyIntent, searchTerm: String?) async throws -> INObjectCollection<Double>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideDoubleOptionsCollection(for:searchTerm:)")
    @objc(provideDoubleOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideDoubleOptionsCollection(for intent: ManyIntent, searchTerm: String?, with completion: @escaping (INObjectCollection<Double>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideDoubleOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideDoubleOptionsCollection(for intent: ManyIntent, searchTerm: String?) async throws -> INObjectCollection<Double>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideBooleanOptionsCollection(for:searchTerm:)")
    @objc(provideBooleanOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideBooleanOptionsCollection(for intent: ManyIntent, searchTerm: String?, with completion: @escaping (INObjectCollection<NSNumber>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideBooleanOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideBooleanOptionsCollection(for intent: ManyIntent, searchTerm: String?) async throws -> INObjectCollection<NSNumber>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideDateOptionsCollection(for:searchTerm:)")
    @objc(provideDateOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideDateOptionsCollection(for intent: ManyIntent, searchTerm: String?, with completion: @escaping (INObjectCollection<Date>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideDateOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideDateOptionsCollection(for intent: ManyIntent, searchTerm: String?) async throws -> INObjectCollection<Date>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideDateComponentsOptionsCollection(for:searchTerm:)")
    @objc(provideDateComponentsOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideDateComponentsOptionsCollection(for intent: ManyIntent, searchTerm: String?, with completion: @escaping (INObjectCollection<NSDateComponents>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideDateComponentsOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideDateComponentsOptionsCollection(for intent: ManyIntent, searchTerm: String?) async throws -> INObjectCollection<NSDateComponents>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideDateComponentsRangeOptionsCollection(for:searchTerm:)")
    @objc(provideDateComponentsRangeOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideDateComponentsRangeOptionsCollection(for intent: ManyIntent, searchTerm: String?, with completion: @escaping (INObjectCollection<INDateComponentsRange>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideDateComponentsRangeOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideDateComponentsRangeOptionsCollection(for intent: ManyIntent, searchTerm: String?) async throws -> INObjectCollection<INDateComponentsRange>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideTimeIntervalOptionsCollection(for:searchTerm:)")
    @objc(provideTimeIntervalOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideTimeIntervalOptionsCollection(for intent: ManyIntent, searchTerm: String?, with completion: @escaping (INObjectCollection<NSNumber>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideTimeIntervalOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideTimeIntervalOptionsCollection(for intent: ManyIntent, searchTerm: String?) async throws -> INObjectCollection<NSNumber>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "providePersonOptionsCollection(for:searchTerm:)")
    @objc(providePersonOptionsCollectionForMany:searchTerm:withCompletion:)
    func providePersonOptionsCollection(for intent: ManyIntent, searchTerm: String?, with completion: @escaping (INObjectCollection<INPerson>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(providePersonOptionsCollectionForMany:searchTerm:withCompletion:)
    func providePersonOptionsCollection(for intent: ManyIntent, searchTerm: String?) async throws -> INObjectCollection<INPerson>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "providePlacemarkOptionsCollection(for:searchTerm:)")
    @objc(providePlacemarkOptionsCollectionForMany:searchTerm:withCompletion:)
    func providePlacemarkOptionsCollection(for intent: ManyIntent, searchTerm: String?, with completion: @escaping (INObjectCollection<CLPlacemark>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(providePlacemarkOptionsCollectionForMany:searchTerm:withCompletion:)
    func providePlacemarkOptionsCollection(for intent: ManyIntent, searchTerm: String?) async throws -> INObjectCollection<CLPlacemark>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideLocationOptionsCollection(for:searchTerm:)")
    @objc(provideLocationOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideLocationOptionsCollection(for intent: ManyIntent, searchTerm: String?, with completion: @escaping (INObjectCollection<CLLocation>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideLocationOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideLocationOptionsCollection(for intent: ManyIntent, searchTerm: String?) async throws -> INObjectCollection<CLLocation>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideUrlOptionsCollection(for:searchTerm:)")
    @objc(provideUrlOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideUrlOptionsCollection(for intent: ManyIntent, searchTerm: String?, with completion: @escaping (INObjectCollection<NSURL>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideUrlOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideUrlOptionsCollection(for intent: ManyIntent, searchTerm: String?) async throws -> INObjectCollection<NSURL>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideFileOptionsCollection(for:searchTerm:)")
    @objc(provideFileOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideFileOptionsCollection(for intent: ManyIntent, searchTerm: String?, with completion: @escaping (INObjectCollection<INFile>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideFileOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideFileOptionsCollection(for intent: ManyIntent, searchTerm: String?) async throws -> INObjectCollection<INFile>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideCurrencyAmountOptionsCollection(for:searchTerm:)")
    @objc(provideCurrencyAmountOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideCurrencyAmountOptionsCollection(for intent: ManyIntent, searchTerm: String?, with completion: @escaping (INObjectCollection<INCurrencyAmount>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideCurrencyAmountOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideCurrencyAmountOptionsCollection(for intent: ManyIntent, searchTerm: String?) async throws -> INObjectCollection<INCurrencyAmount>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "providePaymentMethodOptionsCollection(for:searchTerm:)")
    @objc(providePaymentMethodOptionsCollectionForMany:searchTerm:withCompletion:)
    func providePaymentMethodOptionsCollection(for intent: ManyIntent, searchTerm: String?, with completion: @escaping (INObjectCollection<INPaymentMethod>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(providePaymentMethodOptionsCollectionForMany:searchTerm:withCompletion:)
    func providePaymentMethodOptionsCollection(for intent: ManyIntent, searchTerm: String?) async throws -> INObjectCollection<INPaymentMethod>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideDistanceOptionsCollection(for:searchTerm:)")
    @objc(provideDistanceOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideDistanceOptionsCollection(for intent: ManyIntent, searchTerm: String?, with completion: @escaping (INObjectCollection<NSMeasurement>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideDistanceOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideDistanceOptionsCollection(for intent: ManyIntent, searchTerm: String?) async throws -> INObjectCollection<NSMeasurement>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideEnergyOptionsCollection(for:searchTerm:)")
    @objc(provideEnergyOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideEnergyOptionsCollection(for intent: ManyIntent, searchTerm: String?, with completion: @escaping (INObjectCollection<NSMeasurement>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideEnergyOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideEnergyOptionsCollection(for intent: ManyIntent, searchTerm: String?) async throws -> INObjectCollection<NSMeasurement>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideMassOptionsCollection(for:searchTerm:)")
    @objc(provideMassOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideMassOptionsCollection(for intent: ManyIntent, searchTerm: String?, with completion: @escaping (INObjectCollection<NSMeasurement>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideMassOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideMassOptionsCollection(for intent: ManyIntent, searchTerm: String?) async throws -> INObjectCollection<NSMeasurement>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideSpeedOptionsCollection(for:searchTerm:)")
    @objc(provideSpeedOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideSpeedOptionsCollection(for intent: ManyIntent, searchTerm: String?, with completion: @escaping (INObjectCollection<NSMeasurement>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideSpeedOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideSpeedOptionsCollection(for intent: ManyIntent, searchTerm: String?) async throws -> INObjectCollection<NSMeasurement>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideTemperatureOptionsCollection(for:searchTerm:)")
    @objc(provideTemperatureOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideTemperatureOptionsCollection(for intent: ManyIntent, searchTerm: String?, with completion: @escaping (INObjectCollection<NSMeasurement>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideTemperatureOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideTemperatureOptionsCollection(for intent: ManyIntent, searchTerm: String?) async throws -> INObjectCollection<NSMeasurement>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideVolumeOptionsCollection(for:searchTerm:)")
    @objc(provideVolumeOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideVolumeOptionsCollection(for intent: ManyIntent, searchTerm: String?, with completion: @escaping (INObjectCollection<NSMeasurement>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideVolumeOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideVolumeOptionsCollection(for intent: ManyIntent, searchTerm: String?) async throws -> INObjectCollection<NSMeasurement>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideSpeakableStringOptionsCollection(for:searchTerm:)")
    @objc(provideSpeakableStringOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideSpeakableStringOptionsCollection(for intent: ManyIntent, searchTerm: String?, with completion: @escaping (INObjectCollection<INSpeakableString>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideSpeakableStringOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideSpeakableStringOptionsCollection(for intent: ManyIntent, searchTerm: String?) async throws -> INObjectCollection<INSpeakableString>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideImageOptionsCollection(for:searchTerm:)")
    @objc(provideImageOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideImageOptionsCollection(for intent: ManyIntent, searchTerm: String?, with completion: @escaping (INObjectCollection<INImage>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideImageOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideImageOptionsCollection(for intent: ManyIntent, searchTerm: String?) async throws -> INObjectCollection<INImage>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideDataOptionsCollection(for:searchTerm:)")
    @objc(provideDataOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideDataOptionsCollection(for intent: ManyIntent, searchTerm: String?, with completion: @escaping (INObjectCollection<Data>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideDataOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideDataOptionsCollection(for intent: ManyIntent, searchTerm: String?) async throws -> INObjectCollection<Data>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideObjectOptionsCollection(for:searchTerm:)")
    @objc(provideObjectOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideObjectOptionsCollection(for intent: ManyIntent, searchTerm: String?, with completion: @escaping (INObjectCollection<Thing>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideObjectOptionsCollectionForMany:searchTerm:withCompletion:)
    func provideObjectOptionsCollection(for intent: ManyIntent, searchTerm: String?) async throws -> INObjectCollection<Thing>
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @available(*, renamed: "provideSizeOptionsCollection(for:)")
    @objc(provideSizeOptionsCollectionForMany:withCompletion:)
    func provideSizeOptionsCollection(for intent: ManyIntent, with completion: @escaping (INObjectCollection<Int>?, Error?) -> Swift.Void)
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(provideSizeOptionsCollectionForMany:withCompletion:)
    func provideSizeOptionsCollection(for intent: ManyIntent) async throws -> INObjectCollection<Int>
    @available(*, renamed: "confirm(intent:)")
    @objc(confirmMany:completion:)
    optional func confirm(intent: ManyIntent, completion: @escaping (ManyIntentResponse) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(confirmMany:completion:)
    optional func confirm(intent: ManyIntent) async -> ManyIntentResponse
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultStringForMany:)
    optional func defaultString(for intent: ManyIntent) -> [String]?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultIntegerForMany:)
    optional func defaultInteger(for intent: ManyIntent) -> [Int]?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultDecimalForMany:)
    optional func defaultDecimal(for intent: ManyIntent) -> [Double]?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultDoubleForMany:)
    optional func defaultDouble(for intent: ManyIntent) -> [Double]?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultBooleanForMany:)
    optional func defaultBoolean(for intent: ManyIntent) -> [NSNumber]?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultDateForMany:)
    optional func defaultDate(for intent: ManyIntent) -> [Date]?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultDateComponentsForMany:)
    optional func defaultDateComponents(for intent: ManyIntent) -> [DateComponents]?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultDateComponentsRangeForMany:)
    optional func defaultDateComponentsRange(for intent: ManyIntent) -> [INDateComponentsRange]?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultTimeIntervalForMany:)
    optional func defaultTimeInterval(for intent: ManyIntent) -> [NSNumber]?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultPersonForMany:)
    optional func defaultPerson(for intent: ManyIntent) -> [INPerson]?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultPlacemarkForMany:)
    optional func defaultPlacemark(for intent: ManyIntent) -> [CLPlacemark]?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultLocationForMany:)
    optional func defaultLocation(for intent: ManyIntent) -> [CLLocation]?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultUrlForMany:)
    optional func defaultUrl(for intent: ManyIntent) -> [URL]?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultFileForMany:)
    optional func defaultFile(for intent: ManyIntent) -> [INFile]?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultCurrencyAmountForMany:)
    optional func defaultCurrencyAmount(for intent: ManyIntent) -> [INCurrencyAmount]?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultPaymentMethodForMany:)
    optional func defaultPaymentMethod(for intent: ManyIntent) -> [INPaymentMethod]?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultDistanceForMany:)
    optional func defaultDistance(for intent: ManyIntent) -> [Measurement<UnitLength>]?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultEnergyForMany:)
    optional func defaultEnergy(for intent: ManyIntent) -> [Measurement<UnitEnergy>]?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultMassForMany:)
    optional func defaultMass(for intent: ManyIntent) -> [Measurement<UnitMass>]?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultSpeedForMany:)
    optional func defaultSpeed(for intent: ManyIntent) -> [Measurement<UnitSpeed>]?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultTemperatureForMany:)
    optional func defaultTemperature(for intent: ManyIntent) -> [Measurement<UnitTemperature>]?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultVolumeForMany:)
    optional func defaultVolume(for intent: ManyIntent) -> [Measurement<UnitVolume>]?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultSpeakableStringForMany:)
    optional func defaultSpeakableString(for intent: ManyIntent) -> [INSpeakableString]?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultImageForMany:)
    optional func defaultImage(for intent: ManyIntent) -> [INImage]?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultDataForMany:)
    optional func defaultData(for intent: ManyIntent) -> [Data]?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultObjectForMany:)
    optional func defaultObject(for intent: ManyIntent) -> [Thing]?
    @available(iOS 14.0, macOS 11.0, watchOS 7.0, *)
    @objc(defaultSizeForMany:)
    optional func defaultSize(for intent: ManyIntent) -> [Int]?
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideStringOptionsForMany:withCompletion:)
    optional func provideStringOptions(for intent: ManyIntent, with completion: @escaping ([String]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideIntegerOptionsForMany:withCompletion:)
    optional func provideIntegerOptions(for intent: ManyIntent, with completion: @escaping ([Int]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideDecimalOptionsForMany:withCompletion:)
    optional func provideDecimalOptions(for intent: ManyIntent, with completion: @escaping ([Double]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideDoubleOptionsForMany:withCompletion:)
    optional func provideDoubleOptions(for intent: ManyIntent, with completion: @escaping ([Double]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideBooleanOptionsForMany:withCompletion:)
    optional func provideBooleanOptions(for intent: ManyIntent, with completion: @escaping ([NSNumber]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideDateOptionsForMany:withCompletion:)
    optional func provideDateOptions(for intent: ManyIntent, with completion: @escaping ([Date]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideDateComponentsOptionsForMany:withCompletion:)
    optional func provideDateComponentsOptions(for intent: ManyIntent, with completion: @escaping ([DateComponents]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideDateComponentsRangeOptionsForMany:withCompletion:)
    optional func provideDateComponentsRangeOptions(for intent: ManyIntent, with completion: @escaping ([INDateComponentsRange]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideTimeIntervalOptionsForMany:withCompletion:)
    optional func provideTimeIntervalOptions(for intent: ManyIntent, with completion: @escaping ([NSNumber]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(providePersonOptionsForMany:withCompletion:)
    optional func providePersonOptions(for intent: ManyIntent, with completion: @escaping ([INPerson]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(providePlacemarkOptionsForMany:withCompletion:)
    optional func providePlacemarkOptions(for intent: ManyIntent, with completion: @escaping ([CLPlacemark]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideLocationOptionsForMany:withCompletion:)
    optional func provideLocationOptions(for intent: ManyIntent, with completion: @escaping ([CLLocation]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideUrlOptionsForMany:withCompletion:)
    optional func provideUrlOptions(for intent: ManyIntent, with completion: @escaping ([URL]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideFileOptionsForMany:withCompletion:)
    optional func provideFileOptions(for intent: ManyIntent, with completion: @escaping ([INFile]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideCurrencyAmountOptionsForMany:withCompletion:)
    optional func provideCurrencyAmountOptions(for intent: ManyIntent, with completion: @escaping ([INCurrencyAmount]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(providePaymentMethodOptionsForMany:withCompletion:)
    optional func providePaymentMethodOptions(for intent: ManyIntent, with completion: @escaping ([INPaymentMethod]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideDistanceOptionsForMany:withCompletion:)
    optional func provideDistanceOptions(for intent: ManyIntent, with completion: @escaping ([Measurement<UnitLength>]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideEnergyOptionsForMany:withCompletion:)
    optional func provideEnergyOptions(for intent: ManyIntent, with completion: @escaping ([Measurement<UnitEnergy>]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideMassOptionsForMany:withCompletion:)
    optional func provideMassOptions(for intent: ManyIntent, with completion: @escaping ([Measurement<UnitMass>]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideSpeedOptionsForMany:withCompletion:)
    optional func provideSpeedOptions(for intent: ManyIntent, with completion: @escaping ([Measurement<UnitSpeed>]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideTemperatureOptionsForMany:withCompletion:)
    optional func provideTemperatureOptions(for intent: ManyIntent, with completion: @escaping ([Measurement<UnitTemperature>]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideVolumeOptionsForMany:withCompletion:)
    optional func provideVolumeOptions(for intent: ManyIntent, with completion: @escaping ([Measurement<UnitVolume>]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideSpeakableStringOptionsForMany:withCompletion:)
    optional func provideSpeakableStringOptions(for intent: ManyIntent, with completion: @escaping ([INSpeakableString]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideImageOptionsForMany:withCompletion:)
    optional func provideImageOptions(for intent: ManyIntent, with completion: @escaping ([INImage]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideDataOptionsForMany:withCompletion:)
    optional func provideDataOptions(for intent: ManyIntent, with completion: @escaping ([Data]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideObjectOptionsForMany:withCompletion:)
    optional func provideObjectOptions(for intent: ManyIntent, with completion: @escaping ([Thing]?, Error?) -> Swift.Void)
    @available(iOS, introduced: 13.0, deprecated: 14.0, message: "")
    @available(watchOS, introduced: 6.0, deprecated: 7.0, message: "")
    @objc(provideSizeOptionsForMany:withCompletion:)
    optional func provideSizeOptions(for intent: ManyIntent, with completion: @escaping ([Int]?, Error?) -> Swift.Void)
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc public enum ManyIntentResponseCode: Int {
    case unspecified = 0
    case ready
    case continueInApp
    case inProgress
    case success
    case failure
    case failureRequiringAppLaunch
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(ManyIntentResponse)
public class ManyIntentResponse: INIntentResponse {
    @objc public fileprivate(set) var code: ManyIntentResponseCode = .unspecified
    @objc(initWithCode:userActivity:)
    public convenience init(code: ManyIntentResponseCode, userActivity: NSUserActivity?) {
        self.init()
        self.code = code
        self.userActivity = userActivity
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum ManyIntegerUnsupportedReason: Int {
    case negativeNumbersNotSupported = 1
    case greaterThanMaximumValue
    case lessThanMinimumValue
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(ManyIntegerResolutionResult)
public class ManyIntegerResolutionResult: INIntegerResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: ManyIntegerUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum ManyDecimalUnsupportedReason: Int {
    case negativeNumbersNotSupported = 1
    case greaterThanMaximumValue
    case lessThanMinimumValue
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(ManyDecimalResolutionResult)
public class ManyDecimalResolutionResult: INDoubleResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: ManyDecimalUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum ManyCurrencyAmountUnsupportedReason: Int {
    case negativeNumbersNotSupported = 1
    case greaterThanMaximumValue
    case lessThanMinimumValue
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(ManyCurrencyAmountResolutionResult)
public class ManyCurrencyAmountResolutionResult: INCurrencyAmountResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: ManyCurrencyAmountUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum ManyDistanceUnsupportedReason: Int {
    case negativeNumbersNotSupported = 1
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(ManyDistanceResolutionResult)
public class ManyDistanceResolutionResult: INLengthResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: ManyDistanceUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum ManyEnergyUnsupportedReason: Int {
    case negativeNumbersNotSupported = 1
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(ManyEnergyResolutionResult)
public class ManyEnergyResolutionResult: INEnergyResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: ManyEnergyUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum ManyMassUnsupportedReason: Int {
    case negativeNumbersNotSupported = 1
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(ManyMassResolutionResult)
public class ManyMassResolutionResult: INMassResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: ManyMassUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum ManySpeedUnsupportedReason: Int {
    case negativeNumbersNotSupported = 1
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(ManySpeedResolutionResult)
public class ManySpeedResolutionResult: INSpeedResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: ManySpeedUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum ManyTemperatureUnsupportedReason: Int {
    case negativeNumbersNotSupported = 1
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(ManyTemperatureResolutionResult)
public class ManyTemperatureResolutionResult: INTemperatureResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: ManyTemperatureUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc public enum ManyVolumeUnsupportedReason: Int {
    case negativeNumbersNotSupported = 1
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
@objc(ManyVolumeResolutionResult)
public class ManyVolumeResolutionResult: INVolumeResolutionResult {
    @objc(unsupportedForReason:)
    public class func unsupported(forReason reason: ManyVolumeUnsupportedReason) -> Self {
        return __unsupported(withReason: reason.rawValue)
    }
}
#endif
