# Writing Rust in this repository

The code follows the [rust-skills][skills] rules and the
[Rust API Guidelines][api]. This page records the parts a contributor has to
know: where code goes, what CI gates on, and the few decisions the workspace
makes once so that review does not have to make them again.

## The rust-skills rules

The rules are an agent skill, copied into
[`.claude/skills/rust-skills`](../.claude/skills/rust-skills/SKILL.md). Claude Code
finds it there; anyone else can start from the index in `SKILL.md`. The copy is
version 1.7.0, commit `0e94a9e`. Do not edit it: to update, replace `SKILL.md`,
`LICENSE`, `rules/` and `references/` with a newer upstream copy, and change the
version here.

Where a rule and this repository disagree, this page and the root `Cargo.toml`
win. In particular:

* The lint table stays as it is, although the rules pick `pedantic` lints one by
  one and this workspace enables the group.
* The rules assume Rust 1.100. Library features newer than our `rust-version`
  cannot be used.
* A rule that suggests a crate, such as `anyhow` or `thiserror`, is not a reason
  to add a dependency.

## Layout

```
Cargo.toml            workspace: shared edition, MSRV, dependencies, lints
rust-toolchain.toml   the toolchain the lints and formatting are checked with
rustfmt.toml          formatting settings
crates/
  paron/              the tool: library plus a thin `main.rs`
    src/
      formats/        readers and writers that know only a file format
      ib/             storyboards, xibs and nibs
      assets/         asset catalogues and `Assets.car`
      swift_build/    starts Swift Build and prints its messages
      app_intents/    describes App Intents for Siri and Shortcuts
      standin/        does the work of Apple's tools that Swift Build calls
      swift/          what a Swift toolchain for Linux does not have for iOS
    tests/            integration tests against the public API
  vector/             draws PDF and SVG images, with the libraries that needs
  inventory/          a development tool: what Apple's tools accept, what `paron` covers,
                      and how its apps differ from Xcode's
fixtures/             Xcode projects and compiled artefacts the tests read
```

Crates live directly under `crates/`, one directory each, with every crate
listed as a workspace member. A crate's metadata and dependency versions are
declared once in the root `Cargo.toml` (`[workspace.package]`,
`[workspace.dependencies]`) and inherited, so a version can never disagree with
itself across the workspace.

Inside `paron`, `ib` and `assets` may use `formats`, and none of the three may use
a module of the build: packaging calls them, not the other way round. Unit tests
may read a neighbour's format to check a result. They are folders and not crates
because only `paron` uses them; a second user, or a heavy dependency that only one
of them needs, is the reason to split one out.

Tests that only need the public API go in `tests/`. Unit tests stay beside the
code they exercise, in a `#[cfg(test)] mod tests` at the bottom of the module.
A test that reads a fixture resolves it from the repository root — through
`crate::test_fixtures::fixture` in a unit test, and through the `fixture` helper
at the top of `tests/integration.rs` (`fixtures` in `tests/cli.rs`) — never through a relative path, because
the working directory a test runs in is not a property the test controls.

## Edition, toolchain and MSRV

* The edition is **2024**.
* `rust-toolchain.toml` pins the toolchain the gates were last run with, so
  `cargo fmt --check` and `cargo clippy` give the same answer everywhere.
* `rust-version` is the minimum a user needs. Raise it only when a feature
  requires it, and keep it a few releases behind current stable; it is not tied
  to the pinned toolchain. Clippy's `incompatible_msrv` lint, which is on by
  default, keeps the code honest about it.

## Commands

```sh
make check      # formatting, lints, documentation and tests, as CI runs them
make fmt        # rewrite the sources
cargo lint      # clippy over every target with warnings as errors
cargo doc-check # rustdoc with warnings as errors
make audit      # cargo-audit over Cargo.lock (`cargo install cargo-audit`)
```

