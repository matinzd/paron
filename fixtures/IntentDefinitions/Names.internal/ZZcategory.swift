#if canImport(Intents)
import Intents
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(ZZcategory)
internal class ZZcategory: INObject {
    override internal class var supportsSecureCoding: Bool { true }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *) @available(tvOS, unavailable)
@objc(ZZcategoryResolutionResult)
internal class ZZcategoryResolutionResult: INObjectResolutionResult {
    @objc(successWithResolvedcategory:)
    internal class func success(with resolvedObject: ZZcategory) -> Self {
        return super.success(with: resolvedObject)
    }
    @objc(disambiguationWithcategorysToDisambiguate:)
    internal class func disambiguation(with objectsToDisambiguate: [ZZcategory]) -> Self {
        return super.disambiguation(with: objectsToDisambiguate)
    }
    @objc(confirmationRequiredWithcategoryToConfirm:)
    internal class func confirmationRequired(with objectToConfirm: ZZcategory?) -> Self {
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
