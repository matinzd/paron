// What Apple's macros refuse in a schema.
import AppIntents

@AppIntent(schema: (.photos.openAsset))
struct Intent { var target: String }

@AppEntity(schema: (.photos.album))
struct Entity { var name: String }

@AppEnum(schema: (.photos.albumType))
enum Kind: String { case custom }

@AppIntent(schema: .photos.`openAsset`)
struct Ticks { var target: String }

@AppEntity(schema: .`photos`.album)
struct DomainTicks { var name: String }

@AppEnum(schema: .`photos`.`albumType`)
enum AllTicks: String { case custom }

@AssistantIntent(schema: (.photos.openAsset))
struct OldIntent {}

@AssistantEnum(schema: (.photos.albumType))
enum OldKind: String { case custom }
