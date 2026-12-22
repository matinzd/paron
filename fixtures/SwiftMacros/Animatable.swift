import SwiftUI

@Animatable struct One { var a: Double }
@Animatable struct Two { var a: Double; var b: CGFloat }
@Animatable struct Three { var a: Double; var b: Double; var c: Double }
@Animatable struct Five { var a, b: Double; var c: Double; var d: Double; var e: Double }
@Animatable struct Nine {
    var a: Double
    var b: Double
    var c: Double
    var d: Double
    var e: Double
    var f: Double
    var g: Double
    var h: Double
    var i: Double
}
@Animatable struct Kinds {
    var number: Double = 1
    var inferred = 0.5
    var angle = Angle.zero
    var pair: AnimatablePair<Double, Double>
    var observed: Double = 1 { didSet {} }
    private var hidden: Double = 1
    var `in`: Double
}
@Animatable struct NotAnimated {
    var a: Double
    let constant: Double
    lazy var later: Double = 1
    var computed: Double { 1 }
    var getterAndSetter: Double {
        get { 1 }
        set {}
    }
    @AnimatableIgnored var ignored: Int = 1
    @AnimatableIgnored let ignoredConstant: Int
    @AnimatableIgnored var ignoredComputed: Int { 1 }
    @SwiftUI.AnimatableIgnored var ignoredLong: Int = 1
    @SwiftUICore.AnimatableIgnored var ignoredLongToo: Int = 1
    #if !NEVER
        var inCondition: Double
    #endif
    var (first, second) = (1.0, 2.0)
    struct Nested { var b = 1 }
    func function() {}
}
@Animatable public struct PublicType { public var a: Double }
@Animatable package struct PackageType { package var a: Double }
@Animatable internal struct InternalType { var a: Double }
@Animatable fileprivate struct FilePrivateType { var a: Double }
@Animatable private struct PrivateType { var a: Double }
@Animatable public final class PublicClass { public var a: Double = 1 }
@Animatable struct Conforming: Animatable, Equatable { var a: Double }
@Animatable struct Generic<T: VectorArithmetic & Sendable> { var a: T }
@SwiftUI.Animatable struct LongName { var a: Double }
@available(iOS 17, *) @Animatable struct Available { var a: Double }
struct Outer { @Animatable struct Nested { var a: Double } }
extension Outer { @Animatable struct InExtension { var a: Double } }
