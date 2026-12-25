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

@available(iOS 11.0, macOS 10.13, tvOS 11.0, *)
extension ColorResource {

    /// The "colDark" asset catalog color resource.
    static let colDark = ColorResource(name: "colDark", bundle: resourceBundle)

}

// MARK: - Image Symbols -

@available(iOS 11.0, macOS 10.7, tvOS 11.0, *)
extension ImageResource {

    #warning("The \"All\" image asset name resolves to a disallowed symbol \"all\". Try renaming the asset.")

    /// The "URL" asset catalog resource namespace.
    enum URL {

        /// The "URL/a" asset catalog image resource.
        static let a = ImageResource(name: "URL/a", bundle: resourceBundle)

    }

    /// The "URLImage" asset catalog image resource.
    static let URL = ImageResource(name: "URLImage", bundle: resourceBundle)

    /// The "X" asset catalog resource namespace.
    enum X {

        /// The "X/a" asset catalog image resource.
        static let a = ImageResource(name: "X/a", bundle: resourceBundle)

    }

    /// The "_X" asset catalog image resource.
    static let X = ImageResource(name: "_X", bundle: resourceBundle)

    #warning("The \"all\" image asset name resolves to the symbol \"all\" which already exists. Try renaming the asset.")

    #warning("The \"allImage\" image asset name resolves to the symbol \"all\" which already exists. Try renaming the asset.")

    /// The "both" asset catalog image resource.
    static let both = ImageResource(name: "both", bundle: resourceBundle)

    /// The "compactOnly" asset catalog image resource.
    static let compactOnly = ImageResource(name: "compactOnly", bundle: resourceBundle)

    /// The "darkOnly" asset catalog image resource.
    static let darkOnly = ImageResource(name: "darkOnly", bundle: resourceBundle)

    /// The "inWeird" asset catalog image resource.
    static let inWeird = ImageResource(name: "inWeird", bundle: resourceBundle)

    /// The "langOnly" asset catalog image resource.
    static let langOnly = ImageResource(name: "langOnly", bundle: resourceBundle)

    /// The "memOnly" asset catalog image resource.
    static let memOnly = ImageResource(name: "memOnly", bundle: resourceBundle)

    /// The "metalOnly" asset catalog image resource.
    static let metalOnly = ImageResource(name: "metalOnly", bundle: resourceBundle)

    /// The "nsatlas" asset catalog resource namespace.
    enum Nsatlas {

        /// The "nsatlas/spriteB" asset catalog image resource.
        static let spriteB = ImageResource(name: "nsatlas/spriteB", bundle: resourceBundle)

    }

    /// The "p3Only" asset catalog image resource.
    static let p3Only = ImageResource(name: "p3Only", bundle: resourceBundle)

    /// The "plain" asset catalog image resource.
    static let plain = ImageResource(name: "plain", bundle: resourceBundle)

    /// The "sprite" asset catalog image resource.
    static let sprite = ImageResource(name: "sprite", bundle: resourceBundle)

    /// The "star" asset catalog image resource.
    static let star = ImageResource(name: "star", bundle: resourceBundle)

    #warning("The \"starImage\" image asset name resolves to the symbol \"star\" which already exists. Try renaming the asset.")

    /// The "starSymbol" asset catalog image resource.
    static let starSymbol = ImageResource(name: "starSymbol", bundle: resourceBundle)

    /// The "svg" asset catalog image resource.
    static let svg = ImageResource(name: "svg", bundle: resourceBundle)

    /// The "twoxOnly" asset catalog image resource.
    static let twoxOnly = ImageResource(name: "twoxOnly", bundle: resourceBundle)

    /// The "uniIpad" asset catalog image resource.
    static let uniIpad = ImageResource(name: "uniIpad", bundle: resourceBundle)

}

// MARK: - Backwards Deployment Support -

/// A color resource.
struct ColorResource: Swift.Hashable, Swift.Sendable {

    /// An asset catalog color resource name.
    fileprivate let name: Swift.String

    /// An asset catalog color resource bundle.
    fileprivate let bundle: Foundation.Bundle

    /// Initialize a `ColorResource` with `name` and `bundle`.
    init(name: Swift.String, bundle: Foundation.Bundle) {
        self.name = name
        self.bundle = bundle
    }

}

/// An image resource.
struct ImageResource: Swift.Hashable, Swift.Sendable {

    /// An asset catalog image resource name.
    fileprivate let name: Swift.String

    /// An asset catalog image resource bundle.
    fileprivate let bundle: Foundation.Bundle

    /// Initialize an `ImageResource` with `name` and `bundle`.
    init(name: Swift.String, bundle: Foundation.Bundle) {
        self.name = name
        self.bundle = bundle
    }

}

#if canImport(AppKit)
@available(macOS 10.13, *)
@available(macCatalyst, unavailable)
extension AppKit.NSColor {

    /// Initialize a `NSColor` with a color resource.
    convenience init(resource: ColorResource) {
        self.init(named: NSColor.Name(resource.name), bundle: resource.bundle)!
    }

}

protocol _ACResourceInitProtocol {}
extension AppKit.NSImage: _ACResourceInitProtocol {}

@available(macOS 10.7, *)
@available(macCatalyst, unavailable)
extension _ACResourceInitProtocol {

    /// Initialize a `NSImage` with an image resource.
    init(resource: ImageResource) {
        self = resource.bundle.image(forResource: NSImage.Name(resource.name))! as! Self
    }

}
#endif

#if canImport(UIKit)
@available(iOS 11.0, tvOS 11.0, *)
@available(watchOS, unavailable)
extension UIKit.UIColor {

    /// Initialize a `UIColor` with a color resource.
    convenience init(resource: ColorResource) {
#if !os(watchOS)
        self.init(named: resource.name, in: resource.bundle, compatibleWith: nil)!
#else
        self.init()
#endif
    }

}

@available(iOS 11.0, tvOS 11.0, *)
@available(watchOS, unavailable)
extension UIKit.UIImage {

    /// Initialize a `UIImage` with an image resource.
    convenience init(resource: ImageResource) {
#if !os(watchOS)
        self.init(named: resource.name, in: resource.bundle, compatibleWith: nil)!
#else
        self.init()
#endif
    }

}
#endif

#if canImport(SwiftUI)
@available(iOS 13.0, macOS 10.15, tvOS 13.0, watchOS 6.0, *)
extension SwiftUI.Color {

    /// Initialize a `Color` with a color resource.
    init(_ resource: ColorResource) {
        self.init(resource.name, bundle: resource.bundle)
    }

}

@available(iOS 13.0, macOS 10.15, tvOS 13.0, watchOS 6.0, *)
extension SwiftUI.Image {

    /// Initialize an `Image` with an image resource.
    init(_ resource: ImageResource) {
        self.init(resource.name, bundle: resource.bundle)
    }

}
#endif