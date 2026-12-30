import CxxStdlib
import Letters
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
    // The library has the code of these functions. C++ calls the first one, and Swift the others.
    let count = countLetters(sentence)
    return "\(sentence.text)\n\(count) letters, twice \(twice(count))\n\(letters(title())) in the title"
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
