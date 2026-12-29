// A macro without `swift-syntax`, which takes minutes to compile. The compiler sends each message as
// JSON after its length, and gets the answer in the same way.

import Foundation

func read(_ count: Int) -> Data? {
    var all = Data()
    while all.count < count {
        guard let part = try? FileHandle.standardInput.read(upToCount: count - all.count),
            !part.isEmpty
        else { return nil }
        all.append(part)
    }
    return all
}

while let header = read(8) {
    let length = header.reversed().reduce(0) { $0 << 8 | Int($1) }
    guard let body = read(length),
        let message = try? JSONSerialization.jsonObject(with: body) as? [String: Any]
    else { break }
    let answer: [String: Any]
    if let capability = message["getCapability"] as? [String: Any] {
        answer = ["getCapabilityResult": ["capability": capability["capability"] ?? [:]]]
    } else {
        let code = "\"a macro made this\""
        answer = ["expandMacroResult": ["expandedSource": code, "diagnostics": [Any]()]]
    }
    let data = try JSONSerialization.data(withJSONObject: answer)
    let size = (0..<8).map { UInt8(truncatingIfNeeded: data.count >> ($0 * 8)) }
    FileHandle.standardOutput.write(Data(size) + data)
}
