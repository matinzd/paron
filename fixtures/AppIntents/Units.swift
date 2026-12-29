// Every unit of measurement that Apple's tool knows. scripts/record-app-intents.sh makes this file.
import AppIntents

struct OfAcceleration: AppIntent {
    static let title: LocalizedStringResource = "Acceleration"
    @Parameter(title: "gravity", defaultUnit: .gravity) var gravity: Measurement<UnitAcceleration>
    @Parameter(title: "metersPerSecondSquared", defaultUnit: .metersPerSecondSquared) var metersPerSecondSquared: Measurement<UnitAcceleration>
    func perform() async throws -> some IntentResult { .result() }
}

struct OfAngle: AppIntent {
    static let title: LocalizedStringResource = "Angle"
    @Parameter(title: "arcMinutes", defaultUnit: .arcMinutes) var arcMinutes: Measurement<UnitAngle>
    @Parameter(title: "arcSeconds", defaultUnit: .arcSeconds) var arcSeconds: Measurement<UnitAngle>
    @Parameter(title: "degrees", defaultUnit: .degrees) var degrees: Measurement<UnitAngle>
    @Parameter(title: "gradians", defaultUnit: .gradians) var gradians: Measurement<UnitAngle>
    @Parameter(title: "radians", defaultUnit: .radians) var radians: Measurement<UnitAngle>
    @Parameter(title: "revolutions", defaultUnit: .revolutions) var revolutions: Measurement<UnitAngle>
    func perform() async throws -> some IntentResult { .result() }
}

struct OfArea: AppIntent {
    static let title: LocalizedStringResource = "Area"
    @Parameter(title: "acres", defaultUnit: .acres) var acres: Measurement<UnitArea>
    @Parameter(title: "ares", defaultUnit: .ares) var ares: Measurement<UnitArea>
    @Parameter(title: "hectares", defaultUnit: .hectares) var hectares: Measurement<UnitArea>
    @Parameter(title: "squareCentimeters", defaultUnit: .squareCentimeters) var squareCentimeters: Measurement<UnitArea>
    @Parameter(title: "squareFeet", defaultUnit: .squareFeet) var squareFeet: Measurement<UnitArea>
    @Parameter(title: "squareInches", defaultUnit: .squareInches) var squareInches: Measurement<UnitArea>
    @Parameter(title: "squareKilometers", defaultUnit: .squareKilometers) var squareKilometers: Measurement<UnitArea>
    @Parameter(title: "squareMegameters", defaultUnit: .squareMegameters) var squareMegameters: Measurement<UnitArea>
    @Parameter(title: "squareMeters", defaultUnit: .squareMeters) var squareMeters: Measurement<UnitArea>
    @Parameter(title: "squareMicrometers", defaultUnit: .squareMicrometers) var squareMicrometers: Measurement<UnitArea>
    @Parameter(title: "squareMiles", defaultUnit: .squareMiles) var squareMiles: Measurement<UnitArea>
    @Parameter(title: "squareMillimeters", defaultUnit: .squareMillimeters) var squareMillimeters: Measurement<UnitArea>
    @Parameter(title: "squareNanometers", defaultUnit: .squareNanometers) var squareNanometers: Measurement<UnitArea>
    @Parameter(title: "squareYards", defaultUnit: .squareYards) var squareYards: Measurement<UnitArea>
    func perform() async throws -> some IntentResult { .result() }
}

struct OfConcentrationMass: AppIntent {
    static let title: LocalizedStringResource = "ConcentrationMass"
    @Parameter(title: "gramsPerLiter", defaultUnit: .gramsPerLiter) var gramsPerLiter: Measurement<UnitConcentrationMass>
    @Parameter(title: "milligramsPerDeciliter", defaultUnit: .milligramsPerDeciliter) var milligramsPerDeciliter: Measurement<UnitConcentrationMass>
    func perform() async throws -> some IntentResult { .result() }
}

struct OfDispersion: AppIntent {
    static let title: LocalizedStringResource = "Dispersion"
    @Parameter(title: "partsPerMillion", defaultUnit: .partsPerMillion) var partsPerMillion: Measurement<UnitDispersion>
    func perform() async throws -> some IntentResult { .result() }
}

