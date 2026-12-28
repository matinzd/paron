import SwiftUI

@main
struct HelloIntentsApp: App {
    @AppStorage("notes") private var notes = ""
    @AppStorage("opened") private var opened = ""
    @AppStorage("mood") private var mood = ""

    var body: some Scene {
        WindowGroup {
            VStack(spacing: 12) {
                Text("Notes").font(.largeTitle)
                Text(notes.isEmpty ? "Add one in Shortcuts" : notes)
                if !opened.isEmpty { Text("Opened: \(opened)") }
                if !mood.isEmpty { Text("Mood: \(mood)") }
            }
        }
    }
}
