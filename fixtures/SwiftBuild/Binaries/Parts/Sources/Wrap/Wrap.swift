import Cells
import Gears
import Spring

public func parts() -> [String] {
    ["cells: \(cells_count())", Gear(teeth: 30).describe(), "spring: \(spring_length())"]
}