struct OfDuration: AppIntent {
    static let title: LocalizedStringResource = "Duration"
    @Parameter(title: "hours", defaultUnit: .hours) var hours: Measurement<UnitDuration>
    @Parameter(title: "microseconds", defaultUnit: .microseconds) var microseconds: Measurement<UnitDuration>
    @Parameter(title: "milliseconds", defaultUnit: .milliseconds) var milliseconds: Measurement<UnitDuration>
    @Parameter(title: "minutes", defaultUnit: .minutes) var minutes: Measurement<UnitDuration>
    @Parameter(title: "nanoseconds", defaultUnit: .nanoseconds) var nanoseconds: Measurement<UnitDuration>
    @Parameter(title: "picoseconds", defaultUnit: .picoseconds) var picoseconds: Measurement<UnitDuration>
    @Parameter(title: "seconds", defaultUnit: .seconds) var seconds: Measurement<UnitDuration>
    func perform() async throws -> some IntentResult { .result() }
}

struct OfElectricCharge: AppIntent {
    static let title: LocalizedStringResource = "ElectricCharge"
    @Parameter(title: "ampereHours", defaultUnit: .ampereHours) var ampereHours: Measurement<UnitElectricCharge>
    @Parameter(title: "coulombs", defaultUnit: .coulombs) var coulombs: Measurement<UnitElectricCharge>
    @Parameter(title: "kiloampereHours", defaultUnit: .kiloampereHours) var kiloampereHours: Measurement<UnitElectricCharge>
    @Parameter(title: "megaampereHours", defaultUnit: .megaampereHours) var megaampereHours: Measurement<UnitElectricCharge>
    @Parameter(title: "microampereHours", defaultUnit: .microampereHours) var microampereHours: Measurement<UnitElectricCharge>
    @Parameter(title: "milliampereHours", defaultUnit: .milliampereHours) var milliampereHours: Measurement<UnitElectricCharge>
    func perform() async throws -> some IntentResult { .result() }
}

struct OfElectricCurrent: AppIntent {
    static let title: LocalizedStringResource = "ElectricCurrent"
    @Parameter(title: "amperes", defaultUnit: .amperes) var amperes: Measurement<UnitElectricCurrent>
    @Parameter(title: "kiloamperes", defaultUnit: .kiloamperes) var kiloamperes: Measurement<UnitElectricCurrent>
    @Parameter(title: "megaamperes", defaultUnit: .megaamperes) var megaamperes: Measurement<UnitElectricCurrent>
    @Parameter(title: "microamperes", defaultUnit: .microamperes) var microamperes: Measurement<UnitElectricCurrent>
    @Parameter(title: "milliamperes", defaultUnit: .milliamperes) var milliamperes: Measurement<UnitElectricCurrent>
    func perform() async throws -> some IntentResult { .result() }
}

struct OfElectricPotentialDifference: AppIntent {
    static let title: LocalizedStringResource = "ElectricPotentialDifference"
    @Parameter(title: "kilovolts", defaultUnit: .kilovolts) var kilovolts: Measurement<UnitElectricPotentialDifference>
    @Parameter(title: "megavolts", defaultUnit: .megavolts) var megavolts: Measurement<UnitElectricPotentialDifference>
    @Parameter(title: "microvolts", defaultUnit: .microvolts) var microvolts: Measurement<UnitElectricPotentialDifference>
    @Parameter(title: "millivolts", defaultUnit: .millivolts) var millivolts: Measurement<UnitElectricPotentialDifference>
    @Parameter(title: "volts", defaultUnit: .volts) var volts: Measurement<UnitElectricPotentialDifference>
    func perform() async throws -> some IntentResult { .result() }
}

struct OfElectricResistance: AppIntent {
    static let title: LocalizedStringResource = "ElectricResistance"
    @Parameter(title: "kiloohms", defaultUnit: .kiloohms) var kiloohms: Measurement<UnitElectricResistance>
    @Parameter(title: "megaohms", defaultUnit: .megaohms) var megaohms: Measurement<UnitElectricResistance>
    @Parameter(title: "microohms", defaultUnit: .microohms) var microohms: Measurement<UnitElectricResistance>
    @Parameter(title: "milliohms", defaultUnit: .milliohms) var milliohms: Measurement<UnitElectricResistance>
    @Parameter(title: "ohms", defaultUnit: .ohms) var ohms: Measurement<UnitElectricResistance>
    func perform() async throws -> some IntentResult { .result() }
}

