# Apple's SDK and names

What Apple's terms say about the iOS SDK, and how Paron relates to Apple.

## The SDK is not part of this project

Paron needs the iOS SDK, which comes with Xcode. This project does not include, host or
download Xcode or an SDK. You bring your own copy, and you got it under an agreement with
Apple.

## What Apple's terms say

The Xcode and Apple SDKs Agreement (version EA2002, 8 June 2026) does not let you "install,
use or run the Apple Software or Apple Services on any non-Apple-branded computer" (section
2.7). The SDK is part of that software. The agreement also restricts changing, copying and
sharing it.

So these terms do not permit using the SDK on an ordinary Linux computer. Read the agreement
that came with your Xcode, and decide for yourself if your use is allowed. This page is not
legal advice.

Do not publish an SDK, or a copy that `paron sdk prepare` or `paron sdk pack` makes. Do not put one in a
repository, a container image or a download.

## On a Mac

Paron also runs on macOS, with the SDK of the Xcode that you chose with `xcode-select` or
`DEVELOPER_DIR`. When that one has no SDK for iOS, it takes the one of `/Applications/Xcode.app` or
`Xcode-beta.app`. The commands are the same.

## Names

Paron is an independent project and has not been authorized, sponsored, or otherwise
approved by Apple Inc. Apple, iPhone, Mac, macOS and Xcode are trademarks of Apple Inc. The
project uses these names only to say what it works with.
