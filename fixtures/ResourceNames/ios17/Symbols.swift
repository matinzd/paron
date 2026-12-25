import Foundation
#if canImport(AppKit)
import AppKit
#endif
#if canImport(UIKit)
import UIKit
#endif
#if canImport(SwiftUI)
import SwiftUI
#endif
#if canImport(DeveloperToolsSupport)
import DeveloperToolsSupport
#endif

#if SWIFT_PACKAGE
private let resourceBundle = Foundation.Bundle.module
#else
private class ResourceBundleClass {}
private let resourceBundle = Foundation.Bundle(for: ResourceBundleClass.self)
#endif

// MARK: - Color Symbols -

@available(iOS 17.0, macOS 14.0, tvOS 17.0, watchOS 10.0, *)
extension DeveloperToolsSupport.ColorResource {

    /// The "colDark" asset catalog color resource.
    static let colDark = DeveloperToolsSupport.ColorResource(name: "colDark", bundle: resourceBundle)

}

// MARK: - Image Symbols -

@available(iOS 17.0, macOS 14.0, tvOS 17.0, watchOS 10.0, *)
extension DeveloperToolsSupport.ImageResource {

    #warning("The \"All\" image asset name resolves to a disallowed symbol \"all\". Try renaming the asset.")

    /// The "URL" asset catalog resource namespace.
    enum URL {

        /// The "URL/a" asset catalog image resource.
        static let a = DeveloperToolsSupport.ImageResource(name: "URL/a", bundle: resourceBundle)

    }

    /// The "URLImage" asset catalog image resource.
    static let URL = DeveloperToolsSupport.ImageResource(name: "URLImage", bundle: resourceBundle)

    /// The "X" asset catalog resource namespace.
    enum X {

        /// The "X/a" asset catalog image resource.
        static let a = DeveloperToolsSupport.ImageResource(name: "X/a", bundle: resourceBundle)

    }

    /// The "_X" asset catalog image resource.
    static let X = DeveloperToolsSupport.ImageResource(name: "_X", bundle: resourceBundle)

    #warning("The \"all\" image asset name resolves to the symbol \"all\" which already exists. Try renaming the asset.")

    #warning("The \"allImage\" image asset name resolves to the symbol \"all\" which already exists. Try renaming the asset.")

    /// The "both" asset catalog image resource.
    static let both = DeveloperToolsSupport.ImageResource(name: "both", bundle: resourceBundle)

    /// The "carOnly" asset catalog image resource.
    @available(watchOS, unavailable)
    static let carOnly = DeveloperToolsSupport.ImageResource(thinnableName: "carOnly", bundle: resourceBundle)

    /// The "compactOnly" asset catalog image resource.
    static let compactOnly = DeveloperToolsSupport.ImageResource(name: "compactOnly", bundle: resourceBundle)

    /// The "darkOnly" asset catalog image resource.
    static let darkOnly = DeveloperToolsSupport.ImageResource(name: "darkOnly", bundle: resourceBundle)

    /// The "inWeird" asset catalog image resource.
    static let inWeird = DeveloperToolsSupport.ImageResource(name: "inWeird", bundle: resourceBundle)

    /// The "iphoneOnly" asset catalog image resource.
    static let iphoneOnly = DeveloperToolsSupport.ImageResource(name: "iphoneOnly", bundle: resourceBundle)

    /// The "langOnly" asset catalog image resource.
    static let langOnly = DeveloperToolsSupport.ImageResource(name: "langOnly", bundle: resourceBundle)

    /// The "memOnly" asset catalog image resource.
    static let memOnly = DeveloperToolsSupport.ImageResource(name: "memOnly", bundle: resourceBundle)

    /// The "metalOnly" asset catalog image resource.
    static let metalOnly = DeveloperToolsSupport.ImageResource(name: "metalOnly", bundle: resourceBundle)

    /// The "nsatlas" asset catalog resource namespace.
    enum Nsatlas {

        /// The "nsatlas/spriteB" asset catalog image resource.
        static let spriteB = DeveloperToolsSupport.ImageResource(name: "nsatlas/spriteB", bundle: resourceBundle)

    }

    /// The "odr" asset catalog image resource.
    @available(watchOS, unavailable)
    static let odr = DeveloperToolsSupport.ImageResource(thinnableName: "odr", bundle: resourceBundle)

