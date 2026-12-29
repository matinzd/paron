// Measurements as values, with their arguments.
import AppIntents

struct Lengths: DynamicOptionsProvider {
    func results() async throws -> [Measurement<UnitLength>] { [] }
}

struct Plain: AppIntent {
    static let title: LocalizedStringResource = "Plain"
    @Parameter var untitled: Measurement<UnitLength>
    @Parameter(title: "Optional") var optional: Measurement<UnitPressure>?
    @Parameter(title: "List") var list: [Measurement<UnitLength>]
    @Parameter(title: "Set") var set: Set<Measurement<UnitMass>>
    @Parameter(title: "Empty list", default: []) var emptyList: [Measurement<UnitLength>]
    @Parameter(title: "Empty set", default: []) var emptySet: Set<Measurement<UnitLength>>
    @Parameter(title: "Options", optionsProvider: Lengths()) var options: Measurement<UnitLength>
    @Parameter(title: "Options", optionsProvider: Lengths()) var optionList: [Measurement<UnitLength>]
    func perform() async throws -> some ReturnsValue<Measurement<UnitTemperature>> {
        .result(value: Measurement(value: 20, unit: .celsius))
    }
}

struct WithUnits: AppIntent {
    static let title: LocalizedStringResource = "With units"
    @Parameter(title: "A", unit: .feet) var fixed: Measurement<UnitLength>
    @Parameter(title: "B", unit: .feet, unitAdjustForLocale: true) var local: Measurement<UnitLength>
    @Parameter(title: "C", unit: .feet, unitAdjustForLocale: false) var notLocal: Measurement<UnitLength>
    @Parameter(title: "D", defaultUnit: .ouncesTroy) var first: Measurement<UnitMass>
    @Parameter(title: "E", defaultUnit: .cups, defaultUnitAdjustForLocale: true)
    var firstLocal: Measurement<UnitVolume>
    @Parameter(title: "F", defaultUnitAdjustForLocale: true) var onlyLocal: Measurement<UnitArea>
    @Parameter(title: "G", defaultUnit: nil) var none: Measurement<UnitLength>
    @Parameter(title: "H", defaultUnit: .milliseconds) var time: Measurement<UnitDuration>
    func perform() async throws -> some ReturnsValue<[Measurement<UnitAngle>]> { .result(value: []) }
}

// A list or a set has the name of the unit, and one value has its symbol.
struct WithUnitsOfLists: AppIntent {
    static let title: LocalizedStringResource = "With units of lists"
    @Parameter(title: "A", unit: .feet) var list: [Measurement<UnitLength>]
    @Parameter(title: "B", defaultUnit: .watts) var first: [Measurement<UnitPower>]
    @Parameter(title: "C", defaultUnit: .ouncesTroy) var set: Set<Measurement<UnitMass>>
    @Parameter(title: "D", unit: .meters) var optionalList: [Measurement<UnitLength>]?
    @Parameter(title: "E", unit: .pounds) var pounds: [Measurement<UnitMass>]
    @Parameter(title: "F", unit: .feet) var optional: Measurement<UnitLength>?
    func perform() async throws -> some IntentResult { .result() }
}

struct WithNumbers: AppIntent {
    static let title: LocalizedStringResource = "With numbers"
    @Parameter(title: "A", defaultValue: 5) var whole: Measurement<UnitLength>
    @Parameter(title: "B", defaultValue: 5.5, unit: .meters) var part: Measurement<UnitLength>?
    @Parameter(title: "C", defaultValue: -3, supportsNegativeNumbers: true) var below: Measurement<UnitSpeed>
    @Parameter(title: "D", defaultValue: 0, supportsNegativeNumbers: false) var zero: Measurement<UnitPower>
    @Parameter(title: "E", defaultValue: nil) var none: Measurement<UnitLength>
    @Parameter(title: "F", defaultValue: 1_000.25, defaultUnit: .bits)
    var large: Measurement<UnitInformationStorage>
    @Parameter(title: "G", defaultValue: 1e-3) var small: Measurement<UnitLength>
    @Parameter(title: "H", defaultValue: 0x10) var hexadecimal: Measurement<UnitLength>
    @Parameter(
        title: "I", description: "All", defaultValue: 1e3, unit: .inches,
        requestValueDialog: "How long?", inputConnectionBehavior: .never)
    var all: Measurement<UnitLength>
    func perform() async throws -> some ReturnsValue<Set<Measurement<UnitMass>>> { .result(value: []) }
}

struct Trail: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Trail"
    static let defaultQuery = Trails()
    let id: String
    @Property(title: "Length") var length: Measurement<UnitLength>
    @Property(title: "Heights") var heights: [Measurement<UnitLength>]?
    var displayRepresentation: DisplayRepresentation { "Trail" }
}

struct Trails: EntityPropertyQuery {
    static let properties = QueryProperties {
        Property(\Trail.$length) {
            GreaterThanComparator { NSPredicate(value: $0 == $0) }
            IsBetweenComparator { NSPredicate(value: $0 < $1) }
        }
    }
    static let sortingOptions = SortingOptions { SortableBy(\Trail.$length) }
    func entities(for identifiers: [String]) async throws -> [Trail] { [] }
    func entities(
        matching comparators: [NSPredicate], mode: ComparatorMode, sortedBy: [Sort<Trail>], limit: Int?
    ) async throws -> [Trail] { [] }
}

@UnionValue enum Amount {
    case length(Measurement<UnitLength>), mass(Measurement<UnitMass>), areas([Measurement<UnitArea>])
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Amount"
    static let caseDisplayRepresentations: [AmountCases: DisplayRepresentation] = [
        .length: "Length", .mass: "Mass", .areas: "Areas",
    ]
}

struct WithAmount: AppIntent {
    static let title: LocalizedStringResource = "With an amount"
    @Parameter(title: "Amount") var amount: Amount
    @Parameter(title: "Width", unit: .meters) var width: Measurement<UnitLength>?
    static var parameterSummary: some ParameterSummary {
        When(\.$width, .hasAnyValue) {
            Summary("Take \(\.$amount)") { \.$width }
        } otherwise: {
            Summary("Take \(\.$amount) and \(\.$width)")
        }
    }
    func perform() async throws -> some IntentResult { .result() }
}
