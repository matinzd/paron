// The parameters of simple types, with all their options.
import AppIntents

struct Types: AppIntent {
    static let title: LocalizedStringResource = "Types"
    @Parameter(title: "Text") var text: String
    @Parameter(title: "Text") var textOrNone: String?
    @Parameter(title: "Texts") var texts: [String]
    @Parameter(title: "Texts") var textsOrNone: [String]?
    @Parameter(title: "Number") var number: Int
    @Parameter(title: "Numbers") var numbers: [Int]
    @Parameter(title: "Decimal") var decimal: Double
    @Parameter(title: "Switch") var isOn: Bool
    @Parameter(title: "Date") var date: Date
    @Parameter(title: "Link") var link: URL
    @Parameter(title: LocalizedStringResource("key", table: "Table"), description: "More about it",
               requestValueDialog: "Which one?") var described: String
    var notAParameter = 0
    func perform() async throws -> some IntentResult { .result() }
}

struct Defaults: AppIntent {
    static let title: LocalizedStringResource = "Defaults"
    @Parameter(title: "Text", default: "q\"\\\n") var text: String
    @Parameter(title: "Text", default: "") var empty: String
    @Parameter(title: "Texts", default: ["a", "b"]) var texts: [String]
    @Parameter(title: "Number", default: -5) var negative: Int
    @Parameter(title: "Number", default: 1_000) var separated: Int
    @Parameter(title: "Number", default: 0x10) var hexadecimal: Int
    @Parameter(title: "Number", default: 9_007_199_254_740_993) var large: Int
    @Parameter(title: "Numbers", default: [1, 2]) var numbers: [Int]
    @Parameter(title: "Decimal", default: 1) var whole: Double
    @Parameter(title: "Decimal", default: -1.25) var decimal: Double
    @Parameter(title: "Decimal", default: 1e30) var huge: Double
    @Parameter(title: "Decimal", default: 1e-7) var tiny: Double
    @Parameter(title: "Decimals", default: [1.5, 2]) var decimals: [Double]
    @Parameter(title: "Decimal", default: 0x10) var hexadecimals: Double
    @Parameter(title: "Decimal", default: -0x1.8p3) var power: Double
    @Parameter(title: "Decimal", default: 0b11) var binary: Double
    @Parameter(title: "Numbers", default: [-1, 0x10, 7]) var mixed: [Int]
    @Parameter(title: "Numbers", default: [0x10]) var none: [Int]
    @Parameter(title: "Switch", default: true) var isOn: Bool?
    @Parameter(title: "Switch", default: false) var isOff: Bool
    @Parameter(title: "Switches", default: [true, false]) var switches: [Bool]
    func perform() async throws -> some IntentResult { .result() }
}

struct Options: AppIntent {
    static let title: LocalizedStringResource = "Options"
    @Parameter(title: "Number", default: 3, controlStyle: .stepper, inclusiveRange: (-1, 9))
    var stepper: Int
    @Parameter(title: "Number", controlStyle: .field) var field: Int
    @Parameter(title: "Decimal", controlStyle: .slider, inclusiveRange: (0.5, 2)) var slider: Double
    @Parameter(title: "Date", kind: .date) var date: Date
    @Parameter(title: "Date", kind: .time) var time: Date
    @Parameter(title: "Date", kind: .dateTime) var dateAndTime: Date?
    @Parameter(title: "Switch", displayName: .init(true: "On", false: "Off")) var isOn: Bool
    @Parameter(title: "Text", inputOptions: .init()) var noOptions: String
    @Parameter(title: "Text", inputOptions: .init(
        keyboardType: .URL, capitalizationType: .none, multiline: true, autocorrect: false,
        smartQuotes: true, smartDashes: false)) var allOptions: String
    @Parameter(title: "Text", inputOptions: .init(keyboardType: .default)) var standard: String
    @Parameter(title: "Text", inputOptions: .init(keyboardType: .asciiCapable)) var ascii: String
    @Parameter(title: "Text", inputOptions: .init(keyboardType: .numbersAndPunctuation))
    var punctuation: String
    @Parameter(title: "Text", inputOptions: .init(keyboardType: .numberPad)) var pad: String
    @Parameter(title: "Text", inputOptions: .init(capitalizationType: .words)) var words: String
    @Parameter(title: "Text", inputOptions: .init(capitalizationType: .sentences))
    var sentences: String
    @Parameter(title: "Text", inputOptions: .init(capitalizationType: .allCharacters))
    var capitals: String
    @Parameter(title: "Text", inputConnectionBehavior: .connectToPreviousIntentResult)
    var connected: String
    @Parameter(title: "Text", inputConnectionBehavior: .never) var separate: String
    @Parameter(title: "Text", inputConnectionBehavior: .default) var usual: String
    func perform() async throws -> some IntentResult { .result() }
}
