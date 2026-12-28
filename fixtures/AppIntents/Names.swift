// Parameters without a title. Apple's tool makes one from the name.
import AppIntents

struct Names: AppIntent {
    static let title: LocalizedStringResource = "Names"
    @Parameter var text: Int
    @Parameter var fooBar: Int
    @Parameter var isOK: Int
    @Parameter var isOKNow: Int
    @Parameter var isOKNo: Int
    @Parameter var myURL: Int
    @Parameter var myURLs: Int
    @Parameter var URLs: Int
    @Parameter var URLsOf: Int
    @Parameter var URLOfThing: Int
    @Parameter var ABc: Int
    @Parameter var ABcd: Int
    @Parameter var ABCd: Int
    @Parameter var ABCde: Int
    @Parameter var aBCDe: Int
    @Parameter var A: Int
    @Parameter var A1: Int
    @Parameter var A1b: Int
    @Parameter var A1B: Int
    @Parameter var AB1: Int
    @Parameter var AB12: Int
    @Parameter var AB1C: Int
    @Parameter var abAB12c: Int
    @Parameter var HTTP2: Int
    @Parameter var HTTP2Server: Int
    @Parameter var item2: Int
    @Parameter var item22Name: Int
    @Parameter var a1bc: Int
    @Parameter var x1Y: Int
    @Parameter var iPhone12Pro: Int
    @Parameter var snake_case_name: Int
    @Parameter var foo_barBaz: Int
    @Parameter var ABC_def: Int
    @Parameter var two__under: Int
    @Parameter var trail_: Int
    @Parameter var trailCase_: Int
    @Parameter var a_b2C: Int
    @Parameter var a_1b2cd: Int
    @Parameter var name_2: Int
    @Parameter var éCole: Int
    @Parameter var aÉb: Int
    @Parameter var straßeWeg: Int
    @Parameter var ßa: Int
    @Parameter var ﬁrstName: Int
    @Parameter var ǆa: Int
    @Parameter var __: Int
    @Parameter var Ǆa: Int
    @Parameter var ǆaǇb: Int
    @Parameter var ŉame: Int
    @Parameter var a_ŉ: Int
    @Parameter var ǅa: Int
    func perform() async throws -> some IntentResult { .result() }
}

struct SharedDescription: AppIntent {
    static let title: LocalizedStringResource = "Shared description"
    static let shared = IntentDescription("Shared")
    static let description: IntentDescription? = shared
    func perform() async throws -> some IntentResult { .result() }
}
