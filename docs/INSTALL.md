# Install

Install Paron on Linux or macOS, and get your machine ready for iOS.

<!-- The website fills in the names in {{ }}: websites/src/values.js says where they come from. -->

> [!NOTE]
> **This is an early version**
>
> Paron is a pre-release, and it cannot build every app yet. Read the [known limitations](LIMITATIONS.md) before you try it on a large app.

## Install Paron

This is for Linux on an Intel, AMD or ARM processor, and for a Mac with Apple silicon:

```sh
curl -fsSL https://paron.dev/install.sh | sh
```

It puts Paron in `~/.local` and on the `PATH` of your shell. On Ubuntu {{ubuntu}} or newer, it also offers to install the packages and the Swift that a build needs, and it asks before each. At the end, it runs `paron doctor`, which names what is still missing.

You can [read the script](https://paron.dev/install.sh) first. To install without questions, for example on a build server, end the command with `sh -s -- -y`. Run it again for a newer version.

The download needs `xz` on Linux, and the script offers to install it. It also has [Swift Build](SWIFT_BUILD.md), the engine that Paron builds with. Paron needs glibc {{glibc}} or newer. The licences of all parts are in `~/.local/lib/paron`. The [list of releases](https://github.com/matinzd/paron/releases) has all versions.

To remove Paron:

```sh
rm -r ~/.local/bin/paron ~/.local/lib/paron
```

## What else you need

On Ubuntu {{ubuntu}} or newer, the installer does all of this except the SDK. On another Linux, install these parts yourself:

| Part | On a Mac | On Linux |
| --- | --- | --- |
| Compilers | In Xcode | clang and Swift {{swift}}, from [swift.org](https://www.swift.org/install/linux/) |
| Linker and other tools | In Xcode | The packages `{{packages}}` |
| iOS SDK | In Xcode | A [copy from your own Xcode](#get-the-ios-sdk) |

These are the names of the packages on Ubuntu, and your system can have others. For an older Ubuntu and for Debian, the ones of LLVM are at [apt.llvm.org](https://apt.llvm.org).

Swift must have the same major and minor version as the compiler of the SDK. That is {{swift}} for the SDK of Xcode {{xcode}}. On Linux, every app needs it, also one with only Objective-C, C or C++: Swift Build is written in Swift.

## Get the iOS SDK

**On a Mac**, you have it: Paron calls the Xcode that `xcode-select` names, and Xcode uses its own SDK.

**On Linux**, you bring a copy.

> [!WARNING]
> **Read Apple’s terms first**
>
> They do not permit using the SDK on an ordinary Linux computer. Read [what the terms say](APPLE.md), and decide for yourself if your use is allowed. Do not publish the copy.

On a Mac with Xcode, install Paron with the same command as above, and make the copy:

```sh
paron sdk pack
```

It makes one file, such as `ios-sdk-{{xcode}}.tar.gz`, with the SDKs for devices and for the simulator. The linker on Linux cannot read some files of the SDK as they are, so the command also changes the list of processors in them.

Move the file to the Linux machine, for example with `scp`, and install it there:

```sh
paron sdk install ios-sdk-*.tar.gz
```

The SDKs go to `~/.local/share/paron/sdks`, and a build finds them there. You can delete the file.

## Check your machine

```sh
paron doctor
```

It names each part that a build needs. A line with `FAIL` says what to install. A line with `note` does not stop a build, but says what else a device or a trial needs.

## Build Paron yourself

You need this only to change Paron, or for a computer that has no download, such as a Mac with an Intel processor. Get Rust from [rustup.rs](https://rustup.rs), then:

```sh
git clone https://github.com/matinzd/paron.git
cd paron
make
export PATH="$PWD/target/release:$PATH"
```

`rustup` installs the version of Rust that the project uses, the first time you run `make`. On Linux, you also need [Swift Build](SWIFT_BUILD.md#get-swift-build).
