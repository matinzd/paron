import SwiftUI

struct ContentView: View {
    @Environment(\.greeting) private var greeting
    @State private var model = Model()
    @State private var taps = 0 {
        didSet { lastTaps = oldValue }
    }
    @State private var lastTaps: Int?
    @State private var loaded = "loading"

    var body: some View {
        VStack(spacing: 16) {
            Text(greeting).font(.title)
            Text("Taps: \(taps), before: \(lastTaps.map(String.init) ?? "none")")
            Button("Tap") { taps += 1 }
                .buttonStyle(.borderedProminent)
            Text(((try? model.matches(longerThan: 3)) ?? []).joined(separator: ", "))
            Text(loaded)
            if #available(iOS 26, *) {
                Text("iOS 26 or newer")
            }
        }
        .task {
            loaded = await load()
        }
    }

    private func load() async -> String {
        await withTaskGroup(of: Int.self) { group in
            for number in 1...4 { group.addTask { number } }
            return "sum \(await group.reduce(0, +))"
        }
    }
}

#Preview {
    ContentView()
}

#Preview("With state") {
    @Previewable @State var count = 1
    Stepper("\(count)", value: $count)
}
