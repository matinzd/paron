// An enum with the cases of its schema does not need a name for them.
import AppIntents

@available(iOS 27.0, *)
@AppEnum(schema: .clock.timerState)
enum TimerState: String {
    case firing, paused, running, undefined
    static let caseDisplayRepresentations: [TimerState: DisplayRepresentation] = [
        .paused: "Paused"
    ]
}
