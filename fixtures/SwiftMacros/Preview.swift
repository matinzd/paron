import SwiftUI
import UIKit

struct V: View { @Binding var a: Int; var body: some View { Text("\(a)") } }
#Preview {
    @Previewable @State var a = 1
    V(a: $a)
}
#Preview {
    @Previewable @State var a = 1
    let b = 2
    return V(a: $a).padding(CGFloat(b))
}
#Preview("Two") {
    Text("a")
    Text("b")
}
#Preview("Args", arguments: [1, 2]) { n in Text("\(n)") }
#Preview(traits: .sizeThatFitsLayout, .landscapeLeft, body: { Text("x") })
#Preview("Uikit", traits: .portrait) {
    let c = UIViewController()
    c.view.backgroundColor = .red
    return c
}
@available(iOS 18, *)
#Preview { Text("avail") }
#Preview { UIView() }
#Preview { let v = UIView(); return v }
#Preview("empty") {}
@available(iOS 18, macOS 15, *)
#Preview("several") { Text("avail") }
@available(iOS 17, *)
#Preview("older") { Text("avail") }
@MainActor func make() -> some View { Text("f") }
#Preview("call", body: make)
