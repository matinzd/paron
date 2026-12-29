#if canImport(Intents)
import Intents
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc public enum AppLevel: Int {
    case `high` = 4
    case `unknown` = 0
    case `default` = 1
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *) @available(tvOS, unavailable)
@objc(AppLevelResolutionResult)
public class AppLevelResolutionResult: INEnumResolutionResult {
    @objc(successWithResolvedLevel:)
    public class func success(with resolvedValue: AppLevel) -> Self {
        return __success(withResolvedValue: resolvedValue.rawValue)
    }
    @objc(confirmationRequiredWithLevelToConfirm:)
    public class func confirmationRequired(with valueToConfirm: AppLevel) -> Self {
        return __confirmationRequiredWithValue(toConfirm: valueToConfirm.rawValue)
    }
}
#endif
