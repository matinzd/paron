import SwiftData
import SwiftUI

@Model final class Item {
    var name = ""
    var number = 1
    init() {}
}

struct Queries: View {
    @Query var plain: [Item]
    @Query() var parentheses: [Item]
    @Query private var hidden: [Item]
    @Query fileprivate var long: Swift.Array<Item>
    @SwiftData.Query var qualified: [Item]
    @Query var withValue: [Item] = []
    @Query(sort: \Item.name) var sorted: [Item]
    @Query(sort: \Item.name, order: .reverse, animation: .default) var animated: [Item]
    @Query(filter: #Predicate<Item> { $0.number > 1 }, sort: [SortDescriptor(\Item.name)])
    var filtered: [Item]
    @Query(FetchDescriptor<Item>()) var described: [Item]
    @Query(sort: \Item.name, sectionBy: \Item.name) var sections: SectionedResults<Item, String>
    @State private var state = 1
    var body: some View { Text(plain.first?.name ?? "") }
}

final class InAClass {
    @Query var items: [Item]
    init() {}
}

@Query var global: [Item]
