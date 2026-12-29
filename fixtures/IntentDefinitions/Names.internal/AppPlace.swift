#if canImport(Intents)
import Intents
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(AppPlace)
internal class AppPlace: INObject {
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @NSManaged internal var a: String?
    @available(iOS 13.0, macOS 11.0, watchOS 6.0, *)
    @NSManaged internal var b: String?
    override internal class var supportsSecureCoding: Bool { true }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *) @available(tvOS, unavailable)
@objc(AppPlaceResolutionResult)
internal class AppPlaceResolutionResult: INObjectResolutionResult {
    @objc(successWithResolvedPlace:)
    internal class func success(with resolvedObject: AppPlace) -> Self {
        return super.success(with: resolvedObject)
    }
    @objc(disambiguationWithPlacesToDisambiguate:)
    internal class func disambiguation(with objectsToDisambiguate: [AppPlace]) -> Self {
        return super.disambiguation(with: objectsToDisambiguate)
    }
    @objc(confirmationRequiredWithPlaceToConfirm:)
    internal class func confirmationRequired(with objectToConfirm: AppPlace?) -> Self {
        return super.confirmationRequired(with: objectToConfirm)
    }
    @available(*, unavailable)
    override internal class func success(with resolvedObject: INObject) -> Self {
        fatalError()
    }
    @available(*, unavailable)
    override internal class func disambiguation(with objectsToDisambiguate: [INObject]) -> Self {
        fatalError()
    }
    @available(*, unavailable)
    override internal class func confirmationRequired(with objectToConfirm: INObject?) -> Self {
        fatalError()
    }
}
#endif