struct OfEnergy: AppIntent {
    static let title: LocalizedStringResource = "Energy"
    @Parameter(title: "calories", defaultUnit: .calories) var calories: Measurement<UnitEnergy>
    @Parameter(title: "joules", defaultUnit: .joules) var joules: Measurement<UnitEnergy>
    @Parameter(title: "kilocalories", defaultUnit: .kilocalories) var kilocalories: Measurement<UnitEnergy>
    @Parameter(title: "kilojoules", defaultUnit: .kilojoules) var kilojoules: Measurement<UnitEnergy>
    @Parameter(title: "kilowattHours", defaultUnit: .kilowattHours) var kilowattHours: Measurement<UnitEnergy>
    func perform() async throws -> some IntentResult { .result() }
}

struct OfFrequency: AppIntent {
    static let title: LocalizedStringResource = "Frequency"
    @Parameter(title: "framesPerSecond", defaultUnit: .framesPerSecond) var framesPerSecond: Measurement<UnitFrequency>
    @Parameter(title: "gigahertz", defaultUnit: .gigahertz) var gigahertz: Measurement<UnitFrequency>
    @Parameter(title: "hertz", defaultUnit: .hertz) var hertz: Measurement<UnitFrequency>
    @Parameter(title: "kilohertz", defaultUnit: .kilohertz) var kilohertz: Measurement<UnitFrequency>
    @Parameter(title: "megahertz", defaultUnit: .megahertz) var megahertz: Measurement<UnitFrequency>
    @Parameter(title: "microhertz", defaultUnit: .microhertz) var microhertz: Measurement<UnitFrequency>
    @Parameter(title: "millihertz", defaultUnit: .millihertz) var millihertz: Measurement<UnitFrequency>
    @Parameter(title: "nanohertz", defaultUnit: .nanohertz) var nanohertz: Measurement<UnitFrequency>
    @Parameter(title: "terahertz", defaultUnit: .terahertz) var terahertz: Measurement<UnitFrequency>
    func perform() async throws -> some IntentResult { .result() }
}

struct OfFuelEfficiency: AppIntent {
    static let title: LocalizedStringResource = "FuelEfficiency"
    @Parameter(title: "litersPer100Kilometers", defaultUnit: .litersPer100Kilometers) var litersPer100Kilometers: Measurement<UnitFuelEfficiency>
    @Parameter(title: "milesPerGallon", defaultUnit: .milesPerGallon) var milesPerGallon: Measurement<UnitFuelEfficiency>
    @Parameter(title: "milesPerImperialGallon", defaultUnit: .milesPerImperialGallon) var milesPerImperialGallon: Measurement<UnitFuelEfficiency>
    func perform() async throws -> some IntentResult { .result() }
}

struct OfIlluminance: AppIntent {
    static let title: LocalizedStringResource = "Illuminance"
    @Parameter(title: "lux", defaultUnit: .lux) var lux: Measurement<UnitIlluminance>
    func perform() async throws -> some IntentResult { .result() }
}

