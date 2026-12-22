import Foundation

struct P { var a: Int; var d: String }
func f(_ text: String) {
    _ = #Predicate<P> { $0.d.hasPrefix("a") }
    _ = #Predicate<P> { $0.d.localizedStandardContains(text) && $0.d.hasPrefix("a") }
    _ = #Predicate<P> { $0.d.localizedCompare(text) == .orderedSame }
    _ = #Predicate<P> { $0.d.localizedCaseInsensitiveContains(text) }
}
