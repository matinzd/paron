# Run in the simulator

Build for the iOS simulator, start the app and run unit tests. This needs a Mac.

The simulator is a part of Xcode, so these steps work on a Mac only. Linux can build the app for it, with `-sdk iphonesimulator`: the file of `paron sdk pack` has the SDK of the simulator too.

## Start the app

Start a simulator, then build, install and launch:

```sh
paron xcodebuild -project MyApp.xcodeproj -target MyApp -configuration Debug \
    -sdk iphonesimulator build
xcrun simctl install booted .build/Build/Products/Debug-iphonesimulator/MyApp.app
xcrun simctl launch booted com.example.myapp
```

The last word is the bundle identifier of your app.

## Run unit tests

```sh
paron test --project MyApp.xcodeproj --target MyAppTests
```

<pre class="pn-terminal" tabindex="0">Test Case '-[GreetingTests testAddition]' passed (0.001 seconds).
3 test(s) executed, 1 failed.</pre>

On Linux, this only builds the test bundle ([more](SWIFT_BUILD.md#tests)). On a Mac, Paron also runs it with the test program of Xcode in the simulator that is running. Use `--device` with an identifier for another simulator.

The exit code is 0 when all tests pass, and 1 when a test fails or when none ran. If the build fails, it is the [exit code of the build](COMMANDS.md#exit-codes).

Read the output too. If a test crashes after another group of tests passed, the exit code can still be 0.

> [!WARNING]
> **Tests run without their app**
>
> If the tests belong to an app, Paron compiles the app so that the tests can import it, but does not start it. Tests that need the running app fail. UI tests are not supported.
