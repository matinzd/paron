import SwiftData
import SwiftUI

@Model final class Item {
    var name = ""
    init() {}
}

struct Queries {
    @Query var noType
    @Query var noTypeWithValue = [Item]()
    @Query var (a, b): ([Item], [Item])
    @Query var c: [Item], d: [Item]
    @Query func function() {}
    @Query(sort: \Item.name) var sections: SectionedResults<Item, String>
    @Query var sectionsToo: SectionedResults<Item, String>
}