    /// The "p3Only" asset catalog image resource.
    static let p3Only = DeveloperToolsSupport.ImageResource(name: "p3Only", bundle: resourceBundle)

    /// The "plain" asset catalog image resource.
    static let plain = DeveloperToolsSupport.ImageResource(name: "plain", bundle: resourceBundle)

    /// The "sprite" asset catalog image resource.
    static let sprite = DeveloperToolsSupport.ImageResource(name: "sprite", bundle: resourceBundle)

    /// The "star" asset catalog image resource.
    static let star = DeveloperToolsSupport.ImageResource(name: "star", bundle: resourceBundle)

    #warning("The \"starImage\" image asset name resolves to the symbol \"star\" which already exists. Try renaming the asset.")

    /// The "starSymbol" asset catalog image resource.
    static let starSymbol = DeveloperToolsSupport.ImageResource(name: "starSymbol", bundle: resourceBundle)

    /// The "subtype" asset catalog image resource.
    static let subtype = DeveloperToolsSupport.ImageResource(name: "subtype", bundle: resourceBundle)

    /// The "svg" asset catalog image resource.
    static let svg = DeveloperToolsSupport.ImageResource(name: "svg", bundle: resourceBundle)

    /// The "twoxOnly" asset catalog image resource.
    static let twoxOnly = DeveloperToolsSupport.ImageResource(name: "twoxOnly", bundle: resourceBundle)

    /// The "uniIpad" asset catalog image resource.
    static let uniIpad = DeveloperToolsSupport.ImageResource(name: "uniIpad", bundle: resourceBundle)

}

// MARK: - Color Symbol Extensions -

#if canImport(AppKit)
@available(macOS 14.0, *)
@available(macCatalyst, unavailable)
extension AppKit.NSColor {

    /// The "colDark" asset catalog color.
    static var colDark: AppKit.NSColor {
#if !targetEnvironment(macCatalyst)
        .init(resource: .colDark)
#else
        .init()
#endif
    }

}
#endif

#if canImport(UIKit)
@available(iOS 17.0, tvOS 17.0, *)
@available(watchOS, unavailable)
extension UIKit.UIColor {

    /// The "colDark" asset catalog color.
    static var colDark: UIKit.UIColor {
#if !os(watchOS)
        .init(resource: .colDark)
#else
        .init()
#endif
    }

}
#endif

#if canImport(SwiftUI)
@available(iOS 17.0, macOS 14.0, tvOS 17.0, watchOS 10.0, *)
extension SwiftUI.Color {

    /// The "colDark" asset catalog color.
    static var colDark: SwiftUI.Color { .init(.colDark) }

}

@available(iOS 17.0, macOS 14.0, tvOS 17.0, watchOS 10.0, *)
extension SwiftUI.ShapeStyle where Self == SwiftUI.Color {

    /// The "colDark" asset catalog color.
    static var colDark: SwiftUI.Color { .init(.colDark) }

}
#endif

// MARK: - Image Symbol Extensions -

#if canImport(AppKit)
@available(macOS 14.0, *)
@available(macCatalyst, unavailable)
extension AppKit.NSImage {

    /// The "URL" asset catalog resource namespace.
    enum URL {

        /// The "URL/a" asset catalog image.
        static var a: AppKit.NSImage {
#if !targetEnvironment(macCatalyst)
            .init(resource: .URL.a)
#else
            .init()
#endif
        }

    }

    /// The "URLImage" asset catalog image.
    static var URL: AppKit.NSImage {
#if !targetEnvironment(macCatalyst)
        .init(resource: .URL)
#else
        .init()
#endif
    }

    /// The "X" asset catalog resource namespace.
    enum X {

        /// The "X/a" asset catalog image.
        static var a: AppKit.NSImage {
#if !targetEnvironment(macCatalyst)
            .init(resource: .X.a)
#else
            .init()
#endif
        }

    }

    /// The "_X" asset catalog image.
    static var X: AppKit.NSImage {
#if !targetEnvironment(macCatalyst)
        .init(resource: .X)
#else
        .init()
#endif
    }

    /// The "both" asset catalog image.
    static var both: AppKit.NSImage {
#if !targetEnvironment(macCatalyst)
        .init(resource: .both)
#else
        .init()
#endif
    }

    /// The "carOnly" asset catalog image.
    static var carOnly: AppKit.NSImage? {
#if !targetEnvironment(macCatalyst)
        .init(thinnableResource: .carOnly)
#else
        .init()
#endif
    }

