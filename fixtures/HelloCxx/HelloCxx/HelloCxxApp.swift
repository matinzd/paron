import CxxStdlib
import SwiftUI
import Words

/// Called by C++.
public func shout(_ text: String) -> String {
    text.uppercased() + "!"
}

extension Sentence {
    public var text: String { String(joined(self)) }
}

func greeting() -> String {
    var sentence = Sentence()
    sentence.add("Hello")
    sentence.add(std.string("from C++"))
    return sentence.text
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