struct OfInformationStorage: AppIntent {
    static let title: LocalizedStringResource = "InformationStorage"
    @Parameter(title: "bits", defaultUnit: .bits) var bits: Measurement<UnitInformationStorage>
    @Parameter(title: "bytes", defaultUnit: .bytes) var bytes: Measurement<UnitInformationStorage>
    @Parameter(title: "exabits", defaultUnit: .exabits) var exabits: Measurement<UnitInformationStorage>
    @Parameter(title: "exabytes", defaultUnit: .exabytes) var exabytes: Measurement<UnitInformationStorage>
    @Parameter(title: "exbibits", defaultUnit: .exbibits) var exbibits: Measurement<UnitInformationStorage>
    @Parameter(title: "exbibytes", defaultUnit: .exbibytes) var exbibytes: Measurement<UnitInformationStorage>
    @Parameter(title: "gibibits", defaultUnit: .gibibits) var gibibits: Measurement<UnitInformationStorage>
    @Parameter(title: "gibibytes", defaultUnit: .gibibytes) var gibibytes: Measurement<UnitInformationStorage>
    @Parameter(title: "gigabits", defaultUnit: .gigabits) var gigabits: Measurement<UnitInformationStorage>
    @Parameter(title: "gigabytes", defaultUnit: .gigabytes) var gigabytes: Measurement<UnitInformationStorage>
    @Parameter(title: "kibibits", defaultUnit: .kibibits) var kibibits: Measurement<UnitInformationStorage>
    @Parameter(title: "kibibytes", defaultUnit: .kibibytes) var kibibytes: Measurement<UnitInformationStorage>
    @Parameter(title: "kilobits", defaultUnit: .kilobits) var kilobits: Measurement<UnitInformationStorage>
    @Parameter(title: "kilobytes", defaultUnit: .kilobytes) var kilobytes: Measurement<UnitInformationStorage>
    @Parameter(title: "mebibits", defaultUnit: .mebibits) var mebibits: Measurement<UnitInformationStorage>
    @Parameter(title: "mebibytes", defaultUnit: .mebibytes) var mebibytes: Measurement<UnitInformationStorage>
    @Parameter(title: "megabits", defaultUnit: .megabits) var megabits: Measurement<UnitInformationStorage>
    @Parameter(title: "megabytes", defaultUnit: .megabytes) var megabytes: Measurement<UnitInformationStorage>
    @Parameter(title: "nibbles", defaultUnit: .nibbles) var nibbles: Measurement<UnitInformationStorage>
    @Parameter(title: "pebibits", defaultUnit: .pebibits) var pebibits: Measurement<UnitInformationStorage>
    @Parameter(title: "pebibytes", defaultUnit: .pebibytes) var pebibytes: Measurement<UnitInformationStorage>
    @Parameter(title: "petabits", defaultUnit: .petabits) var petabits: Measurement<UnitInformationStorage>
    @Parameter(title: "petabytes", defaultUnit: .petabytes) var petabytes: Measurement<UnitInformationStorage>
    @Parameter(title: "tebibits", defaultUnit: .tebibits) var tebibits: Measurement<UnitInformationStorage>
    @Parameter(title: "tebibytes", defaultUnit: .tebibytes) var tebibytes: Measurement<UnitInformationStorage>
    @Parameter(title: "terabits", defaultUnit: .terabits) var terabits: Measurement<UnitInformationStorage>
    @Parameter(title: "terabytes", defaultUnit: .terabytes) var terabytes: Measurement<UnitInformationStorage>
    @Parameter(title: "yobibits", defaultUnit: .yobibits) var yobibits: Measurement<UnitInformationStorage>
    @Parameter(title: "yobibytes", defaultUnit: .yobibytes) var yobibytes: Measurement<UnitInformationStorage>
    @Parameter(title: "yottabits", defaultUnit: .yottabits) var yottabits: Measurement<UnitInformationStorage>
    @Parameter(title: "yottabytes", defaultUnit: .yottabytes) var yottabytes: Measurement<UnitInformationStorage>
    @Parameter(title: "zebibits", defaultUnit: .zebibits) var zebibits: Measurement<UnitInformationStorage>
    @Parameter(title: "zebibytes", defaultUnit: .zebibytes) var zebibytes: Measurement<UnitInformationStorage>
    @Parameter(title: "zettabits", defaultUnit: .zettabits) var zettabits: Measurement<UnitInformationStorage>
    @Parameter(title: "zettabytes", defaultUnit: .zettabytes) var zettabytes: Measurement<UnitInformationStorage>
    func perform() async throws -> some IntentResult { .result() }
}