    /// The "compactOnly" asset catalog image.
    static var compactOnly: AppKit.NSImage {
#if !targetEnvironment(macCatalyst)
        .init(resource: .compactOnly)
#else
        .init()
#endif
    }

    /// The "darkOnly" asset catalog image.
    static var darkOnly: AppKit.NSImage {
#if !targetEnvironment(macCatalyst)
        .init(resource: .darkOnly)
#else
        .init()
#endif
    }

    /// The "inWeird" asset catalog image.
    static var inWeird: AppKit.NSImage {
#if !targetEnvironment(macCatalyst)
        .init(resource: .inWeird)
#else
        .init()
#endif
    }

    /// The "iphoneOnly" asset catalog image.
    static var iphoneOnly: AppKit.NSImage {
#if !targetEnvironment(macCatalyst)
        .init(resource: .iphoneOnly)
#else
        .init()
#endif
    }

    /// The "langOnly" asset catalog image.
    static var langOnly: AppKit.NSImage {
#if !targetEnvironment(macCatalyst)
        .init(resource: .langOnly)
#else
        .init()
#endif
    }

    /// The "memOnly" asset catalog image.
    static var memOnly: AppKit.NSImage {
#if !targetEnvironment(macCatalyst)
        .init(resource: .memOnly)
#else
        .init()
#endif
    }

    /// The "metalOnly" asset catalog image.
    static var metalOnly: AppKit.NSImage {
#if !targetEnvironment(macCatalyst)
        .init(resource: .metalOnly)
#else
        .init()
#endif
    }

    /// The "nsatlas" asset catalog resource namespace.
    enum Nsatlas {

        /// The "nsatlas/spriteB" asset catalog image.
        static var spriteB: AppKit.NSImage {
#if !targetEnvironment(macCatalyst)
            .init(resource: .Nsatlas.spriteB)
#else
            .init()
#endif
        }

    }

    /// The "odr" asset catalog image.
    static var odr: AppKit.NSImage? {
#if !targetEnvironment(macCatalyst)
        .init(thinnableResource: .odr)
#else
        .init()
#endif
    }

    /// The "p3Only" asset catalog image.
    static var p3Only: AppKit.NSImage {
#if !targetEnvironment(macCatalyst)
        .init(resource: .p3Only)
#else
        .init()
#endif
    }

    /// The "plain" asset catalog image.
    static var plain: AppKit.NSImage {
#if !targetEnvironment(macCatalyst)
        .init(resource: .plain)
#else
        .init()
#endif
    }

    /// The "sprite" asset catalog image.
    static var sprite: AppKit.NSImage {
#if !targetEnvironment(macCatalyst)
        .init(resource: .sprite)
#else
        .init()
#endif
    }

    /// The "star" asset catalog image.
    static var star: AppKit.NSImage {
#if !targetEnvironment(macCatalyst)
        .init(resource: .star)
#else
        .init()
#endif
    }

    /// The "starSymbol" asset catalog image.
    static var starSymbol: AppKit.NSImage {
#if !targetEnvironment(macCatalyst)
        .init(resource: .starSymbol)
#else
        .init()
#endif
    }

    /// The "subtype" asset catalog image.
    static var subtype: AppKit.NSImage {
#if !targetEnvironment(macCatalyst)
        .init(resource: .subtype)
#else
        .init()
#endif
    }

    /// The "svg" asset catalog image.
    static var svg: AppKit.NSImage {
#if !targetEnvironment(macCatalyst)
        .init(resource: .svg)
#else
        .init()
#endif
    }

    /// The "twoxOnly" asset catalog image.
    static var twoxOnly: AppKit.NSImage {
#if !targetEnvironment(macCatalyst)
        .init(resource: .twoxOnly)
#else
        .init()
#endif
    }

    /// The "uniIpad" asset catalog image.
    static var uniIpad: AppKit.NSImage {
#if !targetEnvironment(macCatalyst)
        .init(resource: .uniIpad)
#else
        .init()
#endif
    }

}
#endif

#if canImport(UIKit)
@available(iOS 17.0, tvOS 17.0, *)
@available(watchOS, unavailable)
extension UIKit.UIImage {

    /// The "URL" asset catalog resource namespace.
    enum URL {

        /// The "URL/a" asset catalog image.
        static var a: UIKit.UIImage {
#if !os(watchOS)
            .init(resource: .URL.a)
#else
            .init()
#endif
        }

    }

