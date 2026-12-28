import AppIntents

func titles() -> [Wrong.WrongCases: DisplayRepresentation] { [:] }
let name: TypeDisplayRepresentation = "Name"

@UnionValue enum Wrong {
    case a(String), b(Int)
    static var caseDisplayRepresentations: [WrongCases: DisplayRepresentation] { titles() }
}

@UnionValue enum Unnamed {
    case a(String), b(Int)
    static var typeDisplayRepresentation: TypeDisplayRepresentation { name }
}
