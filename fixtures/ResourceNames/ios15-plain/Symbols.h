#import <Foundation/Foundation.h>

#if __has_attribute(swift_private)
#define AC_SWIFT_PRIVATE __attribute__((swift_private))
#else
#define AC_SWIFT_PRIVATE
#endif

/// The resource bundle ID.
static NSString * const ACBundleID AC_SWIFT_PRIVATE = @"com.example.App";

/// The "colDark" asset catalog color resource.
static NSString * const ACColorNameColDark AC_SWIFT_PRIVATE = @"colDark";

/// The "colIpad" asset catalog color resource.
static NSString * const ACColorNameColIpad AC_SWIFT_PRIVATE = @"colIpad";

#warning The "All" image asset name resolves to a disallowed symbol "ACImageNameAll". Try renaming the asset.

/// The "URLImage" asset catalog image resource.
static NSString * const ACImageNameURLImage AC_SWIFT_PRIVATE = @"URLImage";

/// The "_X" asset catalog image resource.
static NSString * const ACImageNameX AC_SWIFT_PRIVATE = @"_X";

/// The "X/a" asset catalog image resource.
static NSString * const ACImageNameXA AC_SWIFT_PRIVATE = @"X/a";

/// The "URL/a" asset catalog image resource.
static NSString * const ACImageNameURLA AC_SWIFT_PRIVATE = @"URL/a";

#warning The "all" image asset name resolves to the symbol "ACImageNameAll" which already exists. Try renaming the asset.

/// The "allImage" asset catalog image resource.
static NSString * const ACImageNameAllImage AC_SWIFT_PRIVATE = @"allImage";

/// The "both" asset catalog image resource.
static NSString * const ACImageNameBoth AC_SWIFT_PRIVATE = @"both";

/// The "carOnly" asset catalog image resource.
static NSString * const ACImageNameCarOnly AC_SWIFT_PRIVATE = @"carOnly";

/// The "catalyst" asset catalog image resource.
static NSString * const ACImageNameCatalyst AC_SWIFT_PRIVATE = @"catalyst";

/// The "compactOnly" asset catalog image resource.
static NSString * const ACImageNameCompactOnly AC_SWIFT_PRIVATE = @"compactOnly";

/// The "darkOnly" asset catalog image resource.
static NSString * const ACImageNameDarkOnly AC_SWIFT_PRIVATE = @"darkOnly";

/// The "inWeird" asset catalog image resource.
static NSString * const ACImageNameInWeird AC_SWIFT_PRIVATE = @"inWeird";

/// The "ipadOnly" asset catalog image resource.
static NSString * const ACImageNameIpadOnly AC_SWIFT_PRIVATE = @"ipadOnly";

/// The "iphoneOnly" asset catalog image resource.
static NSString * const ACImageNameIphoneOnly AC_SWIFT_PRIVATE = @"iphoneOnly";

/// The "langOnly" asset catalog image resource.
static NSString * const ACImageNameLangOnly AC_SWIFT_PRIVATE = @"langOnly";

/// The "memOnly" asset catalog image resource.
static NSString * const ACImageNameMemOnly AC_SWIFT_PRIVATE = @"memOnly";

/// The "metalOnly" asset catalog image resource.
static NSString * const ACImageNameMetalOnly AC_SWIFT_PRIVATE = @"metalOnly";

/// The "odr" asset catalog image resource.
static NSString * const ACImageNameOdr AC_SWIFT_PRIVATE = @"odr";

/// The "p3Only" asset catalog image resource.
static NSString * const ACImageNameP3Only AC_SWIFT_PRIVATE = @"p3Only";

/// The "plain" asset catalog image resource.
static NSString * const ACImageNamePlain AC_SWIFT_PRIVATE = @"plain";

/// The "sprite" asset catalog image resource.
static NSString * const ACImageNameSprite AC_SWIFT_PRIVATE = @"sprite";

/// The "nsatlas/spriteB" asset catalog image resource.
static NSString * const ACImageNameNsatlasSpriteB AC_SWIFT_PRIVATE = @"nsatlas/spriteB";

/// The "subtype" asset catalog image resource.
static NSString * const ACImageNameSubtype AC_SWIFT_PRIVATE = @"subtype";

/// The "svg" asset catalog image resource.
static NSString * const ACImageNameSvg AC_SWIFT_PRIVATE = @"svg";

/// The "twoxOnly" asset catalog image resource.
static NSString * const ACImageNameTwoxOnly AC_SWIFT_PRIVATE = @"twoxOnly";

/// The "uniIpad" asset catalog image resource.
static NSString * const ACImageNameUniIpad AC_SWIFT_PRIVATE = @"uniIpad";

/// The "star" asset catalog image resource.
static NSString * const ACImageNameStar AC_SWIFT_PRIVATE = @"star";

/// The "starImage" asset catalog image resource.
static NSString * const ACImageNameStarImage AC_SWIFT_PRIVATE = @"starImage";

/// The "starSymbol" asset catalog image resource.
static NSString * const ACImageNameStarSymbol AC_SWIFT_PRIVATE = @"starSymbol";

#undef AC_SWIFT_PRIVATE
