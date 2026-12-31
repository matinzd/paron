import Foundation

struct P { var a: Int; var b: String?; var c: [Int] }
func f(_ x: Int) {
    _ = #Predicate<P> { $0.a > x && $0.c.contains { $0 == 1 } }
    _ = #Predicate<P> { p in if let b = p.b { b.contains("q") } else { false } }
    _ = #Expression<P, Int> { $0.a + 1 }
}

struct Q { var a: Int; var b: P?; var c: [P]; var d: [String: Int]; var e: Any; var g: Double }
func g(_ x: Int) {
    _ = #Predicate<Q> { $0.b?.b?.starts(with: "a") == true || !($0.a != x) }
    _ = #Predicate<Q> { $0.b.flatMap { $0.a <= x } ?? false }
    _ = #Predicate<Q> { $0.c.filter { $0.a >= 1 }.allSatisfy { $0.a < -x } }
    _ = #Predicate<Q> { q in q.c.contains(where: { $0.a == q.a }) }
    _ = #Predicate<Q> { ($0.d["a", default: 2] - x) * 3 == 4 && $0.d["b"] == nil }
    _ = #Predicate<Q> { $0.g / 2 > 1.5 && $0.a % 2 == 0 && (1...x).contains($0.a) }
    _ = #Predicate<Q> { ($0.e as? Int) == 1 || $0.e is String || $0.b!.a == 1 }
    _ = #Predicate<Q> { $0.c[0].a == ($0.a == 1 ? 2 : 3) }
    _ = #Predicate<Q> { q in
        if q.a == 1 { true } else if let b = q.b { b.a == 2 } else { false }
    }
    _ = #Predicate<P, P> { $0.a == $1.a }
    _ = #Expression<P, Int?> { $0.c.max() }
}
