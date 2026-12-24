# 7. Deliver an installable app: packaging and signing are part of the pipeline

Date: 2026-12-21
Status: Accepted

## Context

A linked Mach-O executable is not an app. To install and launch on a device it
must be a bundle — `Payload/<Name>.app/<Name>` with an `Info.plist`, its
resources, the right `CFBundleExecutable`, and a code signature the device will
accept. This is the step where most cross-build tooling stops short and where an
otherwise working build fails on the device.

## Decision

Packaging and signing belong to `xcp`, in this order:

1. link to `<Name>`;
2. assemble `<Name>.app/` — the executable, the processed `Info.plist`, resource
   directories in their bundle positions;
3. sign — ad-hoc first (a valid `_CodeSignature`, installable with a development
   provisioning profile), then an identity when one is configured;
4. produce the installable payload (`.ipa` is the zipped form).

Each step is a distinct stage with its own output, so a failure says which stage
failed and leaves the intermediate it produced on disk.

## Implementation

Packaging and ad-hoc signing are implemented in `xcp`:

* the bundle is `<Name>.app/<Name>` plus a processed `Info.plist` and the
  resources a Copy Bundle Resources phase names;
* `_CodeSignature/CodeResources` carries both seals — `files` with SHA-1 digests
  and `files2` with SHA-256 — and the canonical rule set;
* the executable's code directory is rebuilt to cover that envelope (slot -3),
  `Info.plist` (slot -1) and a designated requirement naming the bundle
  identifier (slot -2), with page hashes recomputed over the final bytes.

`codesign --verify --deep --strict` on such a bundle reports `valid on disk` and
`satisfies its Designated Requirement`.

Signing with an identity works: `--identity` signs with an Apple Development
certificate, `--certificate-chain` carries the chain, `--profile` embeds a
provisioning profile and seals its entitlements, and the code directory records
the team identifier. `codesign` on the machine that owns the certificate reports
`valid on disk` and prints the expected authorities.

Getting there required assembling the CMS `SignedData` in `xcp` rather than
delegating to `openssl cms`, and two rules that nothing documents: the chain may
only contain certificates that issued the leaf, and the Apple-specific signed
attributes must not be added.

A device rejects an unsigned or ad-hoc bundle with `0xe8008018`, so installing
needs a development identity and a profile: `xcp` takes a PKCS#12 and a
`.mobileprovision`, embeds the profile, seals with its entitlements, and
`devicectl` installs the result.

## Consequences

* A build of an app ends with something that can be installed, not a bare binary.
* `Info.plist` handling and resource placement become `xcp`'s job, and are
  testable without a device: the bundle can be inspected.
* Signing is where device-side trust is decided; ad-hoc signing first keeps the
  pipeline usable before an identity exists.

## Note, 2026-12-24

`xcp` is now called Paron, and the command is `paron`.
