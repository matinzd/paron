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
curl -fsSL https://paron.dev/install.sh | sh
```

It puts Paron in `~/.local` and on the `PATH` of your shell. On Ubuntu 26.04 or newer, it also offers to install the packages and the Swift that a build needs, and it asks before each. At the end, it runs `paron doctor`, which names what is still missing.

You can [read the script](https://paron.dev/install.sh) first. To install without questions, for example on a build server, end the command with `sh -s -- -y`. Run it again for a newer version.

The download needs `xz` on Linux, and the script offers to install it. It also has [Swift Build](https://github.com/matinzd/paron/blob/master/docs/SWIFT_BUILD.md), the engine that Paron builds with. Paron needs glibc 2.35 or newer, as in Ubuntu 22.04. The licences of all parts are in `~/.local/lib/paron`. The [list of releases](https://github.com/matinzd/paron/releases) has all versions.

To remove Paron:

```sh
rm -r ~/.local/bin/paron ~/.local/lib/paron
```

## What else you need

On Ubuntu 26.04 or newer, the installer does all of this except the SDK. On another Linux, install these parts yourself:

| Part | On a Mac | On Linux |
| --- | --- | --- |
| Compilers | In Xcode | clang and Swift 6.4, from [swift.org](https://www.swift.org/install/linux/) |
| Linker and its tools | In Xcode | `lld-21` and `llvm-21` |
| iOS SDK | In Xcode | A [copy from your own Xcode](#get-the-ios-sdk) |
| Signing for a device | In Xcode | `openssl` |
| Swift packages from the internet | In Xcode | `git`, and `unzip` for binary targets |

Swift must have the same major and minor version as the compiler of the SDK. That is 6.4 for the SDK of Xcode 27. On Linux, every app needs it, also one with only Objective-C, C or C++: Swift Build is written in Swift.

For an older Ubuntu and for Debian, `lld-21` and `llvm-21` are at [apt.llvm.org](https://apt.llvm.org). Install `build-essential` too: Swift needs its C++ libraries.

## Get the iOS SDK

**On a Mac**, you have it: Paron calls the Xcode that `xcode-select` names, and Xcode uses its own SDK.

**On Linux**, you bring a copy.

> [!WARNING]
> **Read Apple’s terms first**
>
> They do not permit using the SDK on an ordinary Linux computer. Read [what the terms say](apple.md), and decide for yourself if your use is allowed. Do not publish the copy.

On a Mac with Xcode, install Paron with the same command as above, and make the copy:

```sh
paron sdk pack
```

It makes one file of about 65 MB, such as `ios-sdk-27.2.tar.gz`, with the SDKs for devices and for the simulator. The linker on Linux cannot read some files of the SDK as they are, so the command also changes the list of processors in them.

Move the file to the Linux machine, for example with `scp`, and install it there:

```sh
paron sdk install ios-sdk-27.2.tar.gz
```

The SDKs go to `~/.local/share/paron/sdks`, and a build finds them there. You can delete the file.

## Check your machine

```sh
paron doctor
```

It names each part that a build needs. A line with `FAIL` says what to install. A line with `note` does not stop a build. Here, the two notes are about installing on a device.

<pre class="pn-terminal" tabindex="0"><span class="ok">ok</span>    clang                  <span class="muted">/usr/bin/clang</span>
<span class="ok">ok</span>    swiftc                 <span class="muted">/usr/bin/swiftc</span>
<span class="ok">ok</span>    ld64.lld               <span class="muted">/usr/lib/llvm-21/bin/ld64.lld</span>
<span class="ok">ok</span>    LLVM tools             <span class="muted">/usr/lib/llvm-21/bin/dsymutil</span>
<span class="ok">ok</span>    iOS SDK                iOS 27.2 (/home/you/.local/share/paron/sdks/iPhoneOS.sdk)
<span class="ok">ok</span>    Swift modules          6.4.2, built by swiftlang-6.4.2.1.9
<span class="warning">note</span>  signing identity       none configured: builds are ad-hoc signed, which a device will not install
<span class="warning">note</span>  provisioning profile   no wildcard profile found; a build looks for one that names its app, or takes --profile
<span class="ok">ok</span>    Swift Build            <span class="muted">/home/you/.local/lib/paron/swift-build</span>

Everything a build needs is present.
The notes above say what else a device or a trial needs.</pre>

## Build Paron yourself

You need this only to change Paron, or for a computer that has no download, such as a Mac with an Intel processor. Get Rust from [rustup.rs](https://rustup.rs), then:

```sh
git clone https://github.com/matinzd/paron.git
cd paron
make
export PATH="$PWD/target/release:$PATH"
```

`rustup` installs the version of Rust that the project uses, the first time you run `make`. On Linux, you also need [Swift Build](https://github.com/matinzd/paron/blob/master/docs/SWIFT_BUILD.md#get-swift-build).
