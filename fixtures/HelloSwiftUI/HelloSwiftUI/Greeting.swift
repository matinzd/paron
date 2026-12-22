import SwiftUI

extension EnvironmentValues {
    @Entry var greeting: String = "Hello"
    @Entry var note: String?
}

@Observable
final class Model {
    var names = ["Anna", "Ben", "Carl"]
    var filter = ""

    func matches(longerThan length: Int) throws -> [String] {
        let isLong = #Predicate<String> { $0.count > length }
        return try names.filter(isLong)
    }
}
