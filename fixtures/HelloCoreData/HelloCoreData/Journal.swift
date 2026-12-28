import CoreData

enum JournalError: Error {
    case noModel(String)
}

/// Writes a store with the first version of the model, opens it with the current one, and says what
/// is in it.
func readJournal() throws -> [String] {
    let folder = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: folder) }
    let store = folder.appending(path: "Journal.sqlite")

    var lines: [String] = []
    let old = try open(store, with: "Journal.momd/Journal.mom")
    for title in ["Monday", "Tuesday"] {
        let entry: NSManagedObject = insert("Entry", into: old)
        entry.setValue(title, forKey: "title")
        entry.setValue(Date(timeIntervalSince1970: title == "Monday" ? 0 : 86400), forKey: "date")
    }
    try old.save()
    try close(old)
    lines.append("Version 1: wrote Monday and Tuesday")

    let new = try open(store, with: "Journal.momd")
    let photo: Photo = insert("Photo", into: new)
    photo.title = "Wednesday"
    photo.created = Date(timeIntervalSince1970: 172_800)
    photo.image = Data(count: 200_000)
    photo.rating = 5
    let tag: Tag = insert("Tag", into: new)
    tag.name = "holiday"
    photo.addToTags(tag)
    try new.save()
    new.reset()

    let request: NSFetchRequest<Entry> = Entry.fetchRequest()
    request.sortDescriptors = [NSSortDescriptor(key: "created", ascending: true)]
    for entry in try new.fetch(request) {
        let tags = (entry.tags as? Set<Tag> ?? []).map(\.title).joined()
        let image = ((entry as? Photo)?.image).map { " \($0.count) bytes" } ?? ""
        let title = entry.title ?? "?"
        lines.append("\(title): rating \(entry.rating), price \(entry.price ?? 0) \(tags)\(image)")
    }

    // The limits of the model.
    let wrong: Entry = insert("Entry", into: new)
    wrong.created = Date()
    wrong.rating = 6
    let word: Tag = insert("Tag", into: new)
    word.name = "Not a word"
    let refused: [(NSManagedObject, String)] = [(wrong, "rating 6"), (word, "tag Not a word")]
    for (object, name) in refused {
        do {
            try object.validateForInsert()
            lines.append("\(name): accepted")
        } catch {
            lines.append("\(name): error \((error as NSError).code)")
        }
    }
    new.reset()
    // Two tags with one name.
    let twin: Tag = insert("Tag", into: new)
    twin.name = "holiday"
    do {
        try new.save()
        lines.append("a second holiday: accepted")
    } catch {
        lines.append("a second holiday: error \((error as NSError).code)")
    }
    try close(new)
    return lines
}

/// `Entry(context:)` does not know which of the two versions it belongs to.
private func insert<T>(_ entity: String, into context: NSManagedObjectContext) -> T {
    NSEntityDescription.insertNewObject(forEntityName: entity, into: context) as! T
}

private func open(_ store: URL, with name: String) throws -> NSManagedObjectContext {
    let url = Bundle.main.bundleURL.appending(path: name)
    guard let model = NSManagedObjectModel(contentsOf: url) else {
        throw JournalError.noModel(name)
    }
    let coordinator = NSPersistentStoreCoordinator(managedObjectModel: model)
    let options = [
        NSMigratePersistentStoresAutomaticallyOption: true,
        NSInferMappingModelAutomaticallyOption: true,
    ]
    try coordinator.addPersistentStore(
        ofType: NSSQLiteStoreType, configurationName: nil, at: store, options: options)
    let context = NSManagedObjectContext(concurrencyType: .mainQueueConcurrencyType)
    context.persistentStoreCoordinator = coordinator
    return context
}

private func close(_ context: NSManagedObjectContext) throws {
    context.reset()
    guard let coordinator = context.persistentStoreCoordinator else { return }
    for store in coordinator.persistentStores {
        try coordinator.remove(store)
    }
}