    /// The "URLImage" asset catalog image.
    static var URL: UIKit.UIImage {
#if !os(watchOS)
        .init(resource: .URL)
#else
        .init()
#endif
    }

    /// The "X" asset catalog resource namespace.
    enum X {

        /// The "X/a" asset catalog image.
        static var a: UIKit.UIImage {
#if !os(watchOS)
            .init(resource: .X.a)
#else
            .init()
#endif
        }

    }

    /// The "_X" asset catalog image.
    static var X: UIKit.UIImage {
#if !os(watchOS)
        .init(resource: .X)
#else
        .init()
#endif
    }

    /// The "both" asset catalog image.
    static var both: UIKit.UIImage {
#if !os(watchOS)
        .init(resource: .both)
#else
        .init()
#endif
    }

    /// The "carOnly" asset catalog image.
    static var carOnly: UIKit.UIImage? {
#if !os(watchOS)
        .init(thinnableResource: .carOnly)
#else
        .init()
#endif
    }

    /// The "compactOnly" asset catalog image.
    static var compactOnly: UIKit.UIImage {
#if !os(watchOS)
        .init(resource: .compactOnly)
#else
        .init()
#endif
    }

    /// The "darkOnly" asset catalog image.
    static var darkOnly: UIKit.UIImage {
#if !os(watchOS)
        .init(resource: .darkOnly)
#else
        .init()
#endif
    }

    /// The "inWeird" asset catalog image.
    static var inWeird: UIKit.UIImage {
#if !os(watchOS)
        .init(resource: .inWeird)
#else
        .init()
#endif
    }

    /// The "iphoneOnly" asset catalog image.
    static var iphoneOnly: UIKit.UIImage {
#if !os(watchOS)
        .init(resource: .iphoneOnly)
#else
        .init()
#endif
    }

    /// The "langOnly" asset catalog image.
    static var langOnly: UIKit.UIImage {
#if !os(watchOS)
        .init(resource: .langOnly)
#else
        .init()
#endif
    }

    /// The "memOnly" asset catalog image.
    static var memOnly: UIKit.UIImage {
#if !os(watchOS)
        .init(resource: .memOnly)
#else
        .init()
#endif
    }

    /// The "metalOnly" asset catalog image.
    static var metalOnly: UIKit.UIImage {
#if !os(watchOS)
        .init(resource: .metalOnly)
#else
        .init()
#endif
    }

    /// The "nsatlas" asset catalog resource namespace.
    enum Nsatlas {

        /// The "nsatlas/spriteB" asset catalog image.
        static var spriteB: UIKit.UIImage {
#if !os(watchOS)
            .init(resource: .Nsatlas.spriteB)
#else
            .init()
#endif
        }

    }

    /// The "odr" asset catalog image.
    static var odr: UIKit.UIImage? {
#if !os(watchOS)
        .init(thinnableResource: .odr)
#else
        .init()
#endif
    }

    /// The "p3Only" asset catalog image.
    static var p3Only: UIKit.UIImage {
#if !os(watchOS)
        .init(resource: .p3Only)
#else
        .init()
#endif
    }

    /// The "plain" asset catalog image.
    static var plain: UIKit.UIImage {
#if !os(watchOS)
        .init(resource: .plain)
#else
        .init()
#endif
    }

    /// The "sprite" asset catalog image.
    static var sprite: UIKit.UIImage {
#if !os(watchOS)
        .init(resource: .sprite)
#else
        .init()
#endif
    }

    /// The "star" asset catalog image.
    static var star: UIKit.UIImage {
#if !os(watchOS)
        .init(resource: .star)
#else
        .init()
#endif
    }

    /// The "starSymbol" asset catalog image.
    static var starSymbol: UIKit.UIImage {
#if !os(watchOS)
        .init(resource: .starSymbol)
#else
        .init()
#endif
    }

    /// The "subtype" asset catalog image.
    static var subtype: UIKit.UIImage {
#if !os(watchOS)
        .init(resource: .subtype)
#else
        .init()
#endif
    }

    /// The "svg" asset catalog image.
    static var svg: UIKit.UIImage {
#if !os(watchOS)
        .init(resource: .svg)
#else
        .init()
#endif
    }

    /// The "twoxOnly" asset catalog image.
    static var twoxOnly: UIKit.UIImage {
#if !os(watchOS)
        .init(resource: .twoxOnly)
#else
        .init()
#endif
    }

