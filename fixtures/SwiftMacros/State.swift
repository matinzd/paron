import SwiftUI

final class Plain {}
struct A: View {
    @State private var x: Int
    @State private var y: String?
    @State private var z = 0 { didSet { print(oldValue, z) } }
    @State private var w = 0 { willSet { print(newValue) } }
    @State fileprivate var q = 1
    @State(initialValue: 3) private var r: Int
    @State(wrappedValue: 3) private var s: Int
    @State private var t: (Int, String) = (1, "a")
    @State private var u: [String: Int] = [
        "a": 1,
        "b": 2,
    ]
    @State private var v: Int = {
        let a = 1
        return a + 1
    }()
    @State private var `default` = true
    @State private var opt: Int! = 4
    @State private var fn: () -> Void = {}
    @State private var neg = -1.5
    init() { _x = State(initialValue: 3); y = nil }
    var body: some View { Text("\(x)") }
}
public struct P: View {
    @State public var a = 1
    @State internal var b = 2
    @State package var c = 3
    @State public private(set) var d = 3
    @available(iOS 18, *) @State private var e = 3
    @State @MainActor private var f = 3
    public var body: some View { Text("") }
}
struct G<T: Equatable>: View {
    @State private var g: T? = nil
    @State private var h: [T] = []
    @State var i: T
    @State private var j: Binding<Int> = .constant(1)
    var body: some View { Text("") }
}
class C { @State private var k = 1 }
func local() { @State var l = 1; _ = l }
