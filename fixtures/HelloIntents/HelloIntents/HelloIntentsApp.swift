import SwiftUI

@main
struct HelloIntentsApp: App {
    @AppStorage("notes") private var notes = ""

    var body: some Scene {
        WindowGroup {
            VStack(spacing: 12) {
                Text("Notes").font(.largeTitle)
                Text(notes.isEmpty ? "Add one in Shortcuts" : notes)
            }
        }
    }
}
