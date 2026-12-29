import CxxStdlib
import SwiftUI
import Words

/// Called by C++.
public func shout(_ text: String) -> String {
    text.uppercased() + "!"
}

func greeting() -> String {
    var sentence = Sentence()
    sentence.add("Hello")
    sentence.add(std.string("from C++"))
    return String(joined(sentence))
}

@main
struct HelloCxxApp: App {
    var body: some Scene {
        WindowGroup {
            Text(verbatim: greeting())
                .font(.largeTitle)
        }
    }
}
