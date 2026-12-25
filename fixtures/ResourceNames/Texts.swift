// 
// GeneratedStringSymbols_Texts.swift
// Auto-Generated symbols for localized strings defined in “Texts.xcstrings”.
// 

import Foundation

#if SWIFT_PACKAGE
private nonisolated let resourceBundle = Foundation.Bundle.module
@available(macOS 13, iOS 16, tvOS 16, watchOS 9, *)
private nonisolated let resourceBundleDescription = LocalizedStringResource.BundleDescription.atURL(resourceBundle.bundleURL)
#else

private class ResourceBundleClass {}
@available(macOS 13, iOS 16, tvOS 16, watchOS 9, *)
private nonisolated let resourceBundleDescription = LocalizedStringResource.BundleDescription.forClass(ResourceBundleClass.self)
#endif

@available(macOS 13, iOS 16, tvOS 16, watchOS 9, *)
nonisolated extension LocalizedStringResource {
    /// Namespace for strings in file “Texts.xcstrings”.
    enum Texts {
        /**
         Localized string for key “%#@a@ %#@b@ c” in table “Texts.xcstrings”.
         */
        static var _1$A2$BC: LocalizedStringResource {
            LocalizedStringResource("%#@a@ %#@b@ c", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “%#@a@ %@ %#@b@ c” in table “Texts.xcstrings”.
         */
        static var _1$A3$BC: LocalizedStringResource {
            LocalizedStringResource("%#@a@ %@ %#@b@ c", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “%#@files@” in table “Texts.xcstrings”.
         */
        static var _1$Files: LocalizedStringResource {
            LocalizedStringResource("%#@files@", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “%#@files@ in %#@folders@” in table “Texts.xcstrings”.
         */
        static func _1$FilesIn2$Folders(files: Int, folders: Int) -> LocalizedStringResource {
            LocalizedStringResource("%#@files@ in %#@folders@", defaultValue: "\(files, specifier: "%lld")\(folders, specifier: "%lld")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “%#@z@” in table “Texts.xcstrings”.
         */
        static var _1$Z: LocalizedStringResource {
            LocalizedStringResource("%#@z@", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “%()lld z” in table “Texts.xcstrings”.
         */
        static var lldZ: LocalizedStringResource {
            LocalizedStringResource("%()lld z", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “%.2f km” in table “Texts.xcstrings”.
         */
        static func km(_ arg1: Float) -> LocalizedStringResource {
            LocalizedStringResource("%.2f km", defaultValue: "\(arg1, specifier: "%.2f")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “%1$@ of %2$@” in table “Texts.xcstrings”.
         */
        static func of(_ arg1: String, _ arg2: String) -> LocalizedStringResource {
            LocalizedStringResource("%1$@ of %2$@", defaultValue: "\(arg1)\(arg2)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “%2$#@a@ c” in table “Texts.xcstrings”.
         */
        static var _2$AC: LocalizedStringResource {
            LocalizedStringResource("%2$#@a@ c", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “%@ key” in table “Texts.xcstrings”.
         */
        static var key: LocalizedStringResource {
            LocalizedStringResource("%@ key", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “%@_a” in table “Texts.xcstrings”.
         */
        static func _A(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("%@_a", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “%argx” in table “Texts.xcstrings”.
         */
        static var x: LocalizedStringResource {
            LocalizedStringResource("%argx", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “%lc a” in table “Texts.xcstrings”.
         */
        static var lcA: LocalizedStringResource {
            LocalizedStringResource("%lc a", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “%lld key %@” in table “Texts.xcstrings”.
         */
        static func key(_ arg1: Int, _ arg2: String) -> LocalizedStringResource {
            LocalizedStringResource("%lld key %@", defaultValue: "\(arg1, specifier: "%lld")\(arg2)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “%x hex” in table “Texts.xcstrings”.
         */
        static var hex: LocalizedStringResource {
            LocalizedStringResource("%x hex", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “100% done” in table “Texts.xcstrings”.
         */
        static var _100Done: LocalizedStringResource {
            LocalizedStringResource("100% done", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “100%done” in table “Texts.xcstrings”.
         */
        static var _100One: LocalizedStringResource {
            LocalizedStringResource("100%done", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “50 % z” in table “Texts.xcstrings”.
         */
        static var _50Z: LocalizedStringResource {
            LocalizedStringResource("50 % z", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “Any %@” in table “Texts.xcstrings”.
         */
        static func any(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("Any %@", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “Hello %(name)@” in table “Texts.xcstrings”.
         */
        static func hello(name: String) -> LocalizedStringResource {
            LocalizedStringResource("Hello %(name)@", defaultValue: "\(name)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “Key %@ only” in table “Texts.xcstrings”.
         */
        static func keyOnly(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("Key %@ only", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “Type %@” in table “Texts.xcstrings”.
         */
        static func type(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("Type %@", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “_ %@” in table “Texts.xcstrings”.
         */
        static func `_`(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("_ %@", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “a %#@files@ b” in table “Texts.xcstrings”.
         */
        static var a1$FilesB: LocalizedStringResource {
            LocalizedStringResource("a %#@files@ b", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “a'%@” in table “Texts.xcstrings”.
         */
        static var a: LocalizedStringResource {
            LocalizedStringResource("a'%@", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “b%arg%arg” in table “Texts.xcstrings”.
         */
        static var b: LocalizedStringResource {
            LocalizedStringResource("b%arg%arg", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “b6 %lld” in table “Texts.xcstrings”.
         */
        static func b6(_ arg1: Int) -> LocalizedStringResource {
            LocalizedStringResource("b6 %lld", defaultValue: "\(arg1, specifier: "%lld")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “c %@” in table “Texts.xcstrings”.
         */
        static func c(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("c %@", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “class %@” in table “Texts.xcstrings”.
         */
        static func `class`(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("class %@", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “d4 %@” in table “Texts.xcstrings”.
         */
        static var d4: LocalizedStringResource {
            LocalizedStringResource("d4 %@", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         a* /b/ *c
next

         
         Localized string for key “dup e* /f/ *” in table “Texts.xcstrings”.
         */
        static func dupEF(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("dup e*/f/*", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “esc a'p  ­       
 󠁁 q” in table “Texts.xcstrings”.
         */
        static var escAp­Q: LocalizedStringResource {
            LocalizedStringResource("esc a'p \u{7} \u{AD}    \0 \r \n \u{E0041} q", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n0 k” in table “Texts.xcstrings”.
         */
        static func f1N0K(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("f1n0 k", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n1 k” in table “Texts.xcstrings”.
         */
        static func f1N1K(_ arg1: Int32) -> LocalizedStringResource {
            LocalizedStringResource("f1n1 k", defaultValue: "\(arg1, specifier: "%d")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n10 k” in table “Texts.xcstrings”.
         */
        static func f1N10K(_ arg1: Float) -> LocalizedStringResource {
            LocalizedStringResource("f1n10 k", defaultValue: "\(arg1, specifier: "%f")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n14 k” in table “Texts.xcstrings”.
         */
        static func f1N14K(_ arg1: Double) -> LocalizedStringResource {
            LocalizedStringResource("f1n14 k", defaultValue: "\(arg1, specifier: "%g")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n23 k” in table “Texts.xcstrings”.
         */
        static var f1N23K: LocalizedStringResource {
            LocalizedStringResource("f1n23 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n24 k” in table “Texts.xcstrings”.
         */
        static func f1N24K(_ arg1: Int) -> LocalizedStringResource {
            LocalizedStringResource("f1n24 k", defaultValue: "\(arg1, specifier: "%lld")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n25 k” in table “Texts.xcstrings”.
         */
        static func f1N25K(_ arg1: Int) -> LocalizedStringResource {
            LocalizedStringResource("f1n25 k", defaultValue: "\(arg1, specifier: "%ld")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n32 k” in table “Texts.xcstrings”.
         */
        static func f1N32K(_ arg1: UInt) -> LocalizedStringResource {
            LocalizedStringResource("f1n32 k", defaultValue: "\(arg1, specifier: "%llu")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n33 k” in table “Texts.xcstrings”.
         */
        static func f1N33K(_ arg1: UInt) -> LocalizedStringResource {
            LocalizedStringResource("f1n33 k", defaultValue: "\(arg1, specifier: "%lu")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n4 k” in table “Texts.xcstrings”.
         */
        static func f1N4K(_ arg1: UInt32) -> LocalizedStringResource {
            LocalizedStringResource("f1n4 k", defaultValue: "\(arg1, specifier: "%u")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n45 k” in table “Texts.xcstrings”.
         */
        static func f1N45K(_ arg1: Double) -> LocalizedStringResource {
            LocalizedStringResource("f1n45 k", defaultValue: "\(arg1, specifier: "%lf")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n49 k” in table “Texts.xcstrings”.
         */
        static func f1N49K(_ arg1: Float) -> LocalizedStringResource {
            LocalizedStringResource("f1n49 k", defaultValue: "\(arg1, specifier: "%.2f")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n50 k” in table “Texts.xcstrings”.
         */
        static func f1N50K(_ arg1: Int32) -> LocalizedStringResource {
            LocalizedStringResource("f1n50 k", defaultValue: "\(arg1, specifier: "%5d")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n51 k” in table “Texts.xcstrings”.
         */
        static func f1N51K(_ arg1: Int32) -> LocalizedStringResource {
            LocalizedStringResource("f1n51 k", defaultValue: "\(arg1, specifier: "%05d")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n52 k” in table “Texts.xcstrings”.
         */
        static func f1N52K(_ arg1: Int32) -> LocalizedStringResource {
            LocalizedStringResource("f1n52 k", defaultValue: "\(arg1, specifier: "%-5d")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n53 k” in table “Texts.xcstrings”.
         */
        static func f1N53K(_ arg1: Int32) -> LocalizedStringResource {
            LocalizedStringResource("f1n53 k", defaultValue: "\(arg1, specifier: "%+d")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n54 k” in table “Texts.xcstrings”.
         */
        static var f1N54K: LocalizedStringResource {
            LocalizedStringResource("f1n54 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n55 k” in table “Texts.xcstrings”.
         */
        static func f1N55K(_ arg1: Int32) -> LocalizedStringResource {
            LocalizedStringResource("f1n55 k", defaultValue: "\(arg1, specifier: "%d")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n56 k” in table “Texts.xcstrings”.
         */
        static func f1N56K(_ arg1: Float) -> LocalizedStringResource {
            LocalizedStringResource("f1n56 k", defaultValue: "\(arg1, specifier: "%5.1f")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n57 k” in table “Texts.xcstrings”.
         */
        static func f1N57K(_ arg1: Float) -> LocalizedStringResource {
            LocalizedStringResource("f1n57 k", defaultValue: "\(arg1, specifier: "%05.2f")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n58 k” in table “Texts.xcstrings”.
         */
        static func f1N58K(_ arg1: Float) -> LocalizedStringResource {
            LocalizedStringResource("f1n58 k", defaultValue: "\(arg1, specifier: "%.0f")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n59 k” in table “Texts.xcstrings”.
         */
        static func f1N59K(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("f1n59 k", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n60 k” in table “Texts.xcstrings”.
         */
        static func f1N60K(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("f1n60 k", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n61 k” in table “Texts.xcstrings”.
         */
        static func f1N61K(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("f1n61 k", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n62 k” in table “Texts.xcstrings”.
         */
        static var f1N62K: LocalizedStringResource {
            LocalizedStringResource("f1n62 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n63 k” in table “Texts.xcstrings”.
         */
        static var f1N63K: LocalizedStringResource {
            LocalizedStringResource("f1n63 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n64 k” in table “Texts.xcstrings”.
         */
        static var f1N64K: LocalizedStringResource {
            LocalizedStringResource("f1n64 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n65 k” in table “Texts.xcstrings”.
         */
        static var f1N65K: LocalizedStringResource {
            LocalizedStringResource("f1n65 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n66 k” in table “Texts.xcstrings”.
         */
        static var f1N66K: LocalizedStringResource {
            LocalizedStringResource("f1n66 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n67 k” in table “Texts.xcstrings”.
         */
        static func f1N67K(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("f1n67 k", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n68 k” in table “Texts.xcstrings”.
         */
        static func f1N68K(_ arg1: Int) -> LocalizedStringResource {
            LocalizedStringResource("f1n68 k", defaultValue: "\(arg1, specifier: "%lld")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n69 k” in table “Texts.xcstrings”.
         */
        static func f1N69K(_ arg1: Float) -> LocalizedStringResource {
            LocalizedStringResource("f1n69 k", defaultValue: "\(arg1, specifier: "%.2f")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n71 k” in table “Texts.xcstrings”.
         */
        static var f1N71K: LocalizedStringResource {
            LocalizedStringResource("f1n71 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n72 k” in table “Texts.xcstrings”.
         */
        static var f1N72K: LocalizedStringResource {
            LocalizedStringResource("f1n72 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n73 k” in table “Texts.xcstrings”.
         */
        static var f1N73K: LocalizedStringResource {
            LocalizedStringResource("f1n73 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n74 k” in table “Texts.xcstrings”.
         */
        static var f1N74K: LocalizedStringResource {
            LocalizedStringResource("f1n74 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n75 k” in table “Texts.xcstrings”.
         */
        static var f1N75K: LocalizedStringResource {
            LocalizedStringResource("f1n75 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n76 k” in table “Texts.xcstrings”.
         */
        static func f1N76K(_ arg1: Int32) -> LocalizedStringResource {
            LocalizedStringResource("f1n76 k", defaultValue: "\(arg1, specifier: "%5d")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n77 k” in table “Texts.xcstrings”.
         */
        static func f1N77K(_ arg1: Float) -> LocalizedStringResource {
            LocalizedStringResource("f1n77 k", defaultValue: "\(arg1, specifier: "%05.2f")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n78 k” in table “Texts.xcstrings”.
         */
        static func f1N78K(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("f1n78 k", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n79 k” in table “Texts.xcstrings”.
         */
        static var f1N79K: LocalizedStringResource {
            LocalizedStringResource("f1n79 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n80 k” in table “Texts.xcstrings”.
         */
        static func f1N80K(_ arg1: Double) -> LocalizedStringResource {
            LocalizedStringResource("f1n80 k", defaultValue: "\(arg1, specifier: "%.2lf")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n82 k” in table “Texts.xcstrings”.
         */
        static var f1N82K: LocalizedStringResource {
            LocalizedStringResource("f1n82 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n83 k” in table “Texts.xcstrings”.
         */
        static var f1N83K: LocalizedStringResource {
            LocalizedStringResource("f1n83 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n84 k” in table “Texts.xcstrings”.
         */
        static var f1N84K: LocalizedStringResource {
            LocalizedStringResource("f1n84 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n85 k” in table “Texts.xcstrings”.
         */
        static var f1N85K: LocalizedStringResource {
            LocalizedStringResource("f1n85 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f1n86 k” in table “Texts.xcstrings”.
         */
        static var f1N86K: LocalizedStringResource {
            LocalizedStringResource("f1n86 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n0 k” in table “Texts.xcstrings”.
         */
        static var f2N0K: LocalizedStringResource {
            LocalizedStringResource("f2n0 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n1 k” in table “Texts.xcstrings”.
         */
        static func f2N1K(_ arg1: Int32) -> LocalizedStringResource {
            LocalizedStringResource("f2n1 k", defaultValue: "\(arg1, specifier: "%+5d")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n10 k” in table “Texts.xcstrings”.
         */
        static var f2N10K: LocalizedStringResource {
            LocalizedStringResource("f2n10 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n11 k” in table “Texts.xcstrings”.
         */
        static func f2N11K(_ arg1: Int32) -> LocalizedStringResource {
            LocalizedStringResource("f2n11 k", defaultValue: "\(arg1, specifier: "%00005d")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n12 k” in table “Texts.xcstrings”.
         */
        static var f2N12K: LocalizedStringResource {
            LocalizedStringResource("f2n12 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n13 k” in table “Texts.xcstrings”.
         */
        static var f2N13K: LocalizedStringResource {
            LocalizedStringResource("f2n13 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n15 k” in table “Texts.xcstrings”.
         */
        static func f2N15K(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("f2n15 k", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n16 k” in table “Texts.xcstrings”.
         */
        static func f2N16K(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("f2n16 k", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n17 k” in table “Texts.xcstrings”.
         */
        static func f2N17K(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("f2n17 k", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n18 k” in table “Texts.xcstrings”.
         */
        static func f2N18K(_ arg1: String, _ arg2: String) -> LocalizedStringResource {
            LocalizedStringResource("f2n18 k", defaultValue: "\(arg1)\(arg2)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n19 k” in table “Texts.xcstrings”.
         */
        static func f2N19K(_ arg1: Int, _ arg2: String) -> LocalizedStringResource {
            LocalizedStringResource("f2n19 k", defaultValue: "\(arg1, specifier: "%lld")\(arg2)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n2 k” in table “Texts.xcstrings”.
         */
        static func f2N2K(_ arg1: Int32) -> LocalizedStringResource {
            LocalizedStringResource("f2n2 k", defaultValue: "\(arg1, specifier: "%-05d")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n23 k” in table “Texts.xcstrings”.
         */
        static func f2N23K(_ arg1: String, _ arg2: String) -> LocalizedStringResource {
            LocalizedStringResource("f2n23 k", defaultValue: "\(arg1)\(arg2)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n24 k” in table “Texts.xcstrings”.
         */
        static var f2N24K: LocalizedStringResource {
            LocalizedStringResource("f2n24 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n25 k” in table “Texts.xcstrings”.
         */
        static func f2N25K(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("f2n25 k", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n26 k” in table “Texts.xcstrings”.
         */
        static var f2N26K: LocalizedStringResource {
            LocalizedStringResource("f2n26 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n27 k” in table “Texts.xcstrings”.
         */
        static var f2N27K: LocalizedStringResource {
            LocalizedStringResource("f2n27 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n28 k” in table “Texts.xcstrings”.
         */
        static func f2N28K(_ arg1: Int32) -> LocalizedStringResource {
            LocalizedStringResource("f2n28 k", defaultValue: "\(arg1, specifier: "%d")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n29 k” in table “Texts.xcstrings”.
         */
        static var f2N29K: LocalizedStringResource {
            LocalizedStringResource("f2n29 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n3 k” in table “Texts.xcstrings”.
         */
        static var f2N3K: LocalizedStringResource {
            LocalizedStringResource("f2n3 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n30 k” in table “Texts.xcstrings”.
         */
        static func f2N30K(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("f2n30 k", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n31 k” in table “Texts.xcstrings”.
         */
        static func f2N31K(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("f2n31 k", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n32 k” in table “Texts.xcstrings”.
         */
        static func f2N32K(a: String) -> LocalizedStringResource {
            LocalizedStringResource("f2n32 k", defaultValue: "\(a)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n33 k” in table “Texts.xcstrings”.
         */
        static func f2N33K(a: Int, b: String) -> LocalizedStringResource {
            LocalizedStringResource("f2n33 k", defaultValue: "\(a, specifier: "%lld")\(b)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n34 k” in table “Texts.xcstrings”.
         */
        static func f2N34K(a: String, b: String) -> LocalizedStringResource {
            LocalizedStringResource("f2n34 k", defaultValue: "\(a)\(b)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n35 k” in table “Texts.xcstrings”.
         */
        static func f2N35K(b: String, a: String) -> LocalizedStringResource {
            LocalizedStringResource("f2n35 k", defaultValue: "\(b)\(a)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n38 k” in table “Texts.xcstrings”.
         */
        static func f2N38K(aB: String) -> LocalizedStringResource {
            LocalizedStringResource("f2n38 k", defaultValue: "\(aB)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n39 k” in table “Texts.xcstrings”.
         */
        static func f2N39K(aB: String) -> LocalizedStringResource {
            LocalizedStringResource("f2n39 k", defaultValue: "\(aB)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n4 k” in table “Texts.xcstrings”.
         */
        static func f2N4K(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("f2n4 k", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n40 k” in table “Texts.xcstrings”.
         */
        static var f2N40K: LocalizedStringResource {
            LocalizedStringResource("f2n40 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n41 k” in table “Texts.xcstrings”.
         */
        static func f2N41K(_1: String) -> LocalizedStringResource {
            LocalizedStringResource("f2n41 k", defaultValue: "\(_1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n42 k” in table “Texts.xcstrings”.
         */
        static func f2N42K(`class`: String) -> LocalizedStringResource {
            LocalizedStringResource("f2n42 k", defaultValue: "\(`class`)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n43 k” in table “Texts.xcstrings”.
         */
        static func f2N43K(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("f2n43 k", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n44 k” in table “Texts.xcstrings”.
         */
        static func f2N44K(`in`: String) -> LocalizedStringResource {
            LocalizedStringResource("f2n44 k", defaultValue: "\(`in`)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n45 k” in table “Texts.xcstrings”.
         */
        static func f2N45K(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("f2n45 k", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n46 k” in table “Texts.xcstrings”.
         */
        static func f2N46K(name: String) -> LocalizedStringResource {
            LocalizedStringResource("f2n46 k", defaultValue: "\(name)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n47 k” in table “Texts.xcstrings”.
         */
        static func f2N47K(firstName: String) -> LocalizedStringResource {
            LocalizedStringResource("f2n47 k", defaultValue: "\(firstName)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n48 k” in table “Texts.xcstrings”.
         */
        static func f2N48K(é: String) -> LocalizedStringResource {
            LocalizedStringResource("f2n48 k", defaultValue: "\(é)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n49 k” in table “Texts.xcstrings”.
         */
        static func f2N49K(url: String) -> LocalizedStringResource {
            LocalizedStringResource("f2n49 k", defaultValue: "\(url)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n5 k” in table “Texts.xcstrings”.
         */
        static var f2N5K: LocalizedStringResource {
            LocalizedStringResource("f2n5 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n50 k” in table “Texts.xcstrings”.
         */
        static func f2N50K(name: Int32) -> LocalizedStringResource {
            LocalizedStringResource("f2n50 k", defaultValue: "\(name, specifier: "%05d")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n51 k” in table “Texts.xcstrings”.
         */
        static func f2N51K(a: Float) -> LocalizedStringResource {
            LocalizedStringResource("f2n51 k", defaultValue: "\(a, specifier: "%.2f")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n52 k” in table “Texts.xcstrings”.
         */
        static func f2N52K(a: Int32, _ arg2: String) -> LocalizedStringResource {
            LocalizedStringResource("f2n52 k", defaultValue: "\(a, specifier: "%5d")\(arg2)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n53 k” in table “Texts.xcstrings”.
         */
        static func f2N53K(_ arg1: String, b: String) -> LocalizedStringResource {
            LocalizedStringResource("f2n53 k", defaultValue: "\(arg1)\(b)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n54 k” in table “Texts.xcstrings”.
         */
        static var f2N54K: LocalizedStringResource {
            LocalizedStringResource("f2n54 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n56 k” in table “Texts.xcstrings”.
         */
        static var f2N56K: LocalizedStringResource {
            LocalizedStringResource("f2n56 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n57 k” in table “Texts.xcstrings”.
         */
        static var f2N57K: LocalizedStringResource {
            LocalizedStringResource("f2n57 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n58 k” in table “Texts.xcstrings”.
         */
        static func f2N58K(a: String, _ arg2: String) -> LocalizedStringResource {
            LocalizedStringResource("f2n58 k", defaultValue: "\(a)\(arg2)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n59 k” in table “Texts.xcstrings”.
         */
        static var f2N59K: LocalizedStringResource {
            LocalizedStringResource("f2n59 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n6 k” in table “Texts.xcstrings”.
         */
        static var f2N6K: LocalizedStringResource {
            LocalizedStringResource("f2n6 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n60 k” in table “Texts.xcstrings”.
         */
        static var f2N60K: LocalizedStringResource {
            LocalizedStringResource("f2n60 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n63 k” in table “Texts.xcstrings”.
         */
        static func f2N63K(arg1: String, _ arg2: String) -> LocalizedStringResource {
            LocalizedStringResource("f2n63 k", defaultValue: "\(arg1)\(arg2)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n64 k” in table “Texts.xcstrings”.
         */
        static func f2N64K(aB: String) -> LocalizedStringResource {
            LocalizedStringResource("f2n64 k", defaultValue: "\(aB)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n65 k” in table “Texts.xcstrings”.
         */
        static func f2N65K(`_`: String) -> LocalizedStringResource {
            LocalizedStringResource("f2n65 k", defaultValue: "\(`_`)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n68 k” in table “Texts.xcstrings”.
         */
        static var f2N68K: LocalizedStringResource {
            LocalizedStringResource("f2n68 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n69 k” in table “Texts.xcstrings”.
         */
        static var f2N69K: LocalizedStringResource {
            LocalizedStringResource("f2n69 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n7 k” in table “Texts.xcstrings”.
         */
        static func f2N7K(_ arg1: Int32) -> LocalizedStringResource {
            LocalizedStringResource("f2n7 k", defaultValue: "\(arg1, specifier: "%.5d")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n70 k” in table “Texts.xcstrings”.
         */
        static func f2N70K(a: Int32) -> LocalizedStringResource {
            LocalizedStringResource("f2n70 k", defaultValue: "\(a, specifier: "%-5d")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n71 k” in table “Texts.xcstrings”.
         */
        static func f2N71K(a: Int32) -> LocalizedStringResource {
            LocalizedStringResource("f2n71 k", defaultValue: "\(a, specifier: "%+d")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n8 k” in table “Texts.xcstrings”.
         */
        static func f2N8K(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("f2n8 k", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “f2n9 k” in table “Texts.xcstrings”.
         */
        static var f2N9K: LocalizedStringResource {
            LocalizedStringResource("f2n9 k", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%(foo)#@a@ z” in table “Texts.xcstrings”.
         */
        static var qFooAZ: LocalizedStringResource {
            LocalizedStringResource("q%(foo)#@a@ z", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%@ 520w” in table “Texts.xcstrings”.
         */
        static var q520W: LocalizedStringResource {
            LocalizedStringResource("q%@ 520w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%A 260w” in table “Texts.xcstrings”.
         */
        static var q260W: LocalizedStringResource {
            LocalizedStringResource("q%A 260w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%B 270w” in table “Texts.xcstrings”.
         */
        static var qB270W: LocalizedStringResource {
            LocalizedStringResource("q%B 270w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%C 280w” in table “Texts.xcstrings”.
         */
        static var q280W: LocalizedStringResource {
            LocalizedStringResource("q%C 280w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%D 290w” in table “Texts.xcstrings”.
         */
        static var q290W: LocalizedStringResource {
            LocalizedStringResource("q%D 290w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%E 300w” in table “Texts.xcstrings”.
         */
        static var q300W: LocalizedStringResource {
            LocalizedStringResource("q%E 300w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%F 310w” in table “Texts.xcstrings”.
         */
        static var q310W: LocalizedStringResource {
            LocalizedStringResource("q%F 310w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%G 320w” in table “Texts.xcstrings”.
         */
        static var q320W: LocalizedStringResource {
            LocalizedStringResource("q%G 320w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%H 330w” in table “Texts.xcstrings”.
         */
        static var qH330W: LocalizedStringResource {
            LocalizedStringResource("q%H 330w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%I 340w” in table “Texts.xcstrings”.
         */
        static var qI340W: LocalizedStringResource {
            LocalizedStringResource("q%I 340w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%J 350w” in table “Texts.xcstrings”.
         */
        static var qJ350W: LocalizedStringResource {
            LocalizedStringResource("q%J 350w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%K 360w” in table “Texts.xcstrings”.
         */
        static var qK360W: LocalizedStringResource {
            LocalizedStringResource("q%K 360w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%L 370w” in table “Texts.xcstrings”.
         */
        static var qL370W: LocalizedStringResource {
            LocalizedStringResource("q%L 370w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%L@ 529w” in table “Texts.xcstrings”.
         */
        static var qL529W: LocalizedStringResource {
            LocalizedStringResource("q%L@ 529w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%LA 269w” in table “Texts.xcstrings”.
         */
        static var q269W: LocalizedStringResource {
            LocalizedStringResource("q%LA 269w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%LB 279w” in table “Texts.xcstrings”.
         */
        static var qLb279W: LocalizedStringResource {
            LocalizedStringResource("q%LB 279w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%LC 289w” in table “Texts.xcstrings”.
         */
        static var qLc289W: LocalizedStringResource {
            LocalizedStringResource("q%LC 289w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%LD 299w” in table “Texts.xcstrings”.
         */
        static var qLd299W: LocalizedStringResource {
            LocalizedStringResource("q%LD 299w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%LE 309w” in table “Texts.xcstrings”.
         */
        static var q309W: LocalizedStringResource {
            LocalizedStringResource("q%LE 309w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%LF 319w” in table “Texts.xcstrings”.
         */
        static var q319W: LocalizedStringResource {
            LocalizedStringResource("q%LF 319w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%LG 329w” in table “Texts.xcstrings”.
         */
        static var q329W: LocalizedStringResource {
            LocalizedStringResource("q%LG 329w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%LH 339w” in table “Texts.xcstrings”.
         */
        static var qLh339W: LocalizedStringResource {
            LocalizedStringResource("q%LH 339w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%LI 349w” in table “Texts.xcstrings”.
         */
        static var qLi349W: LocalizedStringResource {
            LocalizedStringResource("q%LI 349w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%LJ 359w” in table “Texts.xcstrings”.
         */
        static var qLj359W: LocalizedStringResource {
            LocalizedStringResource("q%LJ 359w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%LK 369w” in table “Texts.xcstrings”.
         */
        static var qLk369W: LocalizedStringResource {
            LocalizedStringResource("q%LK 369w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%LL 379w” in table “Texts.xcstrings”.
         */
        static var qLl379W: LocalizedStringResource {
            LocalizedStringResource("q%LL 379w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%LM 389w” in table “Texts.xcstrings”.
         */
        static var qLm389W: LocalizedStringResource {
            LocalizedStringResource("q%LM 389w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%LN 399w” in table “Texts.xcstrings”.
         */
        static var qLn399W: LocalizedStringResource {
            LocalizedStringResource("q%LN 399w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%LO 409w” in table “Texts.xcstrings”.
         */
        static var qLo409W: LocalizedStringResource {
            LocalizedStringResource("q%LO 409w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%LP 419w” in table “Texts.xcstrings”.
         */
        static var qLp419W: LocalizedStringResource {
            LocalizedStringResource("q%LP 419w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%LQ 429w” in table “Texts.xcstrings”.
         */
        static var qLq429W: LocalizedStringResource {
            LocalizedStringResource("q%LQ 429w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%LR 439w” in table “Texts.xcstrings”.
         */
        static var qLr439W: LocalizedStringResource {
            LocalizedStringResource("q%LR 439w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%LS 449w” in table “Texts.xcstrings”.
         */
        static var qLs449W: LocalizedStringResource {
            LocalizedStringResource("q%LS 449w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%LT 459w” in table “Texts.xcstrings”.
         */
        static var qLt459W: LocalizedStringResource {
            LocalizedStringResource("q%LT 459w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%LU 469w” in table “Texts.xcstrings”.
         */
        static var qLu469W: LocalizedStringResource {
            LocalizedStringResource("q%LU 469w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%LV 479w” in table “Texts.xcstrings”.
         */
        static var qLv479W: LocalizedStringResource {
            LocalizedStringResource("q%LV 479w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%LW 489w” in table “Texts.xcstrings”.
         */
        static var qLw489W: LocalizedStringResource {
            LocalizedStringResource("q%LW 489w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%LX 499w” in table “Texts.xcstrings”.
         */
        static var qLx499W: LocalizedStringResource {
            LocalizedStringResource("q%LX 499w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%LY 509w” in table “Texts.xcstrings”.
         */
        static var qLy509W: LocalizedStringResource {
            LocalizedStringResource("q%LY 509w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%LZ 519w” in table “Texts.xcstrings”.
         */
        static var qLz519W: LocalizedStringResource {
            LocalizedStringResource("q%LZ 519w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%La 9w” in table “Texts.xcstrings”.
         */
        static var q9W: LocalizedStringResource {
            LocalizedStringResource("q%La 9w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%Lb 19w” in table “Texts.xcstrings”.
         */
        static var qLb19W: LocalizedStringResource {
            LocalizedStringResource("q%Lb 19w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%Lc 29w” in table “Texts.xcstrings”.
         */
        static var qLc29W: LocalizedStringResource {
            LocalizedStringResource("q%Lc 29w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%Ld 39w” in table “Texts.xcstrings”.
         */
        static var qLd39W: LocalizedStringResource {
            LocalizedStringResource("q%Ld 39w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%Le 49w” in table “Texts.xcstrings”.
         */
        static var q49W: LocalizedStringResource {
            LocalizedStringResource("q%Le 49w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%Lf 59w” in table “Texts.xcstrings”.
         */
        static var q59W: LocalizedStringResource {
            LocalizedStringResource("q%Lf 59w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%Lg 69w” in table “Texts.xcstrings”.
         */
        static var q69W: LocalizedStringResource {
            LocalizedStringResource("q%Lg 69w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%Lh 79w” in table “Texts.xcstrings”.
         */
        static var qLh79W: LocalizedStringResource {
            LocalizedStringResource("q%Lh 79w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%Li 89w” in table “Texts.xcstrings”.
         */
        static var qLi89W: LocalizedStringResource {
            LocalizedStringResource("q%Li 89w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%Lj 99w” in table “Texts.xcstrings”.
         */
        static var qLj99W: LocalizedStringResource {
            LocalizedStringResource("q%Lj 99w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%Lk 109w” in table “Texts.xcstrings”.
         */
        static var qLk109W: LocalizedStringResource {
            LocalizedStringResource("q%Lk 109w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%Ll 119w” in table “Texts.xcstrings”.
         */
        static var qLl119W: LocalizedStringResource {
            LocalizedStringResource("q%Ll 119w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%Lm 129w” in table “Texts.xcstrings”.
         */
        static var qLm129W: LocalizedStringResource {
            LocalizedStringResource("q%Lm 129w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%Ln 139w” in table “Texts.xcstrings”.
         */
        static var qLn139W: LocalizedStringResource {
            LocalizedStringResource("q%Ln 139w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%Lo 149w” in table “Texts.xcstrings”.
         */
        static var qLo149W: LocalizedStringResource {
            LocalizedStringResource("q%Lo 149w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%Lp 159w” in table “Texts.xcstrings”.
         */
        static var qLp159W: LocalizedStringResource {
            LocalizedStringResource("q%Lp 159w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%Lq 169w” in table “Texts.xcstrings”.
         */
        static var qLq169W: LocalizedStringResource {
            LocalizedStringResource("q%Lq 169w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%Lr 179w” in table “Texts.xcstrings”.
         */
        static var qLr179W: LocalizedStringResource {
            LocalizedStringResource("q%Lr 179w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%Ls 189w” in table “Texts.xcstrings”.
         */
        static var qLs189W: LocalizedStringResource {
            LocalizedStringResource("q%Ls 189w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%Lt 199w” in table “Texts.xcstrings”.
         */
        static var qLt199W: LocalizedStringResource {
            LocalizedStringResource("q%Lt 199w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%Lu 209w” in table “Texts.xcstrings”.
         */
        static var qLu209W: LocalizedStringResource {
            LocalizedStringResource("q%Lu 209w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%Lv 219w” in table “Texts.xcstrings”.
         */
        static var qLv219W: LocalizedStringResource {
            LocalizedStringResource("q%Lv 219w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%Lw 229w” in table “Texts.xcstrings”.
         */
        static var qLw229W: LocalizedStringResource {
            LocalizedStringResource("q%Lw 229w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%Lx 239w” in table “Texts.xcstrings”.
         */
        static var qLx239W: LocalizedStringResource {
            LocalizedStringResource("q%Lx 239w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%Ly 249w” in table “Texts.xcstrings”.
         */
        static var qLy249W: LocalizedStringResource {
            LocalizedStringResource("q%Ly 249w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%Lz 259w” in table “Texts.xcstrings”.
         */
        static var qLz259W: LocalizedStringResource {
            LocalizedStringResource("q%Lz 259w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%M 380w” in table “Texts.xcstrings”.
         */
        static var qM380W: LocalizedStringResource {
            LocalizedStringResource("q%M 380w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%N 390w” in table “Texts.xcstrings”.
         */
        static var qN390W: LocalizedStringResource {
            LocalizedStringResource("q%N 390w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%O 400w” in table “Texts.xcstrings”.
         */
        static var q400W: LocalizedStringResource {
            LocalizedStringResource("q%O 400w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%P 410w” in table “Texts.xcstrings”.
         */
        static var qP410W: LocalizedStringResource {
            LocalizedStringResource("q%P 410w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%Q 420w” in table “Texts.xcstrings”.
         */
        static var qQ420W: LocalizedStringResource {
            LocalizedStringResource("q%Q 420w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%R 430w” in table “Texts.xcstrings”.
         */
        static var qR430W: LocalizedStringResource {
            LocalizedStringResource("q%R 430w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%S 440w” in table “Texts.xcstrings”.
         */
        static var q440W: LocalizedStringResource {
            LocalizedStringResource("q%S 440w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%T 450w” in table “Texts.xcstrings”.
         */
        static var qT450W: LocalizedStringResource {
            LocalizedStringResource("q%T 450w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%U 460w” in table “Texts.xcstrings”.
         */
        static var q460W: LocalizedStringResource {
            LocalizedStringResource("q%U 460w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%V 470w” in table “Texts.xcstrings”.
         */
        static var qV470W: LocalizedStringResource {
            LocalizedStringResource("q%V 470w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%W 480w” in table “Texts.xcstrings”.
         */
        static var qW480W: LocalizedStringResource {
            LocalizedStringResource("q%W 480w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%X 490w” in table “Texts.xcstrings”.
         */
        static var q490W: LocalizedStringResource {
            LocalizedStringResource("q%X 490w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%Y 500w” in table “Texts.xcstrings”.
         */
        static var qY500W: LocalizedStringResource {
            LocalizedStringResource("q%Y 500w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%Z 510w” in table “Texts.xcstrings”.
         */
        static var qZ510W: LocalizedStringResource {
            LocalizedStringResource("q%Z 510w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%a 0w” in table “Texts.xcstrings”.
         */
        static var q0W: LocalizedStringResource {
            LocalizedStringResource("q%a 0w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%b 10w” in table “Texts.xcstrings”.
         */
        static var qB10W: LocalizedStringResource {
            LocalizedStringResource("q%b 10w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%c 20w” in table “Texts.xcstrings”.
         */
        static var q20W: LocalizedStringResource {
            LocalizedStringResource("q%c 20w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%d 30w” in table “Texts.xcstrings”.
         */
        static var q30W: LocalizedStringResource {
            LocalizedStringResource("q%d 30w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%e 40w” in table “Texts.xcstrings”.
         */
        static var q40W: LocalizedStringResource {
            LocalizedStringResource("q%e 40w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%f 50w” in table “Texts.xcstrings”.
         */
        static var q50W: LocalizedStringResource {
            LocalizedStringResource("q%f 50w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%g 60w” in table “Texts.xcstrings”.
         */
        static var q60W: LocalizedStringResource {
            LocalizedStringResource("q%g 60w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%h 70w” in table “Texts.xcstrings”.
         */
        static var qH70W: LocalizedStringResource {
            LocalizedStringResource("q%h 70w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%h@ 523w” in table “Texts.xcstrings”.
         */
        static var qH523W: LocalizedStringResource {
            LocalizedStringResource("q%h@ 523w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hA 263w” in table “Texts.xcstrings”.
         */
        static var qHA263W: LocalizedStringResource {
            LocalizedStringResource("q%hA 263w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hB 273w” in table “Texts.xcstrings”.
         */
        static var qHB273W: LocalizedStringResource {
            LocalizedStringResource("q%hB 273w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hC 283w” in table “Texts.xcstrings”.
         */
        static var qHC283W: LocalizedStringResource {
            LocalizedStringResource("q%hC 283w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hD 293w” in table “Texts.xcstrings”.
         */
        static var q293W: LocalizedStringResource {
            LocalizedStringResource("q%hD 293w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hE 303w” in table “Texts.xcstrings”.
         */
        static var qHE303W: LocalizedStringResource {
            LocalizedStringResource("q%hE 303w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hF 313w” in table “Texts.xcstrings”.
         */
        static var qHF313W: LocalizedStringResource {
            LocalizedStringResource("q%hF 313w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hG 323w” in table “Texts.xcstrings”.
         */
        static var qHG323W: LocalizedStringResource {
            LocalizedStringResource("q%hG 323w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hH 333w” in table “Texts.xcstrings”.
         */
        static var qHH333W: LocalizedStringResource {
            LocalizedStringResource("q%hH 333w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hI 343w” in table “Texts.xcstrings”.
         */
        static var qHI343W: LocalizedStringResource {
            LocalizedStringResource("q%hI 343w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hJ 353w” in table “Texts.xcstrings”.
         */
        static var qHJ353W: LocalizedStringResource {
            LocalizedStringResource("q%hJ 353w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hK 363w” in table “Texts.xcstrings”.
         */
        static var qHK363W: LocalizedStringResource {
            LocalizedStringResource("q%hK 363w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hL 373w” in table “Texts.xcstrings”.
         */
        static var qHL373W: LocalizedStringResource {
            LocalizedStringResource("q%hL 373w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hM 383w” in table “Texts.xcstrings”.
         */
        static var qHM383W: LocalizedStringResource {
            LocalizedStringResource("q%hM 383w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hN 393w” in table “Texts.xcstrings”.
         */
        static var qHN393W: LocalizedStringResource {
            LocalizedStringResource("q%hN 393w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hO 403w” in table “Texts.xcstrings”.
         */
        static var q403W: LocalizedStringResource {
            LocalizedStringResource("q%hO 403w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hP 413w” in table “Texts.xcstrings”.
         */
        static var qHP413W: LocalizedStringResource {
            LocalizedStringResource("q%hP 413w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hQ 423w” in table “Texts.xcstrings”.
         */
        static var qHQ423W: LocalizedStringResource {
            LocalizedStringResource("q%hQ 423w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hR 433w” in table “Texts.xcstrings”.
         */
        static var qHR433W: LocalizedStringResource {
            LocalizedStringResource("q%hR 433w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hS 443w” in table “Texts.xcstrings”.
         */
        static var qHS443W: LocalizedStringResource {
            LocalizedStringResource("q%hS 443w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hT 453w” in table “Texts.xcstrings”.
         */
        static var qHT453W: LocalizedStringResource {
            LocalizedStringResource("q%hT 453w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hU 463w” in table “Texts.xcstrings”.
         */
        static var q463W: LocalizedStringResource {
            LocalizedStringResource("q%hU 463w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hV 473w” in table “Texts.xcstrings”.
         */
        static var qHV473W: LocalizedStringResource {
            LocalizedStringResource("q%hV 473w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hW 483w” in table “Texts.xcstrings”.
         */
        static var qHW483W: LocalizedStringResource {
            LocalizedStringResource("q%hW 483w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hX 493w” in table “Texts.xcstrings”.
         */
        static var q493W: LocalizedStringResource {
            LocalizedStringResource("q%hX 493w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hY 503w” in table “Texts.xcstrings”.
         */
        static var qHY503W: LocalizedStringResource {
            LocalizedStringResource("q%hY 503w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hZ 513w” in table “Texts.xcstrings”.
         */
        static var qHZ513W: LocalizedStringResource {
            LocalizedStringResource("q%hZ 513w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%ha 3w” in table “Texts.xcstrings”.
         */
        static var qHa3W: LocalizedStringResource {
            LocalizedStringResource("q%ha 3w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hb 13w” in table “Texts.xcstrings”.
         */
        static var qHb13W: LocalizedStringResource {
            LocalizedStringResource("q%hb 13w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hc 23w” in table “Texts.xcstrings”.
         */
        static var qHc23W: LocalizedStringResource {
            LocalizedStringResource("q%hc 23w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hd 33w” in table “Texts.xcstrings”.
         */
        static var q33W: LocalizedStringResource {
            LocalizedStringResource("q%hd 33w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%he 43w” in table “Texts.xcstrings”.
         */
        static var qHe43W: LocalizedStringResource {
            LocalizedStringResource("q%he 43w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hf 53w” in table “Texts.xcstrings”.
         */
        static var qHf53W: LocalizedStringResource {
            LocalizedStringResource("q%hf 53w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hg 63w” in table “Texts.xcstrings”.
         */
        static var qHg63W: LocalizedStringResource {
            LocalizedStringResource("q%hg 63w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hh 73w” in table “Texts.xcstrings”.
         */
        static var qHh73W: LocalizedStringResource {
            LocalizedStringResource("q%hh 73w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hh@ 524w” in table “Texts.xcstrings”.
         */
        static var qHh524W: LocalizedStringResource {
            LocalizedStringResource("q%hh@ 524w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhA 264w” in table “Texts.xcstrings”.
         */
        static var qHhA264W: LocalizedStringResource {
            LocalizedStringResource("q%hhA 264w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhB 274w” in table “Texts.xcstrings”.
         */
        static var qHhB274W: LocalizedStringResource {
            LocalizedStringResource("q%hhB 274w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhC 284w” in table “Texts.xcstrings”.
         */
        static var qHhC284W: LocalizedStringResource {
            LocalizedStringResource("q%hhC 284w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhD 294w” in table “Texts.xcstrings”.
         */
        static var q294W: LocalizedStringResource {
            LocalizedStringResource("q%hhD 294w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhE 304w” in table “Texts.xcstrings”.
         */
        static var qHhE304W: LocalizedStringResource {
            LocalizedStringResource("q%hhE 304w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhF 314w” in table “Texts.xcstrings”.
         */
        static var qHhF314W: LocalizedStringResource {
            LocalizedStringResource("q%hhF 314w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhG 324w” in table “Texts.xcstrings”.
         */
        static var qHhG324W: LocalizedStringResource {
            LocalizedStringResource("q%hhG 324w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhH 334w” in table “Texts.xcstrings”.
         */
        static var qHhH334W: LocalizedStringResource {
            LocalizedStringResource("q%hhH 334w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhI 344w” in table “Texts.xcstrings”.
         */
        static var qHhI344W: LocalizedStringResource {
            LocalizedStringResource("q%hhI 344w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhJ 354w” in table “Texts.xcstrings”.
         */
        static var qHhJ354W: LocalizedStringResource {
            LocalizedStringResource("q%hhJ 354w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhK 364w” in table “Texts.xcstrings”.
         */
        static var qHhK364W: LocalizedStringResource {
            LocalizedStringResource("q%hhK 364w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhL 374w” in table “Texts.xcstrings”.
         */
        static var qHhL374W: LocalizedStringResource {
            LocalizedStringResource("q%hhL 374w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhM 384w” in table “Texts.xcstrings”.
         */
        static var qHhM384W: LocalizedStringResource {
            LocalizedStringResource("q%hhM 384w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhN 394w” in table “Texts.xcstrings”.
         */
        static var qHhN394W: LocalizedStringResource {
            LocalizedStringResource("q%hhN 394w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhO 404w” in table “Texts.xcstrings”.
         */
        static var q404W: LocalizedStringResource {
            LocalizedStringResource("q%hhO 404w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhP 414w” in table “Texts.xcstrings”.
         */
        static var qHhP414W: LocalizedStringResource {
            LocalizedStringResource("q%hhP 414w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhQ 424w” in table “Texts.xcstrings”.
         */
        static var qHhQ424W: LocalizedStringResource {
            LocalizedStringResource("q%hhQ 424w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhR 434w” in table “Texts.xcstrings”.
         */
        static var qHhR434W: LocalizedStringResource {
            LocalizedStringResource("q%hhR 434w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhS 444w” in table “Texts.xcstrings”.
         */
        static var qHhS444W: LocalizedStringResource {
            LocalizedStringResource("q%hhS 444w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhT 454w” in table “Texts.xcstrings”.
         */
        static var qHhT454W: LocalizedStringResource {
            LocalizedStringResource("q%hhT 454w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhU 464w” in table “Texts.xcstrings”.
         */
        static var q464W: LocalizedStringResource {
            LocalizedStringResource("q%hhU 464w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhV 474w” in table “Texts.xcstrings”.
         */
        static var qHhV474W: LocalizedStringResource {
            LocalizedStringResource("q%hhV 474w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhW 484w” in table “Texts.xcstrings”.
         */
        static var qHhW484W: LocalizedStringResource {
            LocalizedStringResource("q%hhW 484w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhX 494w” in table “Texts.xcstrings”.
         */
        static var q494W: LocalizedStringResource {
            LocalizedStringResource("q%hhX 494w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhY 504w” in table “Texts.xcstrings”.
         */
        static var qHhY504W: LocalizedStringResource {
            LocalizedStringResource("q%hhY 504w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhZ 514w” in table “Texts.xcstrings”.
         */
        static var qHhZ514W: LocalizedStringResource {
            LocalizedStringResource("q%hhZ 514w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hha 4w” in table “Texts.xcstrings”.
         */
        static var qHha4W: LocalizedStringResource {
            LocalizedStringResource("q%hha 4w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhb 14w” in table “Texts.xcstrings”.
         */
        static var qHhb14W: LocalizedStringResource {
            LocalizedStringResource("q%hhb 14w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhc 24w” in table “Texts.xcstrings”.
         */
        static var qHhc24W: LocalizedStringResource {
            LocalizedStringResource("q%hhc 24w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhd 34w” in table “Texts.xcstrings”.
         */
        static var q34W: LocalizedStringResource {
            LocalizedStringResource("q%hhd 34w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhe 44w” in table “Texts.xcstrings”.
         */
        static var qHhe44W: LocalizedStringResource {
            LocalizedStringResource("q%hhe 44w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhf 54w” in table “Texts.xcstrings”.
         */
        static var qHhf54W: LocalizedStringResource {
            LocalizedStringResource("q%hhf 54w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhg 64w” in table “Texts.xcstrings”.
         */
        static var qHhg64W: LocalizedStringResource {
            LocalizedStringResource("q%hhg 64w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhh 74w” in table “Texts.xcstrings”.
         */
        static var qHhh74W: LocalizedStringResource {
            LocalizedStringResource("q%hhh 74w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhi 84w” in table “Texts.xcstrings”.
         */
        static var q84W: LocalizedStringResource {
            LocalizedStringResource("q%hhi 84w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhj 94w” in table “Texts.xcstrings”.
         */
        static var qHhj94W: LocalizedStringResource {
            LocalizedStringResource("q%hhj 94w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhk 104w” in table “Texts.xcstrings”.
         */
        static var qHhk104W: LocalizedStringResource {
            LocalizedStringResource("q%hhk 104w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhl 114w” in table “Texts.xcstrings”.
         */
        static var qHhl114W: LocalizedStringResource {
            LocalizedStringResource("q%hhl 114w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhm 124w” in table “Texts.xcstrings”.
         */
        static var qHhm124W: LocalizedStringResource {
            LocalizedStringResource("q%hhm 124w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhn 134w” in table “Texts.xcstrings”.
         */
        static var qHhn134W: LocalizedStringResource {
            LocalizedStringResource("q%hhn 134w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hho 144w” in table “Texts.xcstrings”.
         */
        static var q144W: LocalizedStringResource {
            LocalizedStringResource("q%hho 144w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhp 154w” in table “Texts.xcstrings”.
         */
        static var qHhp154W: LocalizedStringResource {
            LocalizedStringResource("q%hhp 154w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhq 164w” in table “Texts.xcstrings”.
         */
        static var qHhq164W: LocalizedStringResource {
            LocalizedStringResource("q%hhq 164w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhr 174w” in table “Texts.xcstrings”.
         */
        static var qHhr174W: LocalizedStringResource {
            LocalizedStringResource("q%hhr 174w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhs 184w” in table “Texts.xcstrings”.
         */
        static var qHhs184W: LocalizedStringResource {
            LocalizedStringResource("q%hhs 184w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hht 194w” in table “Texts.xcstrings”.
         */
        static var qHht194W: LocalizedStringResource {
            LocalizedStringResource("q%hht 194w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhu 204w” in table “Texts.xcstrings”.
         */
        static var q204W: LocalizedStringResource {
            LocalizedStringResource("q%hhu 204w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhv 214w” in table “Texts.xcstrings”.
         */
        static var qHhv214W: LocalizedStringResource {
            LocalizedStringResource("q%hhv 214w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhw 224w” in table “Texts.xcstrings”.
         */
        static var qHhw224W: LocalizedStringResource {
            LocalizedStringResource("q%hhw 224w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhx 234w” in table “Texts.xcstrings”.
         */
        static var q234W: LocalizedStringResource {
            LocalizedStringResource("q%hhx 234w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhy 244w” in table “Texts.xcstrings”.
         */
        static var qHhy244W: LocalizedStringResource {
            LocalizedStringResource("q%hhy 244w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hhz 254w” in table “Texts.xcstrings”.
         */
        static var qHhz254W: LocalizedStringResource {
            LocalizedStringResource("q%hhz 254w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hi 83w” in table “Texts.xcstrings”.
         */
        static var q83W: LocalizedStringResource {
            LocalizedStringResource("q%hi 83w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hj 93w” in table “Texts.xcstrings”.
         */
        static var qHj93W: LocalizedStringResource {
            LocalizedStringResource("q%hj 93w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hk 103w” in table “Texts.xcstrings”.
         */
        static var qHk103W: LocalizedStringResource {
            LocalizedStringResource("q%hk 103w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hl 113w” in table “Texts.xcstrings”.
         */
        static var qHl113W: LocalizedStringResource {
            LocalizedStringResource("q%hl 113w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hm 123w” in table “Texts.xcstrings”.
         */
        static var qHm123W: LocalizedStringResource {
            LocalizedStringResource("q%hm 123w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hn 133w” in table “Texts.xcstrings”.
         */
        static var qHn133W: LocalizedStringResource {
            LocalizedStringResource("q%hn 133w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%ho 143w” in table “Texts.xcstrings”.
         */
        static var q143W: LocalizedStringResource {
            LocalizedStringResource("q%ho 143w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hp 153w” in table “Texts.xcstrings”.
         */
        static var qHp153W: LocalizedStringResource {
            LocalizedStringResource("q%hp 153w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hq 163w” in table “Texts.xcstrings”.
         */
        static var qHq163W: LocalizedStringResource {
            LocalizedStringResource("q%hq 163w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hr 173w” in table “Texts.xcstrings”.
         */
        static var qHr173W: LocalizedStringResource {
            LocalizedStringResource("q%hr 173w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hs 183w” in table “Texts.xcstrings”.
         */
        static var qHs183W: LocalizedStringResource {
            LocalizedStringResource("q%hs 183w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%ht 193w” in table “Texts.xcstrings”.
         */
        static var qHt193W: LocalizedStringResource {
            LocalizedStringResource("q%ht 193w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hu 203w” in table “Texts.xcstrings”.
         */
        static var q203W: LocalizedStringResource {
            LocalizedStringResource("q%hu 203w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hv 213w” in table “Texts.xcstrings”.
         */
        static var qHv213W: LocalizedStringResource {
            LocalizedStringResource("q%hv 213w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hw 223w” in table “Texts.xcstrings”.
         */
        static var qHw223W: LocalizedStringResource {
            LocalizedStringResource("q%hw 223w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hx 233w” in table “Texts.xcstrings”.
         */
        static var q233W: LocalizedStringResource {
            LocalizedStringResource("q%hx 233w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hy 243w” in table “Texts.xcstrings”.
         */
        static var qHy243W: LocalizedStringResource {
            LocalizedStringResource("q%hy 243w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%hz 253w” in table “Texts.xcstrings”.
         */
        static var qHz253W: LocalizedStringResource {
            LocalizedStringResource("q%hz 253w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%i 80w” in table “Texts.xcstrings”.
         */
        static var q80W: LocalizedStringResource {
            LocalizedStringResource("q%i 80w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%j 90w” in table “Texts.xcstrings”.
         */
        static var qJ90W: LocalizedStringResource {
            LocalizedStringResource("q%j 90w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%j@ 528w” in table “Texts.xcstrings”.
         */
        static var qJ528W: LocalizedStringResource {
            LocalizedStringResource("q%j@ 528w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jA 268w” in table “Texts.xcstrings”.
         */
        static var qJA268W: LocalizedStringResource {
            LocalizedStringResource("q%jA 268w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jB 278w” in table “Texts.xcstrings”.
         */
        static var qJB278W: LocalizedStringResource {
            LocalizedStringResource("q%jB 278w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jC 288w” in table “Texts.xcstrings”.
         */
        static var qJC288W: LocalizedStringResource {
            LocalizedStringResource("q%jC 288w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jD 298w” in table “Texts.xcstrings”.
         */
        static var q298W: LocalizedStringResource {
            LocalizedStringResource("q%jD 298w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jE 308w” in table “Texts.xcstrings”.
         */
        static var qJE308W: LocalizedStringResource {
            LocalizedStringResource("q%jE 308w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jF 318w” in table “Texts.xcstrings”.
         */
        static var qJF318W: LocalizedStringResource {
            LocalizedStringResource("q%jF 318w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jG 328w” in table “Texts.xcstrings”.
         */
        static var qJG328W: LocalizedStringResource {
            LocalizedStringResource("q%jG 328w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jH 338w” in table “Texts.xcstrings”.
         */
        static var qJH338W: LocalizedStringResource {
            LocalizedStringResource("q%jH 338w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jI 348w” in table “Texts.xcstrings”.
         */
        static var qJI348W: LocalizedStringResource {
            LocalizedStringResource("q%jI 348w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jJ 358w” in table “Texts.xcstrings”.
         */
        static var qJJ358W: LocalizedStringResource {
            LocalizedStringResource("q%jJ 358w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jK 368w” in table “Texts.xcstrings”.
         */
        static var qJK368W: LocalizedStringResource {
            LocalizedStringResource("q%jK 368w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jL 378w” in table “Texts.xcstrings”.
         */
        static var qJL378W: LocalizedStringResource {
            LocalizedStringResource("q%jL 378w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jM 388w” in table “Texts.xcstrings”.
         */
        static var qJM388W: LocalizedStringResource {
            LocalizedStringResource("q%jM 388w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jN 398w” in table “Texts.xcstrings”.
         */
        static var qJN398W: LocalizedStringResource {
            LocalizedStringResource("q%jN 398w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jO 408w” in table “Texts.xcstrings”.
         */
        static var q408W: LocalizedStringResource {
            LocalizedStringResource("q%jO 408w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jP 418w” in table “Texts.xcstrings”.
         */
        static var qJP418W: LocalizedStringResource {
            LocalizedStringResource("q%jP 418w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jQ 428w” in table “Texts.xcstrings”.
         */
        static var qJQ428W: LocalizedStringResource {
            LocalizedStringResource("q%jQ 428w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jR 438w” in table “Texts.xcstrings”.
         */
        static var qJR438W: LocalizedStringResource {
            LocalizedStringResource("q%jR 438w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jS 448w” in table “Texts.xcstrings”.
         */
        static var qJS448W: LocalizedStringResource {
            LocalizedStringResource("q%jS 448w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jT 458w” in table “Texts.xcstrings”.
         */
        static var qJT458W: LocalizedStringResource {
            LocalizedStringResource("q%jT 458w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jU 468w” in table “Texts.xcstrings”.
         */
        static var q468W: LocalizedStringResource {
            LocalizedStringResource("q%jU 468w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jV 478w” in table “Texts.xcstrings”.
         */
        static var qJV478W: LocalizedStringResource {
            LocalizedStringResource("q%jV 478w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jW 488w” in table “Texts.xcstrings”.
         */
        static var qJW488W: LocalizedStringResource {
            LocalizedStringResource("q%jW 488w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jX 498w” in table “Texts.xcstrings”.
         */
        static var q498W: LocalizedStringResource {
            LocalizedStringResource("q%jX 498w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jY 508w” in table “Texts.xcstrings”.
         */
        static var qJY508W: LocalizedStringResource {
            LocalizedStringResource("q%jY 508w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jZ 518w” in table “Texts.xcstrings”.
         */
        static var qJZ518W: LocalizedStringResource {
            LocalizedStringResource("q%jZ 518w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%ja 8w” in table “Texts.xcstrings”.
         */
        static var qJa8W: LocalizedStringResource {
            LocalizedStringResource("q%ja 8w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jb 18w” in table “Texts.xcstrings”.
         */
        static var qJb18W: LocalizedStringResource {
            LocalizedStringResource("q%jb 18w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jc 28w” in table “Texts.xcstrings”.
         */
        static var qJc28W: LocalizedStringResource {
            LocalizedStringResource("q%jc 28w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jd 38w” in table “Texts.xcstrings”.
         */
        static var q38W: LocalizedStringResource {
            LocalizedStringResource("q%jd 38w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%je 48w” in table “Texts.xcstrings”.
         */
        static var qJe48W: LocalizedStringResource {
            LocalizedStringResource("q%je 48w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jf 58w” in table “Texts.xcstrings”.
         */
        static var qJf58W: LocalizedStringResource {
            LocalizedStringResource("q%jf 58w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jg 68w” in table “Texts.xcstrings”.
         */
        static var qJg68W: LocalizedStringResource {
            LocalizedStringResource("q%jg 68w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jh 78w” in table “Texts.xcstrings”.
         */
        static var qJh78W: LocalizedStringResource {
            LocalizedStringResource("q%jh 78w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%ji 88w” in table “Texts.xcstrings”.
         */
        static var q88W: LocalizedStringResource {
            LocalizedStringResource("q%ji 88w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jj 98w” in table “Texts.xcstrings”.
         */
        static var qJj98W: LocalizedStringResource {
            LocalizedStringResource("q%jj 98w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jk 108w” in table “Texts.xcstrings”.
         */
        static var qJk108W: LocalizedStringResource {
            LocalizedStringResource("q%jk 108w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jl 118w” in table “Texts.xcstrings”.
         */
        static var qJl118W: LocalizedStringResource {
            LocalizedStringResource("q%jl 118w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jm 128w” in table “Texts.xcstrings”.
         */
        static var qJm128W: LocalizedStringResource {
            LocalizedStringResource("q%jm 128w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jn 138w” in table “Texts.xcstrings”.
         */
        static var qJn138W: LocalizedStringResource {
            LocalizedStringResource("q%jn 138w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jo 148w” in table “Texts.xcstrings”.
         */
        static var q148W: LocalizedStringResource {
            LocalizedStringResource("q%jo 148w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jp 158w” in table “Texts.xcstrings”.
         */
        static var qJp158W: LocalizedStringResource {
            LocalizedStringResource("q%jp 158w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jq 168w” in table “Texts.xcstrings”.
         */
        static var qJq168W: LocalizedStringResource {
            LocalizedStringResource("q%jq 168w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jr 178w” in table “Texts.xcstrings”.
         */
        static var qJr178W: LocalizedStringResource {
            LocalizedStringResource("q%jr 178w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%js 188w” in table “Texts.xcstrings”.
         */
        static var qJs188W: LocalizedStringResource {
            LocalizedStringResource("q%js 188w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jt 198w” in table “Texts.xcstrings”.
         */
        static var qJt198W: LocalizedStringResource {
            LocalizedStringResource("q%jt 198w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%ju 208w” in table “Texts.xcstrings”.
         */
        static var q208W: LocalizedStringResource {
            LocalizedStringResource("q%ju 208w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jv 218w” in table “Texts.xcstrings”.
         */
        static var qJv218W: LocalizedStringResource {
            LocalizedStringResource("q%jv 218w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jw 228w” in table “Texts.xcstrings”.
         */
        static var qJw228W: LocalizedStringResource {
            LocalizedStringResource("q%jw 228w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jx 238w” in table “Texts.xcstrings”.
         */
        static var q238W: LocalizedStringResource {
            LocalizedStringResource("q%jx 238w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jy 248w” in table “Texts.xcstrings”.
         */
        static var qJy248W: LocalizedStringResource {
            LocalizedStringResource("q%jy 248w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%jz 258w” in table “Texts.xcstrings”.
         */
        static var qJz258W: LocalizedStringResource {
            LocalizedStringResource("q%jz 258w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%k 100w” in table “Texts.xcstrings”.
         */
        static var qK100W: LocalizedStringResource {
            LocalizedStringResource("q%k 100w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%l 110w” in table “Texts.xcstrings”.
         */
        static var qL110W: LocalizedStringResource {
            LocalizedStringResource("q%l 110w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%l@ 521w” in table “Texts.xcstrings”.
         */
        static var qL521W: LocalizedStringResource {
            LocalizedStringResource("q%l@ 521w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lA 261w” in table “Texts.xcstrings”.
         */
        static var q261W: LocalizedStringResource {
            LocalizedStringResource("q%lA 261w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lB 271w” in table “Texts.xcstrings”.
         */
        static var qLB271W: LocalizedStringResource {
            LocalizedStringResource("q%lB 271w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lC 281w” in table “Texts.xcstrings”.
         */
        static var qLC281W: LocalizedStringResource {
            LocalizedStringResource("q%lC 281w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lD 291w” in table “Texts.xcstrings”.
         */
        static var q291W: LocalizedStringResource {
            LocalizedStringResource("q%lD 291w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lE 301w” in table “Texts.xcstrings”.
         */
        static var q301W: LocalizedStringResource {
            LocalizedStringResource("q%lE 301w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lF 311w” in table “Texts.xcstrings”.
         */
        static var q311W: LocalizedStringResource {
            LocalizedStringResource("q%lF 311w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lG 321w” in table “Texts.xcstrings”.
         */
        static var q321W: LocalizedStringResource {
            LocalizedStringResource("q%lG 321w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lH 331w” in table “Texts.xcstrings”.
         */
        static var qLH331W: LocalizedStringResource {
            LocalizedStringResource("q%lH 331w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lI 341w” in table “Texts.xcstrings”.
         */
        static var qLI341W: LocalizedStringResource {
            LocalizedStringResource("q%lI 341w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lJ 351w” in table “Texts.xcstrings”.
         */
        static var qLJ351W: LocalizedStringResource {
            LocalizedStringResource("q%lJ 351w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lK 361w” in table “Texts.xcstrings”.
         */
        static var qLK361W: LocalizedStringResource {
            LocalizedStringResource("q%lK 361w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lL 371w” in table “Texts.xcstrings”.
         */
        static var qLL371W: LocalizedStringResource {
            LocalizedStringResource("q%lL 371w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lM 381w” in table “Texts.xcstrings”.
         */
        static var qLM381W: LocalizedStringResource {
            LocalizedStringResource("q%lM 381w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lN 391w” in table “Texts.xcstrings”.
         */
        static var qLN391W: LocalizedStringResource {
            LocalizedStringResource("q%lN 391w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lO 401w” in table “Texts.xcstrings”.
         */
        static var q401W: LocalizedStringResource {
            LocalizedStringResource("q%lO 401w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lP 411w” in table “Texts.xcstrings”.
         */
        static var qLP411W: LocalizedStringResource {
            LocalizedStringResource("q%lP 411w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lQ 421w” in table “Texts.xcstrings”.
         */
        static var qLQ421W: LocalizedStringResource {
            LocalizedStringResource("q%lQ 421w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lR 431w” in table “Texts.xcstrings”.
         */
        static var qLR431W: LocalizedStringResource {
            LocalizedStringResource("q%lR 431w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lS 441w” in table “Texts.xcstrings”.
         */
        static var qLS441W: LocalizedStringResource {
            LocalizedStringResource("q%lS 441w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lT 451w” in table “Texts.xcstrings”.
         */
        static var qLT451W: LocalizedStringResource {
            LocalizedStringResource("q%lT 451w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lU 461w” in table “Texts.xcstrings”.
         */
        static var q461W: LocalizedStringResource {
            LocalizedStringResource("q%lU 461w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lV 471w” in table “Texts.xcstrings”.
         */
        static var qLV471W: LocalizedStringResource {
            LocalizedStringResource("q%lV 471w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lW 481w” in table “Texts.xcstrings”.
         */
        static var qLW481W: LocalizedStringResource {
            LocalizedStringResource("q%lW 481w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lX 491w” in table “Texts.xcstrings”.
         */
        static var q491W: LocalizedStringResource {
            LocalizedStringResource("q%lX 491w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lY 501w” in table “Texts.xcstrings”.
         */
        static var qLY501W: LocalizedStringResource {
            LocalizedStringResource("q%lY 501w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lZ 511w” in table “Texts.xcstrings”.
         */
        static var qLZ511W: LocalizedStringResource {
            LocalizedStringResource("q%lZ 511w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%la 1w” in table “Texts.xcstrings”.
         */
        static var q1W: LocalizedStringResource {
            LocalizedStringResource("q%la 1w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lb 11w” in table “Texts.xcstrings”.
         */
        static var qLb11W: LocalizedStringResource {
            LocalizedStringResource("q%lb 11w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lc 21w” in table “Texts.xcstrings”.
         */
        static var qLc21W: LocalizedStringResource {
            LocalizedStringResource("q%lc 21w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%ld 31w” in table “Texts.xcstrings”.
         */
        static var q31W: LocalizedStringResource {
            LocalizedStringResource("q%ld 31w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%le 41w” in table “Texts.xcstrings”.
         */
        static var q41W: LocalizedStringResource {
            LocalizedStringResource("q%le 41w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lf 51w” in table “Texts.xcstrings”.
         */
        static var q51W: LocalizedStringResource {
            LocalizedStringResource("q%lf 51w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lg 61w” in table “Texts.xcstrings”.
         */
        static var q61W: LocalizedStringResource {
            LocalizedStringResource("q%lg 61w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lh 71w” in table “Texts.xcstrings”.
         */
        static var qLh71W: LocalizedStringResource {
            LocalizedStringResource("q%lh 71w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%li 81w” in table “Texts.xcstrings”.
         */
        static var q81W: LocalizedStringResource {
            LocalizedStringResource("q%li 81w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lj 91w” in table “Texts.xcstrings”.
         */
        static var qLj91W: LocalizedStringResource {
            LocalizedStringResource("q%lj 91w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lk 101w” in table “Texts.xcstrings”.
         */
        static var qLk101W: LocalizedStringResource {
            LocalizedStringResource("q%lk 101w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%ll 111w” in table “Texts.xcstrings”.
         */
        static var qLl111W: LocalizedStringResource {
            LocalizedStringResource("q%ll 111w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%ll@ 522w” in table “Texts.xcstrings”.
         */
        static var qLl522W: LocalizedStringResource {
            LocalizedStringResource("q%ll@ 522w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llA 262w” in table “Texts.xcstrings”.
         */
        static var qLlA262W: LocalizedStringResource {
            LocalizedStringResource("q%llA 262w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llB 272w” in table “Texts.xcstrings”.
         */
        static var qLlB272W: LocalizedStringResource {
            LocalizedStringResource("q%llB 272w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llC 282w” in table “Texts.xcstrings”.
         */
        static var qLlC282W: LocalizedStringResource {
            LocalizedStringResource("q%llC 282w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llD 292w” in table “Texts.xcstrings”.
         */
        static var q292W: LocalizedStringResource {
            LocalizedStringResource("q%llD 292w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llE 302w” in table “Texts.xcstrings”.
         */
        static var qLlE302W: LocalizedStringResource {
            LocalizedStringResource("q%llE 302w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llF 312w” in table “Texts.xcstrings”.
         */
        static var qLlF312W: LocalizedStringResource {
            LocalizedStringResource("q%llF 312w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llG 322w” in table “Texts.xcstrings”.
         */
        static var qLlG322W: LocalizedStringResource {
            LocalizedStringResource("q%llG 322w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llH 332w” in table “Texts.xcstrings”.
         */
        static var qLlH332W: LocalizedStringResource {
            LocalizedStringResource("q%llH 332w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llI 342w” in table “Texts.xcstrings”.
         */
        static var qLlI342W: LocalizedStringResource {
            LocalizedStringResource("q%llI 342w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llJ 352w” in table “Texts.xcstrings”.
         */
        static var qLlJ352W: LocalizedStringResource {
            LocalizedStringResource("q%llJ 352w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llK 362w” in table “Texts.xcstrings”.
         */
        static var qLlK362W: LocalizedStringResource {
            LocalizedStringResource("q%llK 362w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llL 372w” in table “Texts.xcstrings”.
         */
        static var qLlL372W: LocalizedStringResource {
            LocalizedStringResource("q%llL 372w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llM 382w” in table “Texts.xcstrings”.
         */
        static var qLlM382W: LocalizedStringResource {
            LocalizedStringResource("q%llM 382w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llN 392w” in table “Texts.xcstrings”.
         */
        static var qLlN392W: LocalizedStringResource {
            LocalizedStringResource("q%llN 392w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llO 402w” in table “Texts.xcstrings”.
         */
        static var q402W: LocalizedStringResource {
            LocalizedStringResource("q%llO 402w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llP 412w” in table “Texts.xcstrings”.
         */
        static var qLlP412W: LocalizedStringResource {
            LocalizedStringResource("q%llP 412w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llQ 422w” in table “Texts.xcstrings”.
         */
        static var qLlQ422W: LocalizedStringResource {
            LocalizedStringResource("q%llQ 422w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llR 432w” in table “Texts.xcstrings”.
         */
        static var qLlR432W: LocalizedStringResource {
            LocalizedStringResource("q%llR 432w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llS 442w” in table “Texts.xcstrings”.
         */
        static var qLlS442W: LocalizedStringResource {
            LocalizedStringResource("q%llS 442w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llT 452w” in table “Texts.xcstrings”.
         */
        static var qLlT452W: LocalizedStringResource {
            LocalizedStringResource("q%llT 452w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llU 462w” in table “Texts.xcstrings”.
         */
        static var q462W: LocalizedStringResource {
            LocalizedStringResource("q%llU 462w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llV 472w” in table “Texts.xcstrings”.
         */
        static var qLlV472W: LocalizedStringResource {
            LocalizedStringResource("q%llV 472w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llW 482w” in table “Texts.xcstrings”.
         */
        static var qLlW482W: LocalizedStringResource {
            LocalizedStringResource("q%llW 482w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llX 492w” in table “Texts.xcstrings”.
         */
        static var q492W: LocalizedStringResource {
            LocalizedStringResource("q%llX 492w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llY 502w” in table “Texts.xcstrings”.
         */
        static var qLlY502W: LocalizedStringResource {
            LocalizedStringResource("q%llY 502w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llZ 512w” in table “Texts.xcstrings”.
         */
        static var qLlZ512W: LocalizedStringResource {
            LocalizedStringResource("q%llZ 512w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lla 2w” in table “Texts.xcstrings”.
         */
        static var qLla2W: LocalizedStringResource {
            LocalizedStringResource("q%lla 2w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llb 12w” in table “Texts.xcstrings”.
         */
        static var qLlb12W: LocalizedStringResource {
            LocalizedStringResource("q%llb 12w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llc 22w” in table “Texts.xcstrings”.
         */
        static var qLlc22W: LocalizedStringResource {
            LocalizedStringResource("q%llc 22w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lld 32w” in table “Texts.xcstrings”.
         */
        static var q32W: LocalizedStringResource {
            LocalizedStringResource("q%lld 32w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lle 42w” in table “Texts.xcstrings”.
         */
        static var qLle42W: LocalizedStringResource {
            LocalizedStringResource("q%lle 42w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llf 52w” in table “Texts.xcstrings”.
         */
        static var qLlf52W: LocalizedStringResource {
            LocalizedStringResource("q%llf 52w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llg 62w” in table “Texts.xcstrings”.
         */
        static var qLlg62W: LocalizedStringResource {
            LocalizedStringResource("q%llg 62w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llh 72w” in table “Texts.xcstrings”.
         */
        static var qLlh72W: LocalizedStringResource {
            LocalizedStringResource("q%llh 72w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lli 82w” in table “Texts.xcstrings”.
         */
        static var q82W: LocalizedStringResource {
            LocalizedStringResource("q%lli 82w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llj 92w” in table “Texts.xcstrings”.
         */
        static var qLlj92W: LocalizedStringResource {
            LocalizedStringResource("q%llj 92w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llk 102w” in table “Texts.xcstrings”.
         */
        static var qLlk102W: LocalizedStringResource {
            LocalizedStringResource("q%llk 102w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lll 112w” in table “Texts.xcstrings”.
         */
        static var qLll112W: LocalizedStringResource {
            LocalizedStringResource("q%lll 112w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llm 122w” in table “Texts.xcstrings”.
         */
        static var qLlm122W: LocalizedStringResource {
            LocalizedStringResource("q%llm 122w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lln 132w” in table “Texts.xcstrings”.
         */
        static var qLln132W: LocalizedStringResource {
            LocalizedStringResource("q%lln 132w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llo 142w” in table “Texts.xcstrings”.
         */
        static var q142W: LocalizedStringResource {
            LocalizedStringResource("q%llo 142w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llp 152w” in table “Texts.xcstrings”.
         */
        static var qLlp152W: LocalizedStringResource {
            LocalizedStringResource("q%llp 152w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llq 162w” in table “Texts.xcstrings”.
         */
        static var qLlq162W: LocalizedStringResource {
            LocalizedStringResource("q%llq 162w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llr 172w” in table “Texts.xcstrings”.
         */
        static var qLlr172W: LocalizedStringResource {
            LocalizedStringResource("q%llr 172w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lls 182w” in table “Texts.xcstrings”.
         */
        static var qLls182W: LocalizedStringResource {
            LocalizedStringResource("q%lls 182w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llt 192w” in table “Texts.xcstrings”.
         */
        static var qLlt192W: LocalizedStringResource {
            LocalizedStringResource("q%llt 192w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llu 202w” in table “Texts.xcstrings”.
         */
        static var q202W: LocalizedStringResource {
            LocalizedStringResource("q%llu 202w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llv 212w” in table “Texts.xcstrings”.
         */
        static var qLlv212W: LocalizedStringResource {
            LocalizedStringResource("q%llv 212w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llw 222w” in table “Texts.xcstrings”.
         */
        static var qLlw222W: LocalizedStringResource {
            LocalizedStringResource("q%llw 222w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llx 232w” in table “Texts.xcstrings”.
         */
        static var q232W: LocalizedStringResource {
            LocalizedStringResource("q%llx 232w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lly 242w” in table “Texts.xcstrings”.
         */
        static var qLly242W: LocalizedStringResource {
            LocalizedStringResource("q%lly 242w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%llz 252w” in table “Texts.xcstrings”.
         */
        static var qLlz252W: LocalizedStringResource {
            LocalizedStringResource("q%llz 252w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lm 121w” in table “Texts.xcstrings”.
         */
        static var qLm121W: LocalizedStringResource {
            LocalizedStringResource("q%lm 121w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%ln 131w” in table “Texts.xcstrings”.
         */
        static var qLn131W: LocalizedStringResource {
            LocalizedStringResource("q%ln 131w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lo 141w” in table “Texts.xcstrings”.
         */
        static var q141W: LocalizedStringResource {
            LocalizedStringResource("q%lo 141w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lp 151w” in table “Texts.xcstrings”.
         */
        static var qLp151W: LocalizedStringResource {
            LocalizedStringResource("q%lp 151w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lq 161w” in table “Texts.xcstrings”.
         */
        static var qLq161W: LocalizedStringResource {
            LocalizedStringResource("q%lq 161w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lr 171w” in table “Texts.xcstrings”.
         */
        static var qLr171W: LocalizedStringResource {
            LocalizedStringResource("q%lr 171w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%ls 181w” in table “Texts.xcstrings”.
         */
        static var qLs181W: LocalizedStringResource {
            LocalizedStringResource("q%ls 181w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lt 191w” in table “Texts.xcstrings”.
         */
        static var qLt191W: LocalizedStringResource {
            LocalizedStringResource("q%lt 191w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lu 201w” in table “Texts.xcstrings”.
         */
        static var q201W: LocalizedStringResource {
            LocalizedStringResource("q%lu 201w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lv 211w” in table “Texts.xcstrings”.
         */
        static var qLv211W: LocalizedStringResource {
            LocalizedStringResource("q%lv 211w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lw 221w” in table “Texts.xcstrings”.
         */
        static var qLw221W: LocalizedStringResource {
            LocalizedStringResource("q%lw 221w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lx 231w” in table “Texts.xcstrings”.
         */
        static var q231W: LocalizedStringResource {
            LocalizedStringResource("q%lx 231w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%ly 241w” in table “Texts.xcstrings”.
         */
        static var qLy241W: LocalizedStringResource {
            LocalizedStringResource("q%ly 241w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%lz 251w” in table “Texts.xcstrings”.
         */
        static var qLz251W: LocalizedStringResource {
            LocalizedStringResource("q%lz 251w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%m 120w” in table “Texts.xcstrings”.
         */
        static var qM120W: LocalizedStringResource {
            LocalizedStringResource("q%m 120w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%n 130w” in table “Texts.xcstrings”.
         */
        static var qN130W: LocalizedStringResource {
            LocalizedStringResource("q%n 130w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%o 140w” in table “Texts.xcstrings”.
         */
        static var q140W: LocalizedStringResource {
            LocalizedStringResource("q%o 140w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%p 150w” in table “Texts.xcstrings”.
         */
        static var q150W: LocalizedStringResource {
            LocalizedStringResource("q%p 150w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%q 160w” in table “Texts.xcstrings”.
         */
        static var qQ160W: LocalizedStringResource {
            LocalizedStringResource("q%q 160w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%q@ 525w” in table “Texts.xcstrings”.
         */
        static var qQ525W: LocalizedStringResource {
            LocalizedStringResource("q%q@ 525w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qA 265w” in table “Texts.xcstrings”.
         */
        static var qQA265W: LocalizedStringResource {
            LocalizedStringResource("q%qA 265w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qB 275w” in table “Texts.xcstrings”.
         */
        static var qQB275W: LocalizedStringResource {
            LocalizedStringResource("q%qB 275w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qC 285w” in table “Texts.xcstrings”.
         */
        static var qQC285W: LocalizedStringResource {
            LocalizedStringResource("q%qC 285w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qD 295w” in table “Texts.xcstrings”.
         */
        static var q295W: LocalizedStringResource {
            LocalizedStringResource("q%qD 295w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qE 305w” in table “Texts.xcstrings”.
         */
        static var qQE305W: LocalizedStringResource {
            LocalizedStringResource("q%qE 305w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qF 315w” in table “Texts.xcstrings”.
         */
        static var qQF315W: LocalizedStringResource {
            LocalizedStringResource("q%qF 315w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qG 325w” in table “Texts.xcstrings”.
         */
        static var qQG325W: LocalizedStringResource {
            LocalizedStringResource("q%qG 325w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qH 335w” in table “Texts.xcstrings”.
         */
        static var qQH335W: LocalizedStringResource {
            LocalizedStringResource("q%qH 335w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qI 345w” in table “Texts.xcstrings”.
         */
        static var qQI345W: LocalizedStringResource {
            LocalizedStringResource("q%qI 345w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qJ 355w” in table “Texts.xcstrings”.
         */
        static var qQJ355W: LocalizedStringResource {
            LocalizedStringResource("q%qJ 355w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qK 365w” in table “Texts.xcstrings”.
         */
        static var qQK365W: LocalizedStringResource {
            LocalizedStringResource("q%qK 365w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qL 375w” in table “Texts.xcstrings”.
         */
        static var qQL375W: LocalizedStringResource {
            LocalizedStringResource("q%qL 375w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qM 385w” in table “Texts.xcstrings”.
         */
        static var qQM385W: LocalizedStringResource {
            LocalizedStringResource("q%qM 385w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qN 395w” in table “Texts.xcstrings”.
         */
        static var qQN395W: LocalizedStringResource {
            LocalizedStringResource("q%qN 395w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qO 405w” in table “Texts.xcstrings”.
         */
        static var q405W: LocalizedStringResource {
            LocalizedStringResource("q%qO 405w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qP 415w” in table “Texts.xcstrings”.
         */
        static var qQP415W: LocalizedStringResource {
            LocalizedStringResource("q%qP 415w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qQ 425w” in table “Texts.xcstrings”.
         */
        static var qQQ425W: LocalizedStringResource {
            LocalizedStringResource("q%qQ 425w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qR 435w” in table “Texts.xcstrings”.
         */
        static var qQR435W: LocalizedStringResource {
            LocalizedStringResource("q%qR 435w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qS 445w” in table “Texts.xcstrings”.
         */
        static var qQS445W: LocalizedStringResource {
            LocalizedStringResource("q%qS 445w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qT 455w” in table “Texts.xcstrings”.
         */
        static var qQT455W: LocalizedStringResource {
            LocalizedStringResource("q%qT 455w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qU 465w” in table “Texts.xcstrings”.
         */
        static var q465W: LocalizedStringResource {
            LocalizedStringResource("q%qU 465w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qV 475w” in table “Texts.xcstrings”.
         */
        static var qQV475W: LocalizedStringResource {
            LocalizedStringResource("q%qV 475w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qW 485w” in table “Texts.xcstrings”.
         */
        static var qQW485W: LocalizedStringResource {
            LocalizedStringResource("q%qW 485w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qX 495w” in table “Texts.xcstrings”.
         */
        static var q495W: LocalizedStringResource {
            LocalizedStringResource("q%qX 495w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qY 505w” in table “Texts.xcstrings”.
         */
        static var qQY505W: LocalizedStringResource {
            LocalizedStringResource("q%qY 505w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qZ 515w” in table “Texts.xcstrings”.
         */
        static var qQZ515W: LocalizedStringResource {
            LocalizedStringResource("q%qZ 515w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qa 5w” in table “Texts.xcstrings”.
         */
        static var qQa5W: LocalizedStringResource {
            LocalizedStringResource("q%qa 5w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qb 15w” in table “Texts.xcstrings”.
         */
        static var qQb15W: LocalizedStringResource {
            LocalizedStringResource("q%qb 15w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qc 25w” in table “Texts.xcstrings”.
         */
        static var qQc25W: LocalizedStringResource {
            LocalizedStringResource("q%qc 25w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qd 35w” in table “Texts.xcstrings”.
         */
        static var q35W: LocalizedStringResource {
            LocalizedStringResource("q%qd 35w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qe 45w” in table “Texts.xcstrings”.
         */
        static var qQe45W: LocalizedStringResource {
            LocalizedStringResource("q%qe 45w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qf 55w” in table “Texts.xcstrings”.
         */
        static var qQf55W: LocalizedStringResource {
            LocalizedStringResource("q%qf 55w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qg 65w” in table “Texts.xcstrings”.
         */
        static var qQg65W: LocalizedStringResource {
            LocalizedStringResource("q%qg 65w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qh 75w” in table “Texts.xcstrings”.
         */
        static var qQh75W: LocalizedStringResource {
            LocalizedStringResource("q%qh 75w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qi 85w” in table “Texts.xcstrings”.
         */
        static var q85W: LocalizedStringResource {
            LocalizedStringResource("q%qi 85w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qj 95w” in table “Texts.xcstrings”.
         */
        static var qQj95W: LocalizedStringResource {
            LocalizedStringResource("q%qj 95w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qk 105w” in table “Texts.xcstrings”.
         */
        static var qQk105W: LocalizedStringResource {
            LocalizedStringResource("q%qk 105w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%ql 115w” in table “Texts.xcstrings”.
         */
        static var qQl115W: LocalizedStringResource {
            LocalizedStringResource("q%ql 115w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qm 125w” in table “Texts.xcstrings”.
         */
        static var qQm125W: LocalizedStringResource {
            LocalizedStringResource("q%qm 125w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qn 135w” in table “Texts.xcstrings”.
         */
        static var qQn135W: LocalizedStringResource {
            LocalizedStringResource("q%qn 135w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qo 145w” in table “Texts.xcstrings”.
         */
        static var q145W: LocalizedStringResource {
            LocalizedStringResource("q%qo 145w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qp 155w” in table “Texts.xcstrings”.
         */
        static var qQp155W: LocalizedStringResource {
            LocalizedStringResource("q%qp 155w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qq 165w” in table “Texts.xcstrings”.
         */
        static var qQq165W: LocalizedStringResource {
            LocalizedStringResource("q%qq 165w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qr 175w” in table “Texts.xcstrings”.
         */
        static var qQr175W: LocalizedStringResource {
            LocalizedStringResource("q%qr 175w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qs 185w” in table “Texts.xcstrings”.
         */
        static var qQs185W: LocalizedStringResource {
            LocalizedStringResource("q%qs 185w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qt 195w” in table “Texts.xcstrings”.
         */
        static var qQt195W: LocalizedStringResource {
            LocalizedStringResource("q%qt 195w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qu 205w” in table “Texts.xcstrings”.
         */
        static var q205W: LocalizedStringResource {
            LocalizedStringResource("q%qu 205w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qv 215w” in table “Texts.xcstrings”.
         */
        static var qQv215W: LocalizedStringResource {
            LocalizedStringResource("q%qv 215w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qw 225w” in table “Texts.xcstrings”.
         */
        static var qQw225W: LocalizedStringResource {
            LocalizedStringResource("q%qw 225w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qx 235w” in table “Texts.xcstrings”.
         */
        static var q235W: LocalizedStringResource {
            LocalizedStringResource("q%qx 235w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qy 245w” in table “Texts.xcstrings”.
         */
        static var qQy245W: LocalizedStringResource {
            LocalizedStringResource("q%qy 245w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%qz 255w” in table “Texts.xcstrings”.
         */
        static var qQz255W: LocalizedStringResource {
            LocalizedStringResource("q%qz 255w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%r 170w” in table “Texts.xcstrings”.
         */
        static var qR170W: LocalizedStringResource {
            LocalizedStringResource("q%r 170w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%s 180w” in table “Texts.xcstrings”.
         */
        static var q180W: LocalizedStringResource {
            LocalizedStringResource("q%s 180w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%t 190w” in table “Texts.xcstrings”.
         */
        static var qT190W: LocalizedStringResource {
            LocalizedStringResource("q%t 190w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%t@ 527w” in table “Texts.xcstrings”.
         */
        static var qT527W: LocalizedStringResource {
            LocalizedStringResource("q%t@ 527w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tA 267w” in table “Texts.xcstrings”.
         */
        static var qTA267W: LocalizedStringResource {
            LocalizedStringResource("q%tA 267w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tB 277w” in table “Texts.xcstrings”.
         */
        static var qTB277W: LocalizedStringResource {
            LocalizedStringResource("q%tB 277w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tC 287w” in table “Texts.xcstrings”.
         */
        static var qTC287W: LocalizedStringResource {
            LocalizedStringResource("q%tC 287w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tD 297w” in table “Texts.xcstrings”.
         */
        static var q297W: LocalizedStringResource {
            LocalizedStringResource("q%tD 297w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tE 307w” in table “Texts.xcstrings”.
         */
        static var qTE307W: LocalizedStringResource {
            LocalizedStringResource("q%tE 307w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tF 317w” in table “Texts.xcstrings”.
         */
        static var qTF317W: LocalizedStringResource {
            LocalizedStringResource("q%tF 317w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tG 327w” in table “Texts.xcstrings”.
         */
        static var qTG327W: LocalizedStringResource {
            LocalizedStringResource("q%tG 327w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tH 337w” in table “Texts.xcstrings”.
         */
        static var qTH337W: LocalizedStringResource {
            LocalizedStringResource("q%tH 337w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tI 347w” in table “Texts.xcstrings”.
         */
        static var qTI347W: LocalizedStringResource {
            LocalizedStringResource("q%tI 347w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tJ 357w” in table “Texts.xcstrings”.
         */
        static var qTJ357W: LocalizedStringResource {
            LocalizedStringResource("q%tJ 357w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tK 367w” in table “Texts.xcstrings”.
         */
        static var qTK367W: LocalizedStringResource {
            LocalizedStringResource("q%tK 367w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tL 377w” in table “Texts.xcstrings”.
         */
        static var qTL377W: LocalizedStringResource {
            LocalizedStringResource("q%tL 377w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tM 387w” in table “Texts.xcstrings”.
         */
        static var qTM387W: LocalizedStringResource {
            LocalizedStringResource("q%tM 387w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tN 397w” in table “Texts.xcstrings”.
         */
        static var qTN397W: LocalizedStringResource {
            LocalizedStringResource("q%tN 397w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tO 407w” in table “Texts.xcstrings”.
         */
        static var q407W: LocalizedStringResource {
            LocalizedStringResource("q%tO 407w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tP 417w” in table “Texts.xcstrings”.
         */
        static var qTP417W: LocalizedStringResource {
            LocalizedStringResource("q%tP 417w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tQ 427w” in table “Texts.xcstrings”.
         */
        static var qTQ427W: LocalizedStringResource {
            LocalizedStringResource("q%tQ 427w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tR 437w” in table “Texts.xcstrings”.
         */
        static var qTR437W: LocalizedStringResource {
            LocalizedStringResource("q%tR 437w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tS 447w” in table “Texts.xcstrings”.
         */
        static var qTS447W: LocalizedStringResource {
            LocalizedStringResource("q%tS 447w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tT 457w” in table “Texts.xcstrings”.
         */
        static var qTT457W: LocalizedStringResource {
            LocalizedStringResource("q%tT 457w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tU 467w” in table “Texts.xcstrings”.
         */
        static var q467W: LocalizedStringResource {
            LocalizedStringResource("q%tU 467w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tV 477w” in table “Texts.xcstrings”.
         */
        static var qTV477W: LocalizedStringResource {
            LocalizedStringResource("q%tV 477w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tW 487w” in table “Texts.xcstrings”.
         */
        static var qTW487W: LocalizedStringResource {
            LocalizedStringResource("q%tW 487w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tX 497w” in table “Texts.xcstrings”.
         */
        static var q497W: LocalizedStringResource {
            LocalizedStringResource("q%tX 497w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tY 507w” in table “Texts.xcstrings”.
         */
        static var qTY507W: LocalizedStringResource {
            LocalizedStringResource("q%tY 507w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tZ 517w” in table “Texts.xcstrings”.
         */
        static var qTZ517W: LocalizedStringResource {
            LocalizedStringResource("q%tZ 517w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%ta 7w” in table “Texts.xcstrings”.
         */
        static var qTa7W: LocalizedStringResource {
            LocalizedStringResource("q%ta 7w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tb 17w” in table “Texts.xcstrings”.
         */
        static var qTb17W: LocalizedStringResource {
            LocalizedStringResource("q%tb 17w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tc 27w” in table “Texts.xcstrings”.
         */
        static var qTc27W: LocalizedStringResource {
            LocalizedStringResource("q%tc 27w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%td 37w” in table “Texts.xcstrings”.
         */
        static var q37W: LocalizedStringResource {
            LocalizedStringResource("q%td 37w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%te 47w” in table “Texts.xcstrings”.
         */
        static var qTe47W: LocalizedStringResource {
            LocalizedStringResource("q%te 47w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tf 57w” in table “Texts.xcstrings”.
         */
        static var qTf57W: LocalizedStringResource {
            LocalizedStringResource("q%tf 57w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tg 67w” in table “Texts.xcstrings”.
         */
        static var qTg67W: LocalizedStringResource {
            LocalizedStringResource("q%tg 67w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%th 77w” in table “Texts.xcstrings”.
         */
        static var qTh77W: LocalizedStringResource {
            LocalizedStringResource("q%th 77w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%ti 87w” in table “Texts.xcstrings”.
         */
        static var q87W: LocalizedStringResource {
            LocalizedStringResource("q%ti 87w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tj 97w” in table “Texts.xcstrings”.
         */
        static var qTj97W: LocalizedStringResource {
            LocalizedStringResource("q%tj 97w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tk 107w” in table “Texts.xcstrings”.
         */
        static var qTk107W: LocalizedStringResource {
            LocalizedStringResource("q%tk 107w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tl 117w” in table “Texts.xcstrings”.
         */
        static var qTl117W: LocalizedStringResource {
            LocalizedStringResource("q%tl 117w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tm 127w” in table “Texts.xcstrings”.
         */
        static var qTm127W: LocalizedStringResource {
            LocalizedStringResource("q%tm 127w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tn 137w” in table “Texts.xcstrings”.
         */
        static var qTn137W: LocalizedStringResource {
            LocalizedStringResource("q%tn 137w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%to 147w” in table “Texts.xcstrings”.
         */
        static var q147W: LocalizedStringResource {
            LocalizedStringResource("q%to 147w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tp 157w” in table “Texts.xcstrings”.
         */
        static var qTp157W: LocalizedStringResource {
            LocalizedStringResource("q%tp 157w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tq 167w” in table “Texts.xcstrings”.
         */
        static var qTq167W: LocalizedStringResource {
            LocalizedStringResource("q%tq 167w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tr 177w” in table “Texts.xcstrings”.
         */
        static var qTr177W: LocalizedStringResource {
            LocalizedStringResource("q%tr 177w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%ts 187w” in table “Texts.xcstrings”.
         */
        static var qTs187W: LocalizedStringResource {
            LocalizedStringResource("q%ts 187w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tt 197w” in table “Texts.xcstrings”.
         */
        static var qTt197W: LocalizedStringResource {
            LocalizedStringResource("q%tt 197w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tu 207w” in table “Texts.xcstrings”.
         */
        static var q207W: LocalizedStringResource {
            LocalizedStringResource("q%tu 207w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tv 217w” in table “Texts.xcstrings”.
         */
        static var qTv217W: LocalizedStringResource {
            LocalizedStringResource("q%tv 217w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tw 227w” in table “Texts.xcstrings”.
         */
        static var qTw227W: LocalizedStringResource {
            LocalizedStringResource("q%tw 227w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tx 237w” in table “Texts.xcstrings”.
         */
        static var q237W: LocalizedStringResource {
            LocalizedStringResource("q%tx 237w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%ty 247w” in table “Texts.xcstrings”.
         */
        static var qTy247W: LocalizedStringResource {
            LocalizedStringResource("q%ty 247w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%tz 257w” in table “Texts.xcstrings”.
         */
        static var qTz257W: LocalizedStringResource {
            LocalizedStringResource("q%tz 257w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%u 200w” in table “Texts.xcstrings”.
         */
        static var q200W: LocalizedStringResource {
            LocalizedStringResource("q%u 200w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%v 210w” in table “Texts.xcstrings”.
         */
        static var qV210W: LocalizedStringResource {
            LocalizedStringResource("q%v 210w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%w 220w” in table “Texts.xcstrings”.
         */
        static var qW220W: LocalizedStringResource {
            LocalizedStringResource("q%w 220w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%x 230w” in table “Texts.xcstrings”.
         */
        static var q230W: LocalizedStringResource {
            LocalizedStringResource("q%x 230w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%y 240w” in table “Texts.xcstrings”.
         */
        static var qY240W: LocalizedStringResource {
            LocalizedStringResource("q%y 240w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%z 250w” in table “Texts.xcstrings”.
         */
        static var qZ250W: LocalizedStringResource {
            LocalizedStringResource("q%z 250w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%z@ 526w” in table “Texts.xcstrings”.
         */
        static var qZ526W: LocalizedStringResource {
            LocalizedStringResource("q%z@ 526w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zA 266w” in table “Texts.xcstrings”.
         */
        static var qZA266W: LocalizedStringResource {
            LocalizedStringResource("q%zA 266w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zB 276w” in table “Texts.xcstrings”.
         */
        static var qZB276W: LocalizedStringResource {
            LocalizedStringResource("q%zB 276w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zC 286w” in table “Texts.xcstrings”.
         */
        static var qZC286W: LocalizedStringResource {
            LocalizedStringResource("q%zC 286w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zD 296w” in table “Texts.xcstrings”.
         */
        static var q296W: LocalizedStringResource {
            LocalizedStringResource("q%zD 296w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zE 306w” in table “Texts.xcstrings”.
         */
        static var qZE306W: LocalizedStringResource {
            LocalizedStringResource("q%zE 306w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zF 316w” in table “Texts.xcstrings”.
         */
        static var qZF316W: LocalizedStringResource {
            LocalizedStringResource("q%zF 316w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zG 326w” in table “Texts.xcstrings”.
         */
        static var qZG326W: LocalizedStringResource {
            LocalizedStringResource("q%zG 326w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zH 336w” in table “Texts.xcstrings”.
         */
        static var qZH336W: LocalizedStringResource {
            LocalizedStringResource("q%zH 336w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zI 346w” in table “Texts.xcstrings”.
         */
        static var qZI346W: LocalizedStringResource {
            LocalizedStringResource("q%zI 346w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zJ 356w” in table “Texts.xcstrings”.
         */
        static var qZJ356W: LocalizedStringResource {
            LocalizedStringResource("q%zJ 356w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zK 366w” in table “Texts.xcstrings”.
         */
        static var qZK366W: LocalizedStringResource {
            LocalizedStringResource("q%zK 366w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zL 376w” in table “Texts.xcstrings”.
         */
        static var qZL376W: LocalizedStringResource {
            LocalizedStringResource("q%zL 376w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zM 386w” in table “Texts.xcstrings”.
         */
        static var qZM386W: LocalizedStringResource {
            LocalizedStringResource("q%zM 386w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zN 396w” in table “Texts.xcstrings”.
         */
        static var qZN396W: LocalizedStringResource {
            LocalizedStringResource("q%zN 396w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zO 406w” in table “Texts.xcstrings”.
         */
        static var q406W: LocalizedStringResource {
            LocalizedStringResource("q%zO 406w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zP 416w” in table “Texts.xcstrings”.
         */
        static var qZP416W: LocalizedStringResource {
            LocalizedStringResource("q%zP 416w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zQ 426w” in table “Texts.xcstrings”.
         */
        static var qZQ426W: LocalizedStringResource {
            LocalizedStringResource("q%zQ 426w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zR 436w” in table “Texts.xcstrings”.
         */
        static var qZR436W: LocalizedStringResource {
            LocalizedStringResource("q%zR 436w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zS 446w” in table “Texts.xcstrings”.
         */
        static var qZS446W: LocalizedStringResource {
            LocalizedStringResource("q%zS 446w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zT 456w” in table “Texts.xcstrings”.
         */
        static var qZT456W: LocalizedStringResource {
            LocalizedStringResource("q%zT 456w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zU 466w” in table “Texts.xcstrings”.
         */
        static var q466W: LocalizedStringResource {
            LocalizedStringResource("q%zU 466w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zV 476w” in table “Texts.xcstrings”.
         */
        static var qZV476W: LocalizedStringResource {
            LocalizedStringResource("q%zV 476w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zW 486w” in table “Texts.xcstrings”.
         */
        static var qZW486W: LocalizedStringResource {
            LocalizedStringResource("q%zW 486w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zX 496w” in table “Texts.xcstrings”.
         */
        static var q496W: LocalizedStringResource {
            LocalizedStringResource("q%zX 496w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zY 506w” in table “Texts.xcstrings”.
         */
        static var qZY506W: LocalizedStringResource {
            LocalizedStringResource("q%zY 506w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zZ 516w” in table “Texts.xcstrings”.
         */
        static var qZZ516W: LocalizedStringResource {
            LocalizedStringResource("q%zZ 516w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%za 6w” in table “Texts.xcstrings”.
         */
        static var qZa6W: LocalizedStringResource {
            LocalizedStringResource("q%za 6w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zb 16w” in table “Texts.xcstrings”.
         */
        static var qZb16W: LocalizedStringResource {
            LocalizedStringResource("q%zb 16w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zc 26w” in table “Texts.xcstrings”.
         */
        static var qZc26W: LocalizedStringResource {
            LocalizedStringResource("q%zc 26w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zd 36w” in table “Texts.xcstrings”.
         */
        static var q36W: LocalizedStringResource {
            LocalizedStringResource("q%zd 36w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%ze 46w” in table “Texts.xcstrings”.
         */
        static var qZe46W: LocalizedStringResource {
            LocalizedStringResource("q%ze 46w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zf 56w” in table “Texts.xcstrings”.
         */
        static var qZf56W: LocalizedStringResource {
            LocalizedStringResource("q%zf 56w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zg 66w” in table “Texts.xcstrings”.
         */
        static var qZg66W: LocalizedStringResource {
            LocalizedStringResource("q%zg 66w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zh 76w” in table “Texts.xcstrings”.
         */
        static var qZh76W: LocalizedStringResource {
            LocalizedStringResource("q%zh 76w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zi 86w” in table “Texts.xcstrings”.
         */
        static var q86W: LocalizedStringResource {
            LocalizedStringResource("q%zi 86w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zj 96w” in table “Texts.xcstrings”.
         */
        static var qZj96W: LocalizedStringResource {
            LocalizedStringResource("q%zj 96w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zk 106w” in table “Texts.xcstrings”.
         */
        static var qZk106W: LocalizedStringResource {
            LocalizedStringResource("q%zk 106w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zl 116w” in table “Texts.xcstrings”.
         */
        static var qZl116W: LocalizedStringResource {
            LocalizedStringResource("q%zl 116w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zm 126w” in table “Texts.xcstrings”.
         */
        static var qZm126W: LocalizedStringResource {
            LocalizedStringResource("q%zm 126w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zn 136w” in table “Texts.xcstrings”.
         */
        static var qZn136W: LocalizedStringResource {
            LocalizedStringResource("q%zn 136w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zo 146w” in table “Texts.xcstrings”.
         */
        static var q146W: LocalizedStringResource {
            LocalizedStringResource("q%zo 146w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zp 156w” in table “Texts.xcstrings”.
         */
        static var qZp156W: LocalizedStringResource {
            LocalizedStringResource("q%zp 156w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zq 166w” in table “Texts.xcstrings”.
         */
        static var qZq166W: LocalizedStringResource {
            LocalizedStringResource("q%zq 166w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zr 176w” in table “Texts.xcstrings”.
         */
        static var qZr176W: LocalizedStringResource {
            LocalizedStringResource("q%zr 176w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zs 186w” in table “Texts.xcstrings”.
         */
        static var qZs186W: LocalizedStringResource {
            LocalizedStringResource("q%zs 186w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zt 196w” in table “Texts.xcstrings”.
         */
        static var qZt196W: LocalizedStringResource {
            LocalizedStringResource("q%zt 196w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zu 206w” in table “Texts.xcstrings”.
         */
        static var q206W: LocalizedStringResource {
            LocalizedStringResource("q%zu 206w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zv 216w” in table “Texts.xcstrings”.
         */
        static var qZv216W: LocalizedStringResource {
            LocalizedStringResource("q%zv 216w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zw 226w” in table “Texts.xcstrings”.
         */
        static var qZw226W: LocalizedStringResource {
            LocalizedStringResource("q%zw 226w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zx 236w” in table “Texts.xcstrings”.
         */
        static var q236W: LocalizedStringResource {
            LocalizedStringResource("q%zx 236w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zy 246w” in table “Texts.xcstrings”.
         */
        static var qZy246W: LocalizedStringResource {
            LocalizedStringResource("q%zy 246w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “q%zz 256w” in table “Texts.xcstrings”.
         */
        static var qZz256W: LocalizedStringResource {
            LocalizedStringResource("q%zz 256w", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “vn1 keyfr” in table “Texts.xcstrings”.
         */
        static func vn1Keyfr(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("vn1 keyfr", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “vn10 order” in table “Texts.xcstrings”.
         */
        static func vn10Order(b: String, c: Int) -> LocalizedStringResource {
            LocalizedStringResource("vn10 order", defaultValue: "\(b)\(c, specifier: "%lld")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “vn11 plural” in table “Texts.xcstrings”.
         */
        static func vn11Plural(_ arg1: Int) -> LocalizedStringResource {
            LocalizedStringResource("vn11 plural", defaultValue: "\(arg1, specifier: "%lld")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “vn12 plural2” in table “Texts.xcstrings”.
         */
        static func vn12Plural2(_ arg1: Int, _ arg2: String) -> LocalizedStringResource {
            LocalizedStringResource("vn12 plural2", defaultValue: "\(arg1, specifier: "%lld")\(arg2)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “vn14 pluralnone” in table “Texts.xcstrings”.
         */
        static var vn14Pluralnone: LocalizedStringResource {
            LocalizedStringResource("vn14 pluralnone", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “vn15 device” in table “Texts.xcstrings”.
         */
        static func vn15Device(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("vn15 device", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “vn16 deviceplural” in table “Texts.xcstrings”.
         */
        static func vn16Deviceplural(_ arg1: Int) -> LocalizedStringResource {
            LocalizedStringResource("vn16 deviceplural", defaultValue: "\(arg1, specifier: "%lld")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “vn17 subst” in table “Texts.xcstrings”.
         */
        static func vn17Subst(files: Int, dirs: Int32) -> LocalizedStringResource {
            LocalizedStringResource("vn17 subst", defaultValue: "\(files, specifier: "%lld")\(dirs, specifier: "%d")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “vn18 subst2” in table “Texts.xcstrings”.
         */
        static func vn18Subst2(_ arg1: String, files: Int) -> LocalizedStringResource {
            LocalizedStringResource("vn18 subst2", defaultValue: "\(arg1)\(files, specifier: "%lld")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “vn19 subst3” in table “Texts.xcstrings”.
         */
        static func vn19Subst3(files: Int) -> LocalizedStringResource {
            LocalizedStringResource("vn19 subst3", defaultValue: "\(files, specifier: "%lld")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “vn2 keyenfr” in table “Texts.xcstrings”.
         */
        static func vn2Keyenfr(_ arg1: String, _ arg2: String) -> LocalizedStringResource {
            LocalizedStringResource("vn2 keyenfr", defaultValue: "\(arg1)\(arg2)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “vn21 strset” in table “Texts.xcstrings”.
         */
        static var vn21Strset: LocalizedStringResource {
            LocalizedStringResource("vn21 strset", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “vn22 state_new” in table “Texts.xcstrings”.
         */
        static func vn22StateNew(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("vn22 state_new", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “vn23 needs” in table “Texts.xcstrings”.
         */
        static func vn23Needs(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("vn23 needs", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “vn26 should” in table “Texts.xcstrings”.
         */
        static var vn26Should: LocalizedStringResource {
            LocalizedStringResource("vn26 should", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “vn28 gen2” in table “Texts.xcstrings”.
         */
        static var vn28Gen2: LocalizedStringResource {
            LocalizedStringResource("vn28 gen2", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “vn3 keyenfr2” in table “Texts.xcstrings”.
         */
        static func vn3Keyenfr2(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("vn3 keyenfr2", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “vn4 keyconflict” in table “Texts.xcstrings”.
         */
        static func vn4Keyconflict(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("vn4 keyconflict", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “vn5 skip” in table “Texts.xcstrings”.
         */
        static func vn5Skip(_ arg1: String, _ arg2: String) -> LocalizedStringResource {
            LocalizedStringResource("vn5 skip", defaultValue: "\(arg1)\(arg2)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “vn6 skip2” in table “Texts.xcstrings”.
         */
        static func vn6Skip2(_ arg1: Int, _ arg2: String) -> LocalizedStringResource {
            LocalizedStringResource("vn6 skip2", defaultValue: "\(arg1, specifier: "%lld")\(arg2)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “vn7 namesdiffer” in table “Texts.xcstrings”.
         */
        static func vn7Namesdiffer(a: String) -> LocalizedStringResource {
            LocalizedStringResource("vn7 namesdiffer", defaultValue: "\(a)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “vn8 nameone” in table “Texts.xcstrings”.
         */
        static func vn8Nameone(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("vn8 nameone", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “vn9 nameone2” in table “Texts.xcstrings”.
         */
        static func vn9Nameone2(b: String) -> LocalizedStringResource {
            LocalizedStringResource("vn9 nameone2", defaultValue: "\(b)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “w %#@z@” in table “Texts.xcstrings”.
         */
        static var w1$Z: LocalizedStringResource {
            LocalizedStringResource("w %#@z@", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x %#@@ y” in table “Texts.xcstrings”.
         */
        static var xY: LocalizedStringResource {
            LocalizedStringResource("x %#@@ y", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x %#@a b@ y” in table “Texts.xcstrings”.
         */
        static var x1$ABY: LocalizedStringResource {
            LocalizedStringResource("x %#@a b@ y", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x%lldpx” in table “Texts.xcstrings”.
         */
        static var xPx: LocalizedStringResource {
            LocalizedStringResource("x%lldpx", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x1n18 c1” in table “Texts.xcstrings”.
         */
        static func x1N18C1(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("x1n18 c1", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x1n19 c2” in table “Texts.xcstrings”.
         */
        static func x1N19C2(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("x1n19 c2", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x1n21 c4” in table “Texts.xcstrings”.
         */
        static func x1N21C4(_ arg1: String, _ arg2: Int) -> LocalizedStringResource {
            LocalizedStringResource("x1n21 c4", defaultValue: "\(arg1)\(arg2, specifier: "%lld")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x1n22 c5” in table “Texts.xcstrings”.
         */
        static func x1N22C5(x: String) -> LocalizedStringResource {
            LocalizedStringResource("x1n22 c5", defaultValue: "\(x)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x1n26 p1” in table “Texts.xcstrings”.
         */
        static func x1N26P1(n: Int) -> LocalizedStringResource {
            LocalizedStringResource("x1n26 p1", defaultValue: "\(n, specifier: "%lld")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x1n29 p4” in table “Texts.xcstrings”.
         */
        static func x1N29P4(_ arg1: Int32) -> LocalizedStringResource {
            LocalizedStringResource("x1n29 p4", defaultValue: "\(arg1, specifier: "%d")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x1n30 p5” in table “Texts.xcstrings”.
         */
        static func x1N30P5(_ arg1: Float) -> LocalizedStringResource {
            LocalizedStringResource("x1n30 p5", defaultValue: "\(arg1, specifier: "%.1f")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x1n31 f1” in table “Texts.xcstrings”.
         */
        static func x1N31F1(_ arg1: Int32) -> LocalizedStringResource {
            LocalizedStringResource("x1n31 f1", defaultValue: "\(arg1, specifier: "%5d")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x1n33 f3” in table “Texts.xcstrings”.
         */
        static func x1N33F3(_ arg1: Int32) -> LocalizedStringResource {
            LocalizedStringResource("x1n33 f3", defaultValue: "\(arg1, specifier: "%5d")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x1n34 f4” in table “Texts.xcstrings”.
         */
        static func x1N34F4(_ arg1: Int32) -> LocalizedStringResource {
            LocalizedStringResource("x1n34 f4", defaultValue: "\(arg1, specifier: "%5d")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x1n35 u1” in table “Texts.xcstrings”.
         */
        static func x1N35U1(a: Int, b: Int) -> LocalizedStringResource {
            LocalizedStringResource("x1n35 u1", defaultValue: "\(a, specifier: "%lld")\(b, specifier: "%lld")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x1n36 u2” in table “Texts.xcstrings”.
         */
        static func x1N36U2(b: Int32, a: Int) -> LocalizedStringResource {
            LocalizedStringResource("x1n36 u2", defaultValue: "\(b, specifier: "%d")\(a, specifier: "%lld")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x1n37 u3” in table “Texts.xcstrings”.
         */
        static func x1N37U3(a: Int, _ arg2: String) -> LocalizedStringResource {
            LocalizedStringResource("x1n37 u3", defaultValue: "\(a, specifier: "%lld")\(arg2)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x1n39 u5” in table “Texts.xcstrings”.
         */
        static func x1N39U5(_ arg1: String, a: Int) -> LocalizedStringResource {
            LocalizedStringResource("x1n39 u5", defaultValue: "\(arg1)\(a, specifier: "%lld")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x1n40 u6” in table “Texts.xcstrings”.
         */
        static func x1N40U6(a: Int, _ arg2: String) -> LocalizedStringResource {
            LocalizedStringResource("x1n40 u6", defaultValue: "\(a, specifier: "%lld")\(arg2)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x1n41 u7” in table “Texts.xcstrings”.
         */
        static func x1N41U7(myFiles: Int) -> LocalizedStringResource {
            LocalizedStringResource("x1n41 u7", defaultValue: "\(myFiles, specifier: "%lld")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x1n42 u8” in table “Texts.xcstrings”.
         */
        static func x1N42U8(`class`: Int) -> LocalizedStringResource {
            LocalizedStringResource("x1n42 u8", defaultValue: "\(`class`, specifier: "%lld")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x1n43 u9” in table “Texts.xcstrings”.
         */
        static func x1N43U9(_ arg1: Int) -> LocalizedStringResource {
            LocalizedStringResource("x1n43 u9", defaultValue: "\(arg1, specifier: "%lld")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x1n44 u10” in table “Texts.xcstrings”.
         */
        static func x1N44U10(a: Int) -> LocalizedStringResource {
            LocalizedStringResource("x1n44 u10", defaultValue: "\(a, specifier: "%lld")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x1n45 u11” in table “Texts.xcstrings”.
         */
        static var x1N45U11: LocalizedStringResource {
            LocalizedStringResource("x1n45 u11", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x1n46 u12” in table “Texts.xcstrings”.
         */
        static func x1N46U12(a: Int) -> LocalizedStringResource {
            LocalizedStringResource("x1n46 u12", defaultValue: "\(a, specifier: "%lld")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x1n47 u13” in table “Texts.xcstrings”.
         */
        static func x1N47U13(a: String) -> LocalizedStringResource {
            LocalizedStringResource("x1n47 u13", defaultValue: "\(a)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x1n48 u14” in table “Texts.xcstrings”.
         */
        static func x1N48U14(a: Int, a: Int) -> LocalizedStringResource {
            LocalizedStringResource("x1n48 u14", defaultValue: "\(a, specifier: "%lld")\(a, specifier: "%lld")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x1n49 u15” in table “Texts.xcstrings”.
         */
        static func x1N49U15(a: Int) -> LocalizedStringResource {
            LocalizedStringResource("x1n49 u15", defaultValue: "\(a, specifier: "%lld")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x1n51 u17” in table “Texts.xcstrings”.
         */
        static func x1N51U17(a: Float) -> LocalizedStringResource {
            LocalizedStringResource("x1n51 u17", defaultValue: "\(a, specifier: "%.2f")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x2n0 z1” in table “Texts.xcstrings”.
         */
        static func x2N0Z1(_ arg1: Int32) -> LocalizedStringResource {
            LocalizedStringResource("x2n0 z1", defaultValue: "\(arg1, specifier: "%5d")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x2n1 z2” in table “Texts.xcstrings”.
         */
        static func x2N1Z2(_ arg1: Int32) -> LocalizedStringResource {
            LocalizedStringResource("x2n1 z2", defaultValue: "\(arg1, specifier: "%d")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x2n2 z3” in table “Texts.xcstrings”.
         */
        static func x2N2Z3(_ arg1: Int32) -> LocalizedStringResource {
            LocalizedStringResource("x2n2 z3", defaultValue: "\(arg1, specifier: "%d")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x2n3 z4” in table “Texts.xcstrings”.
         */
        static func x2N3Z4(_ arg1: Int32) -> LocalizedStringResource {
            LocalizedStringResource("x2n3 z4", defaultValue: "\(arg1, specifier: "%d")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x2n4 z5” in table “Texts.xcstrings”.
         */
        static func x2N4Z5(_ arg1: Int32) -> LocalizedStringResource {
            LocalizedStringResource("x2n4 z5", defaultValue: "\(arg1, specifier: "%5d")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x2n5 z6” in table “Texts.xcstrings”.
         */
        static func x2N5Z6(_ arg1: Int32) -> LocalizedStringResource {
            LocalizedStringResource("x2n5 z6", defaultValue: "\(arg1, specifier: "%d")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x2n6 z7” in table “Texts.xcstrings”.
         */
        static func x2N6Z7(_ arg1: Int32) -> LocalizedStringResource {
            LocalizedStringResource("x2n6 z7", defaultValue: "\(arg1, specifier: "%7d")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x3n12 b4” in table “Texts.xcstrings”.
         */
        static func x3N12B4(a: Int) -> LocalizedStringResource {
            LocalizedStringResource("x3n12 b4", defaultValue: "\(a, specifier: "%lld")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x3n13 b5” in table “Texts.xcstrings”.
         */
        static func x3N13B5(a: Int) -> LocalizedStringResource {
            LocalizedStringResource("x3n13 b5", defaultValue: "\(a, specifier: "%lld")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x3n15 b7” in table “Texts.xcstrings”.
         */
        static func x3N15B7(a: Int) -> LocalizedStringResource {
            LocalizedStringResource("x3n15 b7", defaultValue: "\(a, specifier: "%lld")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x3n16 b8” in table “Texts.xcstrings”.
         */
        static func x3N16B8(a: Int, b: String) -> LocalizedStringResource {
            LocalizedStringResource("x3n16 b8", defaultValue: "\(a, specifier: "%lld")\(b)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x3n19 c2” in table “Texts.xcstrings”.
         */
        static var x3N19C2: LocalizedStringResource {
            LocalizedStringResource("x3n19 c2", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x3n21 c4” in table “Texts.xcstrings”.
         */
        static func x3N21C4(_ arg1: String, _ arg2: String, _ arg3: String) -> LocalizedStringResource {
            LocalizedStringResource("x3n21 c4", defaultValue: "\(arg1)\(arg2)\(arg3)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x3n22 c5” in table “Texts.xcstrings”.
         */
        static func x3N22C5(_ arg1: String, _ arg2: String) -> LocalizedStringResource {
            LocalizedStringResource("x3n22 c5", defaultValue: "\(arg1)\(arg2)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x3n23 c6” in table “Texts.xcstrings”.
         */
        static func x3N23C6(_ arg1: Int32, _ arg2: Int32, _ arg3: Float) -> LocalizedStringResource {
            LocalizedStringResource("x3n23 c6", defaultValue: "\(arg1, specifier: "%-d")\(arg2, specifier: "%+d")\(arg3, specifier: "%05.1f")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x3n28 d5” in table “Texts.xcstrings”.
         */
        static var x3N28D5: LocalizedStringResource {
            LocalizedStringResource("x3n28 d5", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x3n4 a5” in table “Texts.xcstrings”.
         */
        static func x3N4A5(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("x3n4 a5", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x3n5 a6” in table “Texts.xcstrings”.
         */
        static func x3N5A6(_1: String, _ arg2: String, aB: String, `_`: String) -> LocalizedStringResource {
            LocalizedStringResource("x3n5 a6", defaultValue: "\(_1)\(arg2)\(aB)\(`_`)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x4n11 b4” in table “Texts.xcstrings”.
         */
        static func x4N11B4(a: Int, _ arg2: String) -> LocalizedStringResource {
            LocalizedStringResource("x4n11 b4", defaultValue: "\(a, specifier: "%lld")\(arg2)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x4n12 b5” in table “Texts.xcstrings”.
         */
        static func x4N12B5(b: String, a: Int) -> LocalizedStringResource {
            LocalizedStringResource("x4n12 b5", defaultValue: "\(b)\(a, specifier: "%lld")", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x4n13 b6” in table “Texts.xcstrings”.
         */
        static func x4N13B6(a: Int, b: String) -> LocalizedStringResource {
            LocalizedStringResource("x4n13 b6", defaultValue: "\(a, specifier: "%lld")\(b)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x4n14 c1” in table “Texts.xcstrings”.
         */
        static func x4N14C1(n: String, n: String) -> LocalizedStringResource {
            LocalizedStringResource("x4n14 c1", defaultValue: "\(n)\(n)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x4n15 c2” in table “Texts.xcstrings”.
         */
        static func x4N15C2(m: String, m: String) -> LocalizedStringResource {
            LocalizedStringResource("x4n15 c2", defaultValue: "\(m)\(m)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x4n16 c3” in table “Texts.xcstrings”.
         */
        static func x4N16C3(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("x4n16 c3", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x4n19 Any!” in table “Texts.xcstrings”.
         */
        static var x4N19Any: LocalizedStringResource {
            LocalizedStringResource("x4n19 Any!", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x4n20 Self!” in table “Texts.xcstrings”.
         */
        static var x4N20Self: LocalizedStringResource {
            LocalizedStringResource("x4n20 Self!", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x4n22 _” in table “Texts.xcstrings”.
         */
        static var x4N22: LocalizedStringResource {
            LocalizedStringResource("x4n22 _", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x4n4 a5” in table “Texts.xcstrings”.
         */
        static func x4N4A5(_ arg1: String) -> LocalizedStringResource {
            LocalizedStringResource("x4n4 a5", defaultValue: "\(arg1)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x4n5 a6” in table “Texts.xcstrings”.
         */
        static func x4N5A6(`class`: String) -> LocalizedStringResource {
            LocalizedStringResource("x4n5 a6", defaultValue: "\(`class`)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x4n6 a7” in table “Texts.xcstrings”.
         */
        static func x4N6A7(`Self`: String) -> LocalizedStringResource {
            LocalizedStringResource("x4n6 a7", defaultValue: "\(`Self`)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x4n7 a8” in table “Texts.xcstrings”.
         */
        static func x4N7A8(`Any`: String) -> LocalizedStringResource {
            LocalizedStringResource("x4n7 a8", defaultValue: "\(`Any`)", table: "Texts", bundle: resourceBundleDescription)
        }

        /**
         Localized string for key “x4n8 b1” in table “Texts.xcstrings”.
         */
        static func x4N8B1(_ arg1: Int) -> LocalizedStringResource {
            LocalizedStringResource("x4n8 b1", defaultValue: "\(arg1, specifier: "%lld")", table: "Texts", bundle: resourceBundleDescription)
        }
    }
}