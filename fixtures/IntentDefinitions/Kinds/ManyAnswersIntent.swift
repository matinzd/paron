#if canImport(Intents)
import Intents
import CoreLocation
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(ManyAnswersIntent)
public class ManyAnswersIntent: INIntent {
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(ManyAnswersIntentHandling)
public protocol ManyAnswersIntentHandling: NSObjectProtocol {
    @available(*, renamed: "handle(intent:)")
    @objc(handleManyAnswers:completion:)
    func handle(intent: ManyAnswersIntent, completion: @escaping (ManyAnswersIntentResponse) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(handleManyAnswers:completion:)
    func handle(intent: ManyAnswersIntent) async -> ManyAnswersIntentResponse
    @available(*, renamed: "confirm(intent:)")
    @objc(confirmManyAnswers:completion:)
    optional func confirm(intent: ManyAnswersIntent, completion: @escaping (ManyAnswersIntentResponse) -> Swift.Void)
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @objc(confirmManyAnswers:completion:)
    optional func confirm(intent: ManyAnswersIntent) async -> ManyAnswersIntentResponse
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc public enum ManyAnswersIntentResponseCode: Int {
    case unspecified = 0
    case ready
    case continueInApp
    case inProgress
    case success
    case failure
    case failureRequiringAppLaunch
    case withString = 100
    case withInteger
    case withDecimal
    case withDouble
    case withBoolean
    case withDate
    case withDateComponents
    case withDateComponentsRange
    case withTimeInterval
    case withPerson
    case withPlacemark
    case withLocation
    case withURL
    case withFile
    case withCurrencyAmount
    case withPaymentMethod
    case withDistance
    case withEnergy
    case withMass
    case withSpeed
    case withTemperature
    case withVolume
    case withSpeakableString
    case withImage
    case withData
    case withObject
}
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(ManyAnswersIntentResponse)
public class ManyAnswersIntentResponse: INIntentResponse {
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
    @objc public fileprivate(set) var code: ManyAnswersIntentResponseCode = .unspecified
    @objc(initWithCode:userActivity:)
    public convenience init(code: ManyAnswersIntentResponseCode, userActivity: NSUserActivity?) {
        self.init()
        self.code = code
        self.userActivity = userActivity
    }
    @objc(successIntentResponseWithString:size:)
    public static func success(string: [String], size: [Int]) -> ManyAnswersIntentResponse {
        let intentResponse = ManyAnswersIntentResponse(code: .success, userActivity: nil)
        intentResponse.string = string
        intentResponse.size = size
        return intentResponse
    }
    @objc(withStringIntentResponseWithString:)
    public static func withString(_ string: [String]) -> ManyAnswersIntentResponse {
        let intentResponse = ManyAnswersIntentResponse(code: .withString, userActivity: nil)
        intentResponse.string = string
        return intentResponse
    }
    @objc(withIntegerIntentResponseWithInteger:)
    public static func withInteger(_ integer: [Int]) -> ManyAnswersIntentResponse {
        let intentResponse = ManyAnswersIntentResponse(code: .withInteger, userActivity: nil)
        intentResponse.integer = integer
        return intentResponse
    }
    @objc(withDecimalIntentResponseWithDecimal:)
    public static func withDecimal(_ decimal: [Double]) -> ManyAnswersIntentResponse {
        let intentResponse = ManyAnswersIntentResponse(code: .withDecimal, userActivity: nil)
        intentResponse.decimal = decimal
        return intentResponse
    }
    @objc(withDoubleIntentResponseWithDouble:)
    public static func withDouble(_ double: [Double]) -> ManyAnswersIntentResponse {
        let intentResponse = ManyAnswersIntentResponse(code: .withDouble, userActivity: nil)
        intentResponse.double = double
        return intentResponse
    }
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @objc(withBooleanIntentResponseWithBoolean:)
    public static func withBoolean(_ boolean: [NSNumber]) -> ManyAnswersIntentResponse {
        let intentResponse = ManyAnswersIntentResponse(code: .withBoolean, userActivity: nil)
        intentResponse.boolean = boolean
        return intentResponse
    }
    @objc(withDateIntentResponseWithDate:)
    public static func withDate(_ date: [Date]) -> ManyAnswersIntentResponse {
        let intentResponse = ManyAnswersIntentResponse(code: .withDate, userActivity: nil)
        intentResponse.date = date
        return intentResponse
    }
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @objc(withDateComponentsIntentResponseWithDateComponents:)
    public static func withDateComponents(_ dateComponents: [DateComponents]) -> ManyAnswersIntentResponse {
        let intentResponse = ManyAnswersIntentResponse(code: .withDateComponents, userActivity: nil)
        intentResponse.dateComponents = dateComponents
        return intentResponse
    }
    @objc(withDateComponentsRangeIntentResponseWithDateComponentsRange:)
    public static func withDateComponentsRange(_ dateComponentsRange: [INDateComponentsRange]) -> ManyAnswersIntentResponse {
        let intentResponse = ManyAnswersIntentResponse(code: .withDateComponentsRange, userActivity: nil)
        intentResponse.dateComponentsRange = dateComponentsRange
        return intentResponse
    }
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @objc(withTimeIntervalIntentResponseWithTimeInterval:)
    public static func withTimeInterval(_ timeInterval: [NSNumber]) -> ManyAnswersIntentResponse {
        let intentResponse = ManyAnswersIntentResponse(code: .withTimeInterval, userActivity: nil)
        intentResponse.timeInterval = timeInterval
        return intentResponse
    }
    @objc(withPersonIntentResponseWithPerson:)
    public static func withPerson(_ person: [INPerson]) -> ManyAnswersIntentResponse {
        let intentResponse = ManyAnswersIntentResponse(code: .withPerson, userActivity: nil)
        intentResponse.person = person
        return intentResponse
    }
    @objc(withPlacemarkIntentResponseWithPlacemark:)
    public static func withPlacemark(_ placemark: [CLPlacemark]) -> ManyAnswersIntentResponse {
        let intentResponse = ManyAnswersIntentResponse(code: .withPlacemark, userActivity: nil)
        intentResponse.placemark = placemark
        return intentResponse
    }
    @objc(withLocationIntentResponseWithLocation:)
    public static func withLocation(_ location: [CLLocation]) -> ManyAnswersIntentResponse {
        let intentResponse = ManyAnswersIntentResponse(code: .withLocation, userActivity: nil)
        intentResponse.location = location
        return intentResponse
    }
    @objc(withURLIntentResponseWithUrl:)
    public static func withURL(url: [URL]) -> ManyAnswersIntentResponse {
        let intentResponse = ManyAnswersIntentResponse(code: .withURL, userActivity: nil)
        intentResponse.url = url
        return intentResponse
    }
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @objc(withFileIntentResponseWithFile:)
    public static func withFile(_ file: [INFile]) -> ManyAnswersIntentResponse {
        let intentResponse = ManyAnswersIntentResponse(code: .withFile, userActivity: nil)
        intentResponse.file = file
        return intentResponse
    }
    @available(iOS 12.0, macOS 12.0, watchOS 5.0, *)
    @objc(withCurrencyAmountIntentResponseWithCurrencyAmount:)
    public static func withCurrencyAmount(_ currencyAmount: [INCurrencyAmount]) -> ManyAnswersIntentResponse {
        let intentResponse = ManyAnswersIntentResponse(code: .withCurrencyAmount, userActivity: nil)
        intentResponse.currencyAmount = currencyAmount
        return intentResponse
    }
    @objc(withPaymentMethodIntentResponseWithPaymentMethod:)
    public static func withPaymentMethod(_ paymentMethod: [INPaymentMethod]) -> ManyAnswersIntentResponse {
        let intentResponse = ManyAnswersIntentResponse(code: .withPaymentMethod, userActivity: nil)
        intentResponse.paymentMethod = paymentMethod
        return intentResponse
    }
    @objc(withDistanceIntentResponseWithDistance:)
    public static func withDistance(_ distance: [Measurement<UnitLength>]) -> ManyAnswersIntentResponse {
        let intentResponse = ManyAnswersIntentResponse(code: .withDistance, userActivity: nil)
        intentResponse.distance = distance
        return intentResponse
    }
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @objc(withEnergyIntentResponseWithEnergy:)
    public static func withEnergy(_ energy: [Measurement<UnitEnergy>]) -> ManyAnswersIntentResponse {
        let intentResponse = ManyAnswersIntentResponse(code: .withEnergy, userActivity: nil)
        intentResponse.energy = energy
        return intentResponse
    }
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @objc(withMassIntentResponseWithMass:)
    public static func withMass(_ mass: [Measurement<UnitMass>]) -> ManyAnswersIntentResponse {
        let intentResponse = ManyAnswersIntentResponse(code: .withMass, userActivity: nil)
        intentResponse.mass = mass
        return intentResponse
    }
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @objc(withSpeedIntentResponseWithSpeed:)
    public static func withSpeed(_ speed: [Measurement<UnitSpeed>]) -> ManyAnswersIntentResponse {
        let intentResponse = ManyAnswersIntentResponse(code: .withSpeed, userActivity: nil)
        intentResponse.speed = speed
        return intentResponse
    }
    @objc(withTemperatureIntentResponseWithTemperature:)
    public static func withTemperature(_ temperature: [Measurement<UnitTemperature>]) -> ManyAnswersIntentResponse {
        let intentResponse = ManyAnswersIntentResponse(code: .withTemperature, userActivity: nil)
        intentResponse.temperature = temperature
        return intentResponse
    }
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @objc(withVolumeIntentResponseWithVolume:)
    public static func withVolume(_ volume: [Measurement<UnitVolume>]) -> ManyAnswersIntentResponse {
        let intentResponse = ManyAnswersIntentResponse(code: .withVolume, userActivity: nil)
        intentResponse.volume = volume
        return intentResponse
    }
    @objc(withSpeakableStringIntentResponseWithSpeakableString:)
    public static func withSpeakableString(_ speakableString: [INSpeakableString]) -> ManyAnswersIntentResponse {
        let intentResponse = ManyAnswersIntentResponse(code: .withSpeakableString, userActivity: nil)
        intentResponse.speakableString = speakableString
        return intentResponse
    }
    @objc(withImageIntentResponseWithImage:)
    public static func withImage(_ image: [INImage]) -> ManyAnswersIntentResponse {
        let intentResponse = ManyAnswersIntentResponse(code: .withImage, userActivity: nil)
        intentResponse.image = image
        return intentResponse
    }
    @objc(withDataIntentResponseWithData:)
    public static func withData(_ data: [Data]) -> ManyAnswersIntentResponse {
        let intentResponse = ManyAnswersIntentResponse(code: .withData, userActivity: nil)
        intentResponse.data = data
        return intentResponse
    }
    @objc(withObjectIntentResponseWithObject:)
    public static func withObject(_ object: [Thing]) -> ManyAnswersIntentResponse {
        let intentResponse = ManyAnswersIntentResponse(code: .withObject, userActivity: nil)
        intentResponse.object = object
        return intentResponse
    }
}
#endif
