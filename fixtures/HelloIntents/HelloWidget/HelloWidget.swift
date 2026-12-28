import AppIntents
import SwiftUI
import WidgetKit

struct City: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "City"
    static let defaultQuery = Cities()
    static let all = [
        City(id: "Utrecht", zone: "Europe/Amsterdam"), City(id: "Osaka", zone: "Asia/Tokyo"),
        City(id: "Lima", zone: "America/Lima"),
    ]

    let id: String
    let zone: String
    var displayRepresentation: DisplayRepresentation {
        DisplayRepresentation(title: "\(id)", subtitle: "\(zone)")
    }
}

struct Cities: EntityStringQuery {
    func entities(for identifiers: [String]) async throws -> [City] {
        City.all.filter { identifiers.contains($0.id) }
    }

    func entities(matching string: String) async throws -> [City] {
        City.all.filter { $0.id.localizedCaseInsensitiveContains(string) }
    }

    func suggestedEntities() async throws -> [City] { City.all }

    func defaultResult() async -> City? { City.all.first }
}

enum Shade: String, AppEnum {
    case blue, orange
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Shade"
    static let caseDisplayRepresentations: [Shade: DisplayRepresentation] = [
        .blue: "Blue", .orange: "Orange",
    ]
}

/// What the user can change in a widget.
struct ClockSettings: WidgetConfigurationIntent {
    static let title: LocalizedStringResource = "Clock"
    static let description = IntentDescription("Shows the time in a city.")

    @Parameter(title: "City") var city: City?
    @Parameter(title: "Shade", default: .blue) var shade: Shade
    @Parameter(title: "Greeting", default: "Hello") var greeting: String
    @Parameter(title: "Show the date", default: true) var hasDate: Bool

    static var parameterSummary: some ParameterSummary {
        When(widgetFamily: .equalTo, .systemSmall) {
            Summary {
                \.$city
                \.$shade
            }
        } otherwise: {
            Summary {
                \.$city
                \.$shade
                \.$greeting
                \.$hasDate
            }
        }
    }
}

struct Moment: TimelineEntry {
    let date: Date
    let settings: ClockSettings
}

struct Clock: AppIntentTimelineProvider {
    func placeholder(in context: Context) -> Moment { Moment(date: .now, settings: ClockSettings()) }

    func snapshot(for settings: ClockSettings, in context: Context) async -> Moment {
        Moment(date: .now, settings: settings)
    }

    func timeline(for settings: ClockSettings, in context: Context) async -> Timeline<Moment> {
        Timeline(entries: [Moment(date: .now, settings: settings)], policy: .never)
    }
}

struct ClockFace: View {
    @Environment(\.widgetFamily) private var family
    let moment: Moment

    var body: some View {
        let city = moment.settings.city ?? City.all[0]
        VStack {
            if family != .systemSmall { Text(moment.settings.greeting) }
            Text(city.id).font(.title2.bold())
            Text(moment.date, style: .time)
            if family != .systemSmall, moment.settings.hasDate { Text(moment.date, style: .date) }
        }
        .environment(\.timeZone, TimeZone(identifier: city.zone) ?? .gmt)
        .foregroundStyle(.white)
        .containerBackground(moment.settings.shade == .blue ? .blue : .orange, for: .widget)
    }
}

@main
struct HelloWidget: Widget {
    var body: some WidgetConfiguration {
        AppIntentConfiguration(kind: "Clock", intent: ClockSettings.self, provider: Clock()) {
            ClockFace(moment: $0)
        }
        .configurationDisplayName("Clock")
        .supportedFamilies([.systemSmall, .systemMedium])
    }
}
