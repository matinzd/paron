/// The text that the macro makes while the app is compiled.
@freestanding(expression)
public macro madeByMacro() -> String = #externalMacro(module: "ToolsMacros", type: "MadeByMacro")

/// The package uses its macro itself, and so does the app.
public let inPackage = #madeByMacro
