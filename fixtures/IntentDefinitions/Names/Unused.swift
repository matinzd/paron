#if canImport(Intents)
import Intents
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc public enum Unused: Int {
    case `unknown` = 0
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *) @available(tvOS, unavailable)
@objc(UnusedResolutionResult)
public class UnusedResolutionResult: INEnumResolutionResult {
    @objc(successWithResolvedUnused:)
    public class func success(with resolvedValue: Unused) -> Self {
        return __success(withResolvedValue: resolvedValue.rawValue)
    }
    @objc(confirmationRequiredWithUnusedToConfirm:)
    public class func confirmationRequired(with valueToConfirm: Unused) -> Self {
        return __confirmationRequiredWithValue(toConfirm: valueToConfirm.rawValue)
    }
}
#endif