    /// The "uniIpad" asset catalog image.
    static var uniIpad: UIKit.UIImage {
#if !os(watchOS)
        .init(resource: .uniIpad)
#else
        .init()
#endif
    }

}
#endif

// MARK: - Thinnable Asset Support -

@available(iOS 17.0, macOS 14.0, tvOS 17.0, watchOS 10.0, *)
@available(watchOS, unavailable)
extension DeveloperToolsSupport.ColorResource {

    private init?(thinnableName: Swift.String, bundle: Foundation.Bundle) {
#if canImport(AppKit) && os(macOS)
        if AppKit.NSColor(named: NSColor.Name(thinnableName), bundle: bundle) != nil {
            self.init(name: thinnableName, bundle: bundle)
        } else {
            return nil
        }
#elseif canImport(UIKit) && !os(watchOS)
        if UIKit.UIColor(named: thinnableName, in: bundle, compatibleWith: nil) != nil {
            self.init(name: thinnableName, bundle: bundle)
        } else {
            return nil
        }
#else
        return nil
#endif
    }

}

#if canImport(AppKit)
@available(macOS 14.0, *)
@available(macCatalyst, unavailable)
extension AppKit.NSColor {

    private convenience init?(thinnableResource: DeveloperToolsSupport.ColorResource?) {
#if !targetEnvironment(macCatalyst)
        if let resource = thinnableResource {
            self.init(resource: resource)
        } else {
            return nil
        }
#else
        return nil
#endif
    }

}
#endif

#if canImport(UIKit)
@available(iOS 17.0, tvOS 17.0, *)
@available(watchOS, unavailable)
extension UIKit.UIColor {

    private convenience init?(thinnableResource: DeveloperToolsSupport.ColorResource?) {
#if !os(watchOS)
        if let resource = thinnableResource {
            self.init(resource: resource)
        } else {
            return nil
        }
#else
        return nil
#endif
    }

}
#endif

#if canImport(SwiftUI)
@available(iOS 17.0, macOS 14.0, tvOS 17.0, watchOS 10.0, *)
extension SwiftUI.Color {

    private init?(thinnableResource: DeveloperToolsSupport.ColorResource?) {
        if let resource = thinnableResource {
            self.init(resource)
        } else {
            return nil
        }
    }

}

@available(iOS 17.0, macOS 14.0, tvOS 17.0, watchOS 10.0, *)
extension SwiftUI.ShapeStyle where Self == SwiftUI.Color {

    private init?(thinnableResource: DeveloperToolsSupport.ColorResource?) {
        if let resource = thinnableResource {
            self.init(resource)
        } else {
            return nil
        }
    }

}
#endif

@available(iOS 17.0, macOS 14.0, tvOS 17.0, watchOS 10.0, *)
@available(watchOS, unavailable)
extension DeveloperToolsSupport.ImageResource {

    private init?(thinnableName: Swift.String, bundle: Foundation.Bundle) {
#if canImport(AppKit) && os(macOS)
        if bundle.image(forResource: NSImage.Name(thinnableName)) != nil {
            self.init(name: thinnableName, bundle: bundle)
        } else {
            return nil
        }
#elseif canImport(UIKit) && !os(watchOS)
        if UIKit.UIImage(named: thinnableName, in: bundle, compatibleWith: nil) != nil {
            self.init(name: thinnableName, bundle: bundle)
        } else {
            return nil
        }
#else
        return nil
#endif
    }

}

#if canImport(AppKit)
@available(macOS 14.0, *)
@available(macCatalyst, unavailable)
extension AppKit.NSImage {

    private convenience init?(thinnableResource: DeveloperToolsSupport.ImageResource?) {
#if !targetEnvironment(macCatalyst)
        if let resource = thinnableResource {
            self.init(resource: resource)
        } else {
            return nil
        }
#else
        return nil
#endif
    }

}
#endif

#if canImport(UIKit)
@available(iOS 17.0, tvOS 17.0, *)
@available(watchOS, unavailable)
extension UIKit.UIImage {

    private convenience init?(thinnableResource: DeveloperToolsSupport.ImageResource?) {
#if !os(watchOS)
        if let resource = thinnableResource {
            self.init(resource: resource)
        } else {
            return nil
        }
#else
        return nil
#endif
    }

}
#endif

