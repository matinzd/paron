#if canImport(Intents)
import Intents
import CoreLocation
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(Thing)
public class Thing: INObject {
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @NSManaged public var ownString: String?
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @NSManaged public var ownInteger: NSNumber?
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @NSManaged public var ownDecimal: NSNumber?
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @NSManaged public var ownDouble: Double
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @NSManaged public var ownBoolean: NSNumber?
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @NSManaged public var ownDate: Date?
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @NSManaged public var ownDateComponents: DateComponents?
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @NSManaged public var ownDateComponentsRange: INDateComponentsRange?
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @NSManaged public var ownTimeInterval: NSNumber?
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @NSManaged public var ownPerson: INPerson?
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @NSManaged public var ownPlacemark: CLPlacemark?
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @NSManaged public var ownLocation: CLLocation?
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @NSManaged public var ownURL: URL?
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @NSManaged public var ownFile: INFile?
    @available(iOS 12.0, macOS 12.0, watchOS 5.0, *)
    @NSManaged public var ownCurrencyAmount: INCurrencyAmount?
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @NSManaged public var ownPaymentMethod: INPaymentMethod?
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @NSManaged public var ownDistance: Measurement<UnitLength>?
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @NSManaged public var ownEnergy: Measurement<UnitEnergy>?
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @NSManaged public var ownMass: Measurement<UnitMass>?
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @NSManaged public var ownSpeed: Measurement<UnitSpeed>?
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @NSManaged public var ownTemperature: Measurement<UnitTemperature>?
    @available(iOS 13.0, macOS 10.16, watchOS 6.0, *)
    @NSManaged public var ownVolume: Measurement<UnitVolume>?
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @NSManaged public var ownSpeakableString: INSpeakableString?
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @NSManaged public var ownImage: INImage?
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @NSManaged public var ownData: Data?
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @NSManaged public var ownObject: Thing?
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @NSManaged public var size: Size
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @NSManaged public var sizes: [Int]
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @NSManaged public var names: [String]?
    override public class var supportsSecureCoding: Bool { true }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *) @available(tvOS, unavailable)
@objc(ThingResolutionResult)
public class ThingResolutionResult: INObjectResolutionResult {
    @objc(successWithResolvedThing:)
    public class func success(with resolvedObject: Thing) -> Self {
        return super.success(with: resolvedObject)
    }
    @objc(disambiguationWithThingsToDisambiguate:)
    public class func disambiguation(with objectsToDisambiguate: [Thing]) -> Self {
        return super.disambiguation(with: objectsToDisambiguate)
    }
    @objc(confirmationRequiredWithThingToConfirm:)
    public class func confirmationRequired(with objectToConfirm: Thing?) -> Self {
        return super.confirmationRequired(with: objectToConfirm)
    }
    @available(*, unavailable)
    override public class func success(with resolvedObject: INObject) -> Self {
        fatalError()
    }
    @available(*, unavailable)
    override public class func disambiguation(with objectsToDisambiguate: [INObject]) -> Self {
        fatalError()
    }
    @available(*, unavailable)
    override public class func confirmationRequired(with objectToConfirm: INObject?) -> Self {
        fatalError()
    }
}
#endif
