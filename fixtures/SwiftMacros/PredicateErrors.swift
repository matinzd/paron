import Foundation

struct P { var a: Int; var d: String }
func f(_ text: String) {
    _ = #Predicate<P> { $0.d.hasPrefix("a") }
    _ = #Predicate<P> { $0.d.localizedStandardContains(text) && $0.d.hasPrefix("a") }
    _ = #Predicate<P> { $0.d.localizedCompare(text) == .orderedSame }
    _ = #Predicate<P> { $0.d.localizedCaseInsensitiveContains(text) }
}
func g(_ text: String) {
    _ = #Predicate<P> { $0.d.localizedCaseInsensitiveCompare(text) == .orderedSame }
    _ = #Predicate<P> { p in
        let a = p.a
        return a == 1
    }
    _ = #Predicate<P> { p in for _ in 0..<p.a {} }
    _ = #Predicate<P> { $0.a & 1 == 1 }
    _ = #Predicate<P>({ $0.a == 1 })
    _ = #Expression<P, Int> { $0.d.count(where: { _ in true }) }
    _ = #Predicate<P> { p in if let b = p.a as? Int, b == 1 { true } else { false } }
}
