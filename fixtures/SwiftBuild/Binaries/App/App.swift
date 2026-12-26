import Motor
import SwiftUI
import Wrap

@main
struct BinariesApp: App {
    var body: some Scene {
        WindowGroup {
            VStack(spacing: 12) {
                Text("motor: \(motor_speed())")
                ForEach(parts(), id: \.self) { Text($0) }
            }
        }
    }
}
