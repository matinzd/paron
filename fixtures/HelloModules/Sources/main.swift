// Uses the other files of the module, a module of another target and Objective-C.
import Foundation
import Greetings

#if DEBUG
let mode = "debug"
#else
let mode = "release"
#endif

print(Greeting(to: "modules").text)
print(mode, ask_from_objective_c(), NUMBER_IN_HEADER, NSStringFromClass(Answerer.self))
