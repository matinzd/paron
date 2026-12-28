import SwiftUI

@main
struct HelloCoreDataApp: App {
    private let lines: [String]

    init() {
        do {
            lines = try readJournal()
        } catch {
            lines = ["Error: \(error)"]
        }
    }

    var body: some Scene {
        WindowGroup {
            VStack(alignment: .leading, spacing: 12) {
                Text("Journal").font(.largeTitle)
                ForEach(lines, id: \.self) { line in
                    Text(line)
                }
            }
            .padding()
        }
    }
}
