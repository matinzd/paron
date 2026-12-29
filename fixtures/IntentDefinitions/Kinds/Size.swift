#if canImport(Intents)
import Intents
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc public enum Size: Int {
    case `unknown` = 0
    case `small` = 1
    case `large` = 5
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *) @available(tvOS, unavailable)
@objc(SizeResolutionResult)
public class SizeResolutionResult: INEnumResolutionResult {
    @objc(successWithResolvedSize:)
    public class func success(with resolvedValue: Size) -> Self {
        return __success(withResolvedValue: resolvedValue.rawValue)
    }
    @objc(confirmationRequiredWithSizeToConfirm:)
    public class func confirmationRequired(with valueToConfirm: Size) -> Self {
        return __confirmationRequiredWithValue(toConfirm: valueToConfirm.rawValue)
    }
}
#endif
