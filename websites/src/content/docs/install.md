---
title: Install
description: Install Paron on Linux or macOS, and get your machine ready for iOS.
order: 10
group: Start
---

> [!NOTE]
> **This is an early version**
>
> Paron is a pre-release, and it cannot build every app yet. Read the [known limitations](limitations.md) before you try it on a large app.

## Install Paron

This is for Linux on an Intel, AMD or ARM processor, and for a Mac with Apple silicon:

```sh
mkdir -p ~/.local
curl -fL "https://github.com/matinzd/paron/releases/download/v0.1.0-alpha.1/paron-$(uname -s)-$(uname -m).tar.gz" |
    tar -xz -C ~/.local --strip-components=1
export PATH="$HOME/.local/bin:$PATH"
paron --version
```

Put the line with `export` in the settings of your shell too, such as `~/.bashrc` or `~/.zshrc`.

On Linux, the download also has [Swift Build](https://github.com/matinzd/paron/blob/master/docs/SWIFT_BUILD.md), the engine that Paron builds with. It needs glibc 2.35 or newer, as in Ubuntu 22.04. The licences of all parts are in `~/.local/lib/paron`.

To remove Paron, or before you install another version:

```sh
rm -r ~/.local/bin/paron ~/.local/lib/paron
```

The [list of releases](https://github.com/matinzd/paron/releases) has all versions.

## What else you need

| Part | On a Mac | On Linux |
| --- | --- | --- |
| Compilers | In Xcode | clang and Swift 6.4, from [swift.org](https://www.swift.org/install/linux/) |
| Linker and its tools | In Xcode | `lld-21` and `llvm-21` |
| iOS SDK | In Xcode | A copy from your own Xcode |
| Signing for a device | In Xcode | `openssl` |
| Swift packages from the internet | In Xcode | `git` |

Swift must have the same major and minor version as the compiler of the SDK. That is 6.4 for the SDK of Xcode 27. On Linux, every app needs it, also one with only Objective-C, C or C++: Swift Build is written in Swift.

On Ubuntu 26.04, this installs the linker, its tools, and the libraries of C++ that Swift needs on Linux:

```sh
sudo apt install build-essential lld-21 llvm-21
```

For an older Ubuntu, get `lld-21` and `llvm-21` from [apt.llvm.org](https://apt.llvm.org).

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
<span class="ok">ok</span>    LLVM tools             <span class="muted">/usr/lib/llvm-21/bin/dsymutil</span>
<span class="ok">ok</span>    iOS SDK                iOS 27.2
<span class="ok">ok</span>    Swift modules          6.4.2
<span class="warning">note</span>  signing identity       none configured: builds are ad-hoc signed, which a device will not install

Everything a build needs is present.
A device needs a signed app as well: see the notes above.</pre>

## Build Paron yourself

You need this only to change Paron, or for a computer that has no download, such as a Mac with an Intel processor. Get Rust from [rustup.rs](https://rustup.rs), then:

```sh
git clone https://github.com/matinzd/paron.git
cd paron
make
export PATH="$PWD/target/release:$PATH"
```

`rustup` installs the version of Rust that the project uses, the first time you run `make`. On Linux, you also need [Swift Build](https://github.com/matinzd/paron/blob/master/docs/SWIFT_BUILD.md#get-swift-build).
