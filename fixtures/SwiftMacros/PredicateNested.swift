import Foundation

struct P { var a: Int; var b: [Int] }
func f(_ one: Predicate<P>, _ two: Predicate<P, Int>, _ sum: Expression<P, Int>) {
    _ = #Predicate<P> { one.evaluate($0) && $0.a > 1 }
    _ = #Predicate<P> { p in p.b.contains { two.evaluate(p, $0) } }
    _ = #Expression<P, Int> { sum.evaluate($0) + 1 }
}
