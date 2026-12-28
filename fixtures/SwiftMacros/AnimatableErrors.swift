import SwiftUI

@Animatable struct Empty {}
@Animatable struct OnlyConstant { let a: Double }
@Animatable struct OnlyLazy { lazy var a: Double = 1 }
@Animatable struct OnlyComputed { var a: Double { 1 } }
@Animatable struct OnlyIgnored { @AnimatableIgnored var a: Double }
@Animatable struct OnlyTuple { var (a, b) = (1.0, 2.0) }
@Animatable enum AnEnum { case a }
@Animatable actor AnActor { var a: Double = 1 }
@available(iOS 17, *) @Animatable actor AvailableActor { var a: Double = 1 }
@Animatable struct HasData {
    var a: Double
    var animatableData: Double {
        get { a }
        set { a = newValue }
    }
}
@available(iOS 17, *) @Animatable struct HasStaticData {
    var a: Double
    static var animatableData: Double { 1 }
}
@Animatable struct WrongTypes {
    var number: Int
    var text: String
    var optional: Double?
    var fine: Double
}
struct Outside {
    @AnimatableIgnored var a: Double
    @available(iOS 17, *) @AnimatableIgnored var b: Double { 1 }
}
extension Outside {
    struct Nested { @AnimatableIgnored var a: Double }
}
@Animatable struct Around {
    struct Nested { @AnimatableIgnored var a: Double }
    var b: Double
}
struct ByHand {
    @available(iOS 26, *) @_AnimatableData var values = 1
    @_AnimatablePairData var pairs = 1
}
