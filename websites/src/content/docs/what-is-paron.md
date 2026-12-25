---
title: What is Paron?
description: Paron is an open source command line tool that builds iOS apps from Xcode projects, on Linux and macOS.
order: 5
group: Start
---

It does the work of Apple's `xcodebuild`, with [Swift Build](https://github.com/swiftlang/swift-build), the open source engine inside Xcode. On a Mac it calls your Xcode. You give it an Xcode project, and you get an app that runs on an iPhone or in the simulator.

## What it does

- **Reads your Xcode project,** with its targets, schemes and build settings.
- **Compiles your code,** in Swift, Objective-C, C and C++.
- **Compiles your resources,** such as string catalogues, images and storyboards. [Storyboards and assets](assets.md) are still experimental.
- **Links the app** with Apple's own SDK, so the app uses the real frameworks of iOS.
- **Signs the app,** so that you can install it on an iPhone.

## What it is not

- **It is not all of Xcode.** Paron has no editor and no simulator, and it does not build every project yet. Read the [known limitations](limitations.md) first.
- **It does not come with the iOS SDK.** You bring the SDK from your own Xcode, and [Apple's terms](apple.md) restrict its use.
- **It is not from Apple.** Paron is an independent project.

## The name

Paron comes from *päron*, the Swedish word for pear. That is why the logo is a pear.