On a Mac, GitHub also runs the tests that need Xcode, and
[compares the example apps with Xcode's](SWIFT_BUILD.md#the-comparison-with-xcode).

`Cargo.lock` is committed: this is an application, and the build has to be the
same one that was tested.

## Make a release

1. Change `version` in `Cargo.toml` and in the [installer](../websites/public/install.sh). Run
   `cargo update --workspace`. A test fails when the two are not the same.
2. In [the text of the release](../.github/release-notes.md), write what is new for users since the
   last version. Are the limits still true?
3. Right after the merge, push a tag with the version, such as `v0.1.0-alpha.1`. The installer on
   the website already asks for the new version then. The
   [workflow](../.github/workflows/release.yml) makes the downloads, installs each one, and publishes
   them as a pre-release.

A new version of Swift Build needs its own release first, because the downloads for Linux have its
files. `scripts/build-release.sh` makes the download for your own computer.

## Lints

The lint table at the bottom of the root `Cargo.toml` enables:

* the compiler lints for ambiguous negative literals, missing `Debug`
  implementations, redundant imports and lifetimes, and trivial numeric casts;
* `unsafe_code = "forbid"` — the tool parses untrusted files, and it should do
  so in safe Rust or not at all;
* every clippy group except `nursery`, plus the `restriction` lints Microsoft's
  [Pragmatic Rust Guidelines][guidelines] recommend
  (`undocumented_unsafe_blocks`, `map_err_ignore`, `unused_result_ok`,
  `allow_attributes_without_reason`, and the rest);
* `todo`, `unimplemented` and `debug_assert_with_mut_call`, for the rules under
  [Workarounds and stubs](#workarounds-and-stubs).

Warnings are errors in CI (`cargo clippy -- -D warnings`), so a lint is either
satisfied, fixed, or turned off in the workspace table with a comment saying why.

Lints are switched off for one of two recorded reasons:

* **Not applicable here.** A parser of binary formats writes bit masks as
  literals and narrows ABI-derived integers on purpose, so `unreadable_literal`
  and the `cast_*` lints would only demand noise.
* **Not yet clean.** Each entry under that heading in `Cargo.toml` is a
  mechanical cleanup waiting to happen: fix the sites, delete the line. Nothing
  new should be added to that list.

Suppress a lint at a single site with `#[expect(...)]` and a `reason`, never a
bare `#[allow]`:

```rust
#[expect(
    clippy::too_many_arguments,
    reason = "a link line is assembled from the settings, the target and the objects"
)]
pub fn link_arguments(/* ... */) {}
```

`#[expect]` warns when the lint no longer fires, so the annotation goes away with
the problem it was added for.

## Workarounds and stubs

* If you need a paragraph-long comment to justify why the workaround is OK, the
  code is wrong — fix the code. The rule comes from
  [the rewrite of Bun in Rust][bun].
* Do not make code compile, or a test pass, with a stub or a placeholder value.
  What `paron` cannot do yet stops with an error that says so.
* When the same kind of bug comes back, prevent the whole kind with a type, a
  lint or a test. A rule on this page is the last choice.
* Do not call a function that changes something inside `debug_assert!`. A release
  build removes the whole expression, with the call.

## Documentation

Every module has `//!` documentation that says what it is for and which formats
it handles; public items have `///` documentation whose first sentence is one
line. Docs describe the code as it is, not the history of how it got there —
decisions that need a narrative belong in `docs/adr/`, and measurements in
`docs/DESIGN.md`.

Write each number, version, table and list once, in code and in documents. Another place links to it
or reads it: the website reads its pages from `docs/`. Where that is not possible, a test compares
the two, as for the options in `docs/COMMANDS.md`.

## Errors and panics

* Library code returns a `Result` with a context-carrying error; `main.rs`
  prints it and exits non-zero.
* A detected programming bug — an invariant the type system could not express —
  is a panic with a message that names the invariant.
* `println!` is only for the CLI's own output; everything else reports through
  the command's exit code and `stderr`.

## References

* [rust-skills][skills] — the rules the code follows. Its
  [crosswalk](../.claude/skills/rust-skills/references/pragmatic-rust-guidelines.md)
  maps each Microsoft guideline to its own rules.
* [Pragmatic Rust Guidelines][guidelines] — Microsoft's guidelines, the source
  of the lint set only.
* [Rust API Guidelines][api] — naming, traits, and the `as_`/`to_`/`into_`
  conversion conventions.
* [Rust Style Guide][style] — formatting beyond what `rustfmt` decides.

[skills]: https://github.com/leonardomso/rust-skills
[guidelines]: https://microsoft.github.io/rust-guidelines/
[api]: https://rust-lang.github.io/api-guidelines/checklist.html
[bun]: https://bun.com/blog/bun-in-rust
[style]: https://doc.rust-lang.org/nightly/style-guide/
