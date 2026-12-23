import Clock
import Greeting
import Numbers
import Shapes
import SwiftUI

@main
struct HelloFrameworksApp: App {
    private let lines = [
        greeting(for: "Anna"),
        Greeter(name: "Ben").text,
        Polite.goodbye("Carl"),
        "square \(Square(side: 3).area)",
        "sum \(sum([1, 2, 3]))",
        "clock \(clock_hours(7_200))",
    ]

    init() {
        // For a test that reads the output of the app.
        for line in lines { print(line) }
        fflush(stdout)
    }

    var body: some Scene {
        WindowGroup {
            VStack(spacing: 12) {
                ForEach(lines, id: \.self) { Text($0) }
            }
        }
    }
}
