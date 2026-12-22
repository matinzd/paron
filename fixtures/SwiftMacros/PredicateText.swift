import Foundation

struct P { var a: Int; var b: String?; var d: String; var e: [String] }
func f(_ x: ComparisonResult, _ text: String) {
    _ = #Predicate<P> { $0.d.localizedStandardContains("q") }
    _ = #Predicate<P> { $0.b?.localizedStandardContains(text) == true }
    _ = #Predicate<P> { p in
        if let b = p.b { b.localizedStandardContains(text) || p.d.contains("a") } else { false }
    }
    _ = #Predicate<P> { $0.e.contains { $0.localizedStandardContains(text) } }
    _ = #Predicate<P> { $0.d.localizedCompare(text) == x }
    _ = #Predicate<P> { $0.d.caseInsensitiveCompare("a") == x && $0.a > 1 }
    _ = #Expression<P, Bool> { $0.d.localizedStandardContains("q") }
}
