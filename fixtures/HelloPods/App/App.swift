import Greeting
import SwiftUI

@main
struct HelloPodsApp: App {
    var body: some Scene { WindowGroup { GreetingScreen() } }
}

struct GreetingScreen: UIViewControllerRepresentable {
    func makeUIViewController(context: Context) -> GreetingController { GreetingController() }
    func updateUIViewController(_ controller: GreetingController, context: Context) {}
}
