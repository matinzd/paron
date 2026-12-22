import Foundation

struct P { var a: Int; var b: String?; var c: [Int] }
func f(_ x: Int) {
    _ = #Predicate<P> { $0.a > x && $0.c.contains { $0 == 1 } }
    _ = #Predicate<P> { p in if let b = p.b { b.contains("q") } else { false } }
    _ = #Expression<P, Int> { $0.a + 1 }
}
