/// A static framework: its code is in the app.
public func sum(_ numbers: [Int]) -> Int {
    numbers.withUnsafeBufferPointer { sum($0.span) }
}

private func sum(_ numbers: Span<Int>) -> Int {
    guard size(of: numbers) > 0 else { return 0 }
    return numbers.indices.reduce(0) { $0 + numbers[$1] }
}

/// A function for any type needs the description of `Span`. An iOS before 26 does not have it, so
/// Xcode puts a library with it in the app.
private func size<Value: ~Escapable>(of _: borrowing Value) -> Int {
    MemoryLayout<Value>.size
}
