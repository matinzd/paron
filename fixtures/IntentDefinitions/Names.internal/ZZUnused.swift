#if canImport(Intents)
import Intents
@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) @available(tvOS, unavailable)
@objc internal enum ZZUnused: Int {
    case `unknown` = 0
}
@available(iOS 13.0, macOS 11.0, watchOS 6.0, *) @available(tvOS, unavailable)
@objc(ZZUnusedResolutionResult)
internal class ZZUnusedResolutionResult: INEnumResolutionResult {
    @objc(successWithResolvedUnused:)
    internal class func success(with resolvedValue: ZZUnused) -> Self {
        return __success(withResolvedValue: resolvedValue.rawValue)
    }
    @objc(confirmationRequiredWithUnusedToConfirm:)
    internal class func confirmationRequired(with valueToConfirm: ZZUnused) -> Self {
        return __confirmationRequiredWithValue(toConfirm: valueToConfirm.rawValue)
    }
}
#endif