struct OfLength: AppIntent {
    static let title: LocalizedStringResource = "Length"
    @Parameter(title: "astronomicalUnits", defaultUnit: .astronomicalUnits) var astronomicalUnits: Measurement<UnitLength>
    @Parameter(title: "centimeters", defaultUnit: .centimeters) var centimeters: Measurement<UnitLength>
    @Parameter(title: "decameters", defaultUnit: .decameters) var decameters: Measurement<UnitLength>
    @Parameter(title: "decimeters", defaultUnit: .decimeters) var decimeters: Measurement<UnitLength>
    @Parameter(title: "fathoms", defaultUnit: .fathoms) var fathoms: Measurement<UnitLength>
    @Parameter(title: "feet", defaultUnit: .feet) var feet: Measurement<UnitLength>
    @Parameter(title: "furlongs", defaultUnit: .furlongs) var furlongs: Measurement<UnitLength>
    @Parameter(title: "hectometers", defaultUnit: .hectometers) var hectometers: Measurement<UnitLength>
    @Parameter(title: "inches", defaultUnit: .inches) var inches: Measurement<UnitLength>
    @Parameter(title: "kilometers", defaultUnit: .kilometers) var kilometers: Measurement<UnitLength>
    @Parameter(title: "lightyears", defaultUnit: .lightyears) var lightyears: Measurement<UnitLength>
    @Parameter(title: "megameters", defaultUnit: .megameters) var megameters: Measurement<UnitLength>
    @Parameter(title: "meters", defaultUnit: .meters) var meters: Measurement<UnitLength>
    @Parameter(title: "micrometers", defaultUnit: .micrometers) var micrometers: Measurement<UnitLength>
    @Parameter(title: "miles", defaultUnit: .miles) var miles: Measurement<UnitLength>
    @Parameter(title: "millimeters", defaultUnit: .millimeters) var millimeters: Measurement<UnitLength>
    @Parameter(title: "nanometers", defaultUnit: .nanometers) var nanometers: Measurement<UnitLength>
    @Parameter(title: "nauticalMiles", defaultUnit: .nauticalMiles) var nauticalMiles: Measurement<UnitLength>
    @Parameter(title: "parsecs", defaultUnit: .parsecs) var parsecs: Measurement<UnitLength>
    @Parameter(title: "picometers", defaultUnit: .picometers) var picometers: Measurement<UnitLength>
    @Parameter(title: "scandinavianMiles", defaultUnit: .scandinavianMiles) var scandinavianMiles: Measurement<UnitLength>
    @Parameter(title: "yards", defaultUnit: .yards) var yards: Measurement<UnitLength>
    func perform() async throws -> some IntentResult { .result() }
}

struct OfMass: AppIntent {
    static let title: LocalizedStringResource = "Mass"
    @Parameter(title: "carats", defaultUnit: .carats) var carats: Measurement<UnitMass>
    @Parameter(title: "centigrams", defaultUnit: .centigrams) var centigrams: Measurement<UnitMass>
    @Parameter(title: "decigrams", defaultUnit: .decigrams) var decigrams: Measurement<UnitMass>
    @Parameter(title: "grams", defaultUnit: .grams) var grams: Measurement<UnitMass>
    @Parameter(title: "kilograms", defaultUnit: .kilograms) var kilograms: Measurement<UnitMass>
    @Parameter(title: "metricTons", defaultUnit: .metricTons) var metricTons: Measurement<UnitMass>
    @Parameter(title: "micrograms", defaultUnit: .micrograms) var micrograms: Measurement<UnitMass>
    @Parameter(title: "milligrams", defaultUnit: .milligrams) var milligrams: Measurement<UnitMass>
    @Parameter(title: "nanograms", defaultUnit: .nanograms) var nanograms: Measurement<UnitMass>
    @Parameter(title: "ounces", defaultUnit: .ounces) var ounces: Measurement<UnitMass>
    @Parameter(title: "ouncesTroy", defaultUnit: .ouncesTroy) var ouncesTroy: Measurement<UnitMass>
    @Parameter(title: "picograms", defaultUnit: .picograms) var picograms: Measurement<UnitMass>
    @Parameter(title: "pounds", defaultUnit: .pounds) var pounds: Measurement<UnitMass>
    @Parameter(title: "shortTons", defaultUnit: .shortTons) var shortTons: Measurement<UnitMass>
    @Parameter(title: "slugs", defaultUnit: .slugs) var slugs: Measurement<UnitMass>
    @Parameter(title: "stones", defaultUnit: .stones) var stones: Measurement<UnitMass>
    func perform() async throws -> some IntentResult { .result() }
}

