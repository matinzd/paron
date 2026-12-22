import SwiftUI
struct Theme { var a = 1; static let d = Theme() }
final class K { static let s = K() }
extension EnvironmentValues {
    @Entry var e01: Theme = Theme()
    @Entry var e02 = K()
    @Entry var e03: K = K()
    @Entry var e04 = K.s
    @Entry var e05: K = .init()
    @Entry var e06: K? = K()
    @Entry var e07: Theme = .d
    @Entry var e08 = "a"
    @Entry var e09 = [1, 2]
    @Entry var e10 = true
    @Entry var e11 = -1
    @Entry var e12 = Theme.d
    @Entry var e13 = { 1 }()
    @Entry var e15 = 1 + 2
    @Entry var e16 = 1.5
    @Entry var e17 = [K()]
    @Entry var e18 = { 1 }
    @Entry var e19 = K() as K?
    @Entry var e20: any Equatable = 1
    @Entry var e21: @Sendable (Int) -> Void = { _ in }
    @Entry var e22: ((Int) -> Void)? = nil
    @Entry var e23: (() -> Void)?
    @Entry var e24: K = K.s
    @Entry var e25 = ["a": 1]
    @Entry var e26 = (1, 2)
    @Entry var e27 = "a\(1)"
}
extension FocusedValues { @Entry var f1: K?; @Entry var f2: (() -> Void)? }
extension Transaction { @Entry var t1 = K() }
extension ContainerValues { @Entry var c1 = K() }
extension EnvironmentValues {
    @Entry var theme = Theme()
    @Entry var closure: () -> Void = {}
    @Entry var opt: Int! 
    @Entry private var hidden: Int = 2
    @Entry var `class`: Int = 2
    @Entry public var multi: [Int] = [
        1,
        2,
    ]
}
extension FocusedValues {
    @Entry var a: Binding<Int>?
    @Entry var c: Int? = nil
}
public extension ContainerValues { @Entry var kind: Int? }
extension SwiftUI.EnvironmentValues { @Entry var q: Int = 1 }
