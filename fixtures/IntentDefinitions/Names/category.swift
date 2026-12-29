#if canImport(Intents)
import Intents
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc(category)
public class category: INObject {
    override public class var supportsSecureCoding: Bool { true }
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *) @available(tvOS, unavailable)
@objc(categoryResolutionResult)
public class categoryResolutionResult: INObjectResolutionResult {
    @objc(successWithResolvedcategory:)
    public class func success(with resolvedObject: category) -> Self {
        return super.success(with: resolvedObject)
    }
    @objc(disambiguationWithcategorysToDisambiguate:)
    public class func disambiguation(with objectsToDisambiguate: [category]) -> Self {
        return super.disambiguation(with: objectsToDisambiguate)
    }
    @objc(confirmationRequiredWithcategoryToConfirm:)
    public class func confirmationRequired(with objectToConfirm: category?) -> Self {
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
