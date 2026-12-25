import Kit
import Shared
import SwiftUI
import Tools

@main
struct PackagesApp: App {
    var body: some Scene {
        WindowGroup {
            VStack(spacing: 12) {
                Text(greeting())
                Text("C: \(double(21))")
                Text("shared: \(Counter.next())")
                Text("tools: \(toolName)")
            }
        }
    }
}
