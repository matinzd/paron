# 2. Build with Apple's SDK; do not reimplement it

Date: 2026-12-20
Status: Accepted

## Context

`xcp` exists so that an iOS app can be built on a Linux machine. The app must end
up calling Apple's frameworks on a device, which means the build has to agree
with Apple's SDK exactly: same headers, same Swift and Objective-C ABIs, same
system libraries, same bundle layout.

Nothing else can provide that agreement. A framework implementation of our own
would drift from Apple's in the details apps depend on — and would have to
describe every API before an app could use it, which is a permanent backlog
rather than a build tool.

The SDK itself is small enough to use directly: `iPhoneOS.sdk` is 83 MB of
headers, module maps, and `.tbd` stub libraries. Cross-compiling against it
works on a Linux host — clang emits `arm64-apple-ios` objects, and `ld64.lld`
links them against the stubs.

## Decision

Use Apple's SDK as the sysroot, exactly as shipped:

* compile with `-target arm64-apple-ios<deployment>` and `-isysroot <sdk>`;
* link with `ld64.lld`, `-platform_version ios <deployment> <deployment>`, and
  the SDK's own stub libraries for every framework the app uses;
* take the SDK from the user's Xcode installation — it is never bundled here.

Two practical details, both in `xcp::ios`:

* the linker is not part of a default Linux toolchain, so its directory is
  configurable (`$XCP_LD64_LLD`, then the usual LLVM locations);
* current SDK stubs list architectures that available linkers reject
  (`arm64e.x1-ios`). A prepared copy of the SDK rewrites those *target lists*
  only; the symbol lists a link consumes are left exactly as Apple shipped them.

## Consequences

* Every API is available by construction — UIKit, SwiftUI, Core Data, whatever
  the SDK declares — because the app compiles against the real declarations.
* Correctness questions move to the toolchain: sysroots, Mach-O linking, bundle
  layout, signing. Every one has a known finish line and can be checked by
  inspecting the artefact.
* The build host needs an iOS SDK installed. `xcp` reports a clear error when it
  cannot find one rather than falling back to something that only looks similar.

## Note, 2026-12-24

`xcp` is now called Paron. The command is `paron`, the module is `paron::ios`, and the
variable is `$PARON_LD64_LLD`.