struct OfPower: AppIntent {
    static let title: LocalizedStringResource = "Power"
    @Parameter(title: "femtowatts", defaultUnit: .femtowatts) var femtowatts: Measurement<UnitPower>
    @Parameter(title: "gigawatts", defaultUnit: .gigawatts) var gigawatts: Measurement<UnitPower>
    @Parameter(title: "horsepower", defaultUnit: .horsepower) var horsepower: Measurement<UnitPower>
    @Parameter(title: "kilowatts", defaultUnit: .kilowatts) var kilowatts: Measurement<UnitPower>
    @Parameter(title: "megawatts", defaultUnit: .megawatts) var megawatts: Measurement<UnitPower>
    @Parameter(title: "microwatts", defaultUnit: .microwatts) var microwatts: Measurement<UnitPower>
    @Parameter(title: "milliwatts", defaultUnit: .milliwatts) var milliwatts: Measurement<UnitPower>
    @Parameter(title: "nanowatts", defaultUnit: .nanowatts) var nanowatts: Measurement<UnitPower>
    @Parameter(title: "picowatts", defaultUnit: .picowatts) var picowatts: Measurement<UnitPower>
    @Parameter(title: "terawatts", defaultUnit: .terawatts) var terawatts: Measurement<UnitPower>
    @Parameter(title: "watts", defaultUnit: .watts) var watts: Measurement<UnitPower>
    func perform() async throws -> some IntentResult { .result() }
}

struct OfPressure: AppIntent {
    static let title: LocalizedStringResource = "Pressure"
    @Parameter(title: "bars", defaultUnit: .bars) var bars: Measurement<UnitPressure>
    @Parameter(title: "gigapascals", defaultUnit: .gigapascals) var gigapascals: Measurement<UnitPressure>
    @Parameter(title: "hectopascals", defaultUnit: .hectopascals) var hectopascals: Measurement<UnitPressure>
    @Parameter(title: "inchesOfMercury", defaultUnit: .inchesOfMercury) var inchesOfMercury: Measurement<UnitPressure>
    @Parameter(title: "kilopascals", defaultUnit: .kilopascals) var kilopascals: Measurement<UnitPressure>
    @Parameter(title: "megapascals", defaultUnit: .megapascals) var megapascals: Measurement<UnitPressure>
    @Parameter(title: "millibars", defaultUnit: .millibars) var millibars: Measurement<UnitPressure>
    @Parameter(title: "millimetersOfMercury", defaultUnit: .millimetersOfMercury) var millimetersOfMercury: Measurement<UnitPressure>
    @Parameter(title: "newtonsPerMetersSquared", defaultUnit: .newtonsPerMetersSquared) var newtonsPerMetersSquared: Measurement<UnitPressure>
    @Parameter(title: "poundsForcePerSquareInch", defaultUnit: .poundsForcePerSquareInch) var poundsForcePerSquareInch: Measurement<UnitPressure>
    func perform() async throws -> some IntentResult { .result() }
}

struct OfSpeed: AppIntent {
    static let title: LocalizedStringResource = "Speed"
    @Parameter(title: "kilometersPerHour", defaultUnit: .kilometersPerHour) var kilometersPerHour: Measurement<UnitSpeed>
    @Parameter(title: "knots", defaultUnit: .knots) var knots: Measurement<UnitSpeed>
    @Parameter(title: "metersPerSecond", defaultUnit: .metersPerSecond) var metersPerSecond: Measurement<UnitSpeed>
    @Parameter(title: "milesPerHour", defaultUnit: .milesPerHour) var milesPerHour: Measurement<UnitSpeed>
    func perform() async throws -> some IntentResult { .result() }
}

struct OfTemperature: AppIntent {
    static let title: LocalizedStringResource = "Temperature"
    @Parameter(title: "celsius", defaultUnit: .celsius) var celsius: Measurement<UnitTemperature>
    @Parameter(title: "fahrenheit", defaultUnit: .fahrenheit) var fahrenheit: Measurement<UnitTemperature>
    @Parameter(title: "kelvin", defaultUnit: .kelvin) var kelvin: Measurement<UnitTemperature>
    func perform() async throws -> some IntentResult { .result() }
}

