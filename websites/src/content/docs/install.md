---
title: Install
description: Build Paron from its source code, and get your machine ready for iOS.
order: 10
group: Start
---

> [!NOTE]
> **This is an early version**
>
> There is no release to download yet, so you build Paron yourself. Read the [known limitations](limitations.md) before you try it on a large app.

## What you need

| Part | On a Mac | On Linux |
| --- | --- | --- |
| Rust | From [rustup.rs](https://rustup.rs) | From [rustup.rs](https://rustup.rs) |
| Compilers | In Xcode | clang and Swift 6.4, from [swift.org](https://www.swift.org/install/linux/) |
| Linker and its tools | In Xcode | `lld-21` and `llvm-21` |
| iOS SDK | In Xcode | A copy from your own Xcode |
| Signing for a device | In Xcode | `openssl` |
| Build engine | In Xcode | [Swift Build](https://github.com/matinzd/paron/blob/master/docs/SWIFT_BUILD.md#get-swift-build) |
| Swift packages from the internet | In Xcode | `git` |

Swift must have the same major and minor version as the compiler of the SDK. That is 6.4 for the SDK of Xcode 27. On Linux, every app needs it, also one with only Objective-C, C or C++: Swift Build is written in Swift.

## Build Paron

```sh
git clone https://github.com/matinzd/paron.git
cd paron
make
export PATH="$PWD/target/release:$PATH"
```

`rustup` installs the version of Rust that the project uses, the first time you run `make`.

## Get the iOS SDK

**On a Mac**, you have it: Paron calls the Xcode that `xcode-select` names, and Xcode uses its own SDK.

**On Linux**, you bring a copy.

> [!WARNING]
> **Read Apple’s terms first**
>
> They do not permit using the SDK on an ordinary Linux computer. Read [what the terms say](apple.md), and decide for yourself if your use is allowed. Do not publish the copy.

Make the copy on the Mac. The linker on Linux cannot read some files of the SDK as they are, so this command also changes the list of processors in them:

```sh
paron sdk prepare --sdk "$(xcrun --sdk iphoneos --show-sdk-path)" --out iPhoneOS.sdk
```

Move the folder `iPhoneOS.sdk` to the Linux machine, and say where it is:

```sh
export IPHONEOS_SDK=/path/to/iPhoneOS.sdk
```

## Check your machine

```sh
paron doctor
```

It names each part that a build needs. A line with `FAIL` says what to install. A line with `note` is only about installing on a device.

<pre class="pn-terminal" tabindex="0"><span class="ok">ok</span>    clang                  <span class="muted">/usr/bin/clang</span>
<span class="ok">ok</span>    swiftc                 <span class="muted">/usr/bin/swiftc</span>
<span class="ok">ok</span>    ld64.lld               <span class="muted">/usr/lib/llvm-21/bin/ld64.lld</span>
<span class="ok">ok</span>    iOS SDK                iOS 27.2
<span class="ok">ok</span>    Swift modules          6.4.2
<span class="warning">note</span>  signing identity       none configured: builds are ad-hoc signed, which a device will not install

Everything a build needs is present.
A device needs a signed app as well: see the notes above.</pre>
