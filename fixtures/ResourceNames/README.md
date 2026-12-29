# Names of resources, as Xcode writes them

What `actool` and `xcstringstool` of Xcode 27.2 write for these catalogues. The tests compare
`paron` with it.

* `asset-names.json`: names of assets, with the one in Swift and the last part of the one in
  Objective-C.
* `text-names.json`: keys of texts, with the name in Swift, or the message when there is none.
* `Kinds.xcassets`: each kind of asset, and images for each device. `ios17`, `ios15-ipad` and
  `ios15-plain` are its files for iOS 17, for iOS 15 and an iPad, and the same without the names
  for `UIColor` and `UIImage` (`--generate-swift-asset-symbol-extensions NO`).
* `Texts.xcstrings`: texts with all kinds of arguments. `Texts.swift` is its code, and `Texts.txt`
  has the messages, sorted. When two names of arguments are too similar, `xcstringstool` names them
  in a different order each time. Here the first argument comes first.
* `Substitutions.xcstrings`: texts with plurals by name, some of them wrong. The other two files are
  the same as for `Texts.xcstrings`.

`actool` also changes the order of the lines in its header and its list each time.