struct OfVolume: AppIntent {
    static let title: LocalizedStringResource = "Volume"
    @Parameter(title: "acreFeet", defaultUnit: .acreFeet) var acreFeet: Measurement<UnitVolume>
    @Parameter(title: "bushels", defaultUnit: .bushels) var bushels: Measurement<UnitVolume>
    @Parameter(title: "centiliters", defaultUnit: .centiliters) var centiliters: Measurement<UnitVolume>
    @Parameter(title: "cubicCentimeters", defaultUnit: .cubicCentimeters) var cubicCentimeters: Measurement<UnitVolume>
    @Parameter(title: "cubicDecimeters", defaultUnit: .cubicDecimeters) var cubicDecimeters: Measurement<UnitVolume>
    @Parameter(title: "cubicFeet", defaultUnit: .cubicFeet) var cubicFeet: Measurement<UnitVolume>
    @Parameter(title: "cubicInches", defaultUnit: .cubicInches) var cubicInches: Measurement<UnitVolume>
    @Parameter(title: "cubicKilometers", defaultUnit: .cubicKilometers) var cubicKilometers: Measurement<UnitVolume>
    @Parameter(title: "cubicMeters", defaultUnit: .cubicMeters) var cubicMeters: Measurement<UnitVolume>
    @Parameter(title: "cubicMiles", defaultUnit: .cubicMiles) var cubicMiles: Measurement<UnitVolume>
    @Parameter(title: "cubicMillimeters", defaultUnit: .cubicMillimeters) var cubicMillimeters: Measurement<UnitVolume>
    @Parameter(title: "cubicYards", defaultUnit: .cubicYards) var cubicYards: Measurement<UnitVolume>
    @Parameter(title: "cups", defaultUnit: .cups) var cups: Measurement<UnitVolume>
    @Parameter(title: "deciliters", defaultUnit: .deciliters) var deciliters: Measurement<UnitVolume>
    @Parameter(title: "fluidOunces", defaultUnit: .fluidOunces) var fluidOunces: Measurement<UnitVolume>
    @Parameter(title: "gallons", defaultUnit: .gallons) var gallons: Measurement<UnitVolume>
    @Parameter(title: "imperialFluidOunces", defaultUnit: .imperialFluidOunces) var imperialFluidOunces: Measurement<UnitVolume>
    @Parameter(title: "imperialGallons", defaultUnit: .imperialGallons) var imperialGallons: Measurement<UnitVolume>
    @Parameter(title: "imperialPints", defaultUnit: .imperialPints) var imperialPints: Measurement<UnitVolume>
    @Parameter(title: "imperialQuarts", defaultUnit: .imperialQuarts) var imperialQuarts: Measurement<UnitVolume>
    @Parameter(title: "imperialTablespoons", defaultUnit: .imperialTablespoons) var imperialTablespoons: Measurement<UnitVolume>
    @Parameter(title: "imperialTeaspoons", defaultUnit: .imperialTeaspoons) var imperialTeaspoons: Measurement<UnitVolume>
    @Parameter(title: "kiloliters", defaultUnit: .kiloliters) var kiloliters: Measurement<UnitVolume>
    @Parameter(title: "liters", defaultUnit: .liters) var liters: Measurement<UnitVolume>
    @Parameter(title: "megaliters", defaultUnit: .megaliters) var megaliters: Measurement<UnitVolume>
    @Parameter(title: "metricCups", defaultUnit: .metricCups) var metricCups: Measurement<UnitVolume>
    @Parameter(title: "milliliters", defaultUnit: .milliliters) var milliliters: Measurement<UnitVolume>
    @Parameter(title: "pints", defaultUnit: .pints) var pints: Measurement<UnitVolume>
    @Parameter(title: "quarts", defaultUnit: .quarts) var quarts: Measurement<UnitVolume>
    @Parameter(title: "tablespoons", defaultUnit: .tablespoons) var tablespoons: Measurement<UnitVolume>
    @Parameter(title: "teaspoons", defaultUnit: .teaspoons) var teaspoons: Measurement<UnitVolume>
    func perform() async throws -> some IntentResult { .result() }
}
