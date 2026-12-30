---
baseline_schema: "3.1.0"
pack: "backseat"
document: "packaging"
status: "active"
updated: "2026-12-20"
code_ref: "unknown"
---

# BackSeat - Packaging and test matrix

## Current truth

- One host executable, ackseat, serves MCP over standard input and output and also runs un, doctor and shot from the command line.
- Hidden desktop mode is the only mode built. The inside agent for clean Windows mode does not exist yet, so there is no second executable.
- A release build was made locally on the owner PC on 2026-12-20, checked, and deleted. Nothing was pushed, tagged or released. The project licence is AGPL-3.0 (see the decision log); the licence text is the `LICENSE` file at the repository root.

## Build recipe

- Windows x86_64 MSVC toolchain, Rust stable. Static C runtime is set in the repository's cargo configuration, so the executable needs no redistributable.
- Release profile (in the workspace manifest): size-optimised, full link-time optimisation, one code generation unit, symbols stripped.
- Command: cargo build --release -p backseat with RUSTFLAGS set to the static runtime flag plus one --remap-path-prefix for each of: the repository folder, the cargo home folder and the user profile folder, each mapped to a neutral name (/src, /cargo, /home). The flags are not stored in the repository because the left-hand sides are local paths.
- Size of the result: about 2.7 MB.

## Leak scan and self-contained check (2026-12-20, release build, local)

- Scan: the built file was searched case-insensitively as ASCII, as UTF-16 and with forward slashes for 24 terms: Windows user name, its 8.3 short name, host name, user profile path, repository path, the parent source folder name, cargo and rustup folders, the users root folder, the owner's mail name, the repository owner name, the private reference names from the owner brief, and product names of AI tools. The terms themselves are not recorded here.
- Result: no real hit. One substring match of a short product word inside the SDK's own text ("Error" followed by "CallTool") was a false positive.
- Imports (dumpbin): only Windows system libraries (kernel32, user32, gdi32, advapi32, ole32, oleaut32, ntdll, ws2_32, psapi, bcrypt, bcryptprimitives and an api-ms-win-core-synch set). No Visual C++ runtime library.
- Clean-folder run: the copied executable ran with the path variable reduced to the Windows system folder: doctor answered, and the full scripted client check passed against it (48 passed checks, 0 failed, 924 pointer and foreground samples with no change).
- Remaining rule: repeat the scan on every executable before it leaves this PC.

## Release 0.1.0 (2026-12-30)

- Tag `v0.1.0` on the commit that sets the version; GitHub release with two assets: `backseat-v0.1.0-windows-x64.exe` (2809856 bytes) and its `.sha256` file. SHA-256 of the executable: `e0f95d6ec57c0217d260fd2d68e003d13c6630da7c8f887a3e704d8d45fd6835`.
- Built as in the recipe above with path remapping. Leak scan of the executable: 35 terms as ASCII, forward-slash form and UTF-16, no hit. Imports: Windows system libraries only.
- Client check against the release executable from a clean folder with the path variable cut to the system folder: 48 checks passed, 0 failed, 969 pointer and foreground samples with no change; the handshake reports the product name and version 0.1.0.
- The release notes copy the limits section of the README. A fresh download of both assets matched the recorded hash.
- Not code-signed.

## Test matrix

| Windows | Edition | Status | What is missing |
|---|---|---|---|
| Windows 11 23H2 (build 22631) | Pro | real run, hidden desktop mode, release build | - |
| Windows 11 23H2 | Home | unverified | a Home machine; Windows Sandbox is absent there by design |
| Windows 11 24H2 | Home or Pro | unverified | a 24H2 machine |
| Windows 10 22H2 | Home or Pro | unverified | a Windows 10 machine |
| Windows 10 1903 | any | unverified | a 1903 machine; the oldest supported version |

- Clean Windows mode: no row, not built and Windows Sandbox is off on the only test PC.
- Capture results above come from one PC and one Windows build; other builds may differ.

## Dependency licences (shipped executable, Windows target)

All 122 third-party crates are permissively licensed, which is compatible with the project licence. Counts by declared licence expression: 80 MIT OR Apache-2.0; 19 MIT; 5 Apache-2.0; 5 Apache-2.0 OR MIT; 4 Unlicense OR MIT; 2 (MIT OR Apache-2.0) AND Unicode-3.0; 2 MIT OR Zlib OR Apache-2.0; 2 MIT/Apache-2.0; 1 each of 0BSD OR MIT OR Apache-2.0, BSD-2-Clause OR Apache-2.0 OR MIT, Zlib OR Apache-2.0 OR MIT. Regenerate with the cargo metadata and cargo tree commands for the host crate.

| Crate | Version | Licence |
|---|---|---|
| adler2 | 2.0.1 | 0BSD OR MIT OR Apache-2.0 |
| base64 | 0.23.1 | MIT OR Apache-2.0 |
| bitflags | 1.3.2 | MIT/Apache-2.0 |
| block-buffer | 0.10.4 | MIT OR Apache-2.0 |
| block-buffer | 0.12.3 | MIT OR Apache-2.0 |
| byteorder | 1.5.1 | Unlicense OR MIT |
| bytes | 1.12.2 | MIT |
| cfg-if | 1.0.5 | MIT OR Apache-2.0 |
| chrono | 0.4.46 | MIT OR Apache-2.0 |
| const-oid | 0.10.3 | Apache-2.0 OR MIT |
| cpufeatures | 0.2.17 | MIT OR Apache-2.0 |
| cpufeatures | 0.3.2 | MIT OR Apache-2.0 |
| crc32fast | 1.5.6 | MIT OR Apache-2.0 |
| crypto-common | 0.1.7 | MIT OR Apache-2.0 |
| crypto-common | 0.2.2 | MIT OR Apache-2.0 |
| darling | 0.24.1 | MIT |
| darling_core | 0.24.1 | MIT |
| darling_macro | 0.24.1 | MIT |
| data-encoding | 2.11.1 | MIT |
| digest | 0.10.7 | MIT OR Apache-2.0 |
| digest | 0.11.3 | MIT OR Apache-2.0 |
| dyn-clone | 1.0.20 | MIT OR Apache-2.0 |
| equivalent | 1.0.3 | Apache-2.0 OR MIT |
| fdeflate | 0.3.7 | MIT OR Apache-2.0 |
| flate2 | 1.1.11 | MIT OR Apache-2.0 |
| futures | 0.3.34 | MIT OR Apache-2.0 |
| futures-channel | 0.3.34 | MIT OR Apache-2.0 |
| futures-core | 0.3.34 | MIT OR Apache-2.0 |
| futures-executor | 0.3.34 | MIT OR Apache-2.0 |
| futures-io | 0.3.34 | MIT OR Apache-2.0 |
| futures-macro | 0.3.34 | MIT OR Apache-2.0 |
| futures-sink | 0.3.34 | MIT OR Apache-2.0 |
| futures-task | 0.3.34 | MIT OR Apache-2.0 |
| futures-util | 0.3.34 | MIT OR Apache-2.0 |
| generic-array | 0.14.7 | MIT |
| getrandom | 0.2.17 | MIT OR Apache-2.0 |
| getrandom | 0.4.4 | MIT OR Apache-2.0 |
| hashbrown | 0.17.2 | MIT OR Apache-2.0 |
| http | 1.6.0 | MIT OR Apache-2.0 |
| httparse | 1.10.1 | MIT OR Apache-2.0 |
| hybrid-array | 0.4.16 | MIT OR Apache-2.0 |
| ident_case | 1.0.1 | MIT/Apache-2.0 |
| indexmap | 2.15.0 | Apache-2.0 OR MIT |
| itoa | 1.0.19 | MIT OR Apache-2.0 |
| jiff | 1.1.1 | Unlicense OR MIT |
| jiff-core | 1.1.1 | Unlicense OR MIT |
| log | 0.4.35 | MIT OR Apache-2.0 |
| memchr | 2.8.4 | Unlicense OR MIT |
| miniz_oxide | 0.8.9 | MIT OR Zlib OR Apache-2.0 |
| miniz_oxide | 0.9.1 | MIT OR Zlib OR Apache-2.0 |
| mio | 1.2.6 | MIT |
| num-traits | 0.2.19 | MIT OR Apache-2.0 |
| pastey | 0.2.3 | MIT OR Apache-2.0 |
| percent-encoding | 2.3.2 | MIT OR Apache-2.0 |
| pin-project-lite | 0.2.19 | Apache-2.0 OR MIT |
| png | 0.17.16 | MIT OR Apache-2.0 |
| ppv-lite86 | 0.2.21 | MIT OR Apache-2.0 |
| proc-macro2 | 1.0.107 | MIT OR Apache-2.0 |
| quote | 1.0.47 | MIT OR Apache-2.0 |
| rand | 0.8.8 | MIT OR Apache-2.0 |
| rand_chacha | 0.3.1 | MIT OR Apache-2.0 |
| rand_core | 0.6.4 | MIT OR Apache-2.0 |
| ref-cast | 1.0.27 | MIT OR Apache-2.0 |
| ref-cast-impl | 1.0.27 | MIT OR Apache-2.0 |
| rmcp | 3.16.0 | Apache-2.0 |
| rmcp-macros | 3.16.0 | Apache-2.0 |
| schemars | 1.2.3 | MIT |
| schemars_derive | 1.2.3 | MIT |
| serde | 1.0.230 | MIT OR Apache-2.0 |
| serde_core | 1.0.230 | MIT OR Apache-2.0 |
| serde_derive | 1.0.230 | MIT OR Apache-2.0 |
| serde_derive_internals | 0.30.0 | MIT OR Apache-2.0 |
| serde_json | 1.0.157 | MIT OR Apache-2.0 |
| sha1 | 0.10.7 | MIT OR Apache-2.0 |
| sha2 | 0.11.3 | MIT OR Apache-2.0 |
| simd-adler32 | 0.3.10 | MIT |
| slab | 0.4.12 | MIT |
| socket2 | 0.6.7 | MIT OR Apache-2.0 |
| strsim | 0.11.1 | MIT |
| syn | 2.0.119 | MIT OR Apache-2.0 |
| syn | 3.0.10 | MIT OR Apache-2.0 |
| thiserror | 1.0.69 | MIT OR Apache-2.0 |
| thiserror | 2.0.21 | MIT OR Apache-2.0 |
| thiserror-impl | 1.0.69 | MIT OR Apache-2.0 |
| thiserror-impl | 2.0.21 | MIT OR Apache-2.0 |
| tinyvec | 1.13.3 | Zlib OR Apache-2.0 OR MIT |
| tokio | 1.54.2 | MIT |
| tokio-macros | 2.7.2 | MIT |
| tokio-util | 0.7.20 | MIT |
| tracing | 0.1.45 | MIT |
| tracing-attributes | 0.1.32 | MIT |
| tracing-core | 0.1.37 | MIT |
| tungstenite | 0.24.0 | MIT OR Apache-2.0 |
| typenum | 1.20.1 | MIT OR Apache-2.0 |
| uiautomation | 0.16.1 | Apache-2.0 |
| uiautomation_derive | 0.4.1 | Apache-2.0 |
| unicode-general-category | 1.1.0 | Apache-2.0 |
| unicode-ident | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 |
| unicode-normalization | 0.1.26 | (MIT OR Apache-2.0) AND Unicode-3.0 |
| utf-8 | 0.7.6 | MIT OR Apache-2.0 |
| uuid | 1.29.3 | Apache-2.0 OR MIT |
| windows | 0.58.0 | MIT OR Apache-2.0 |
| windows | 0.59.0 | MIT OR Apache-2.0 |
| windows_x86_64_msvc | 0.52.6 | MIT OR Apache-2.0 |
| windows_x86_64_msvc | 0.53.1 | MIT OR Apache-2.0 |
| windows-core | 0.58.0 | MIT OR Apache-2.0 |
| windows-core | 0.59.0 | MIT OR Apache-2.0 |
| windows-implement | 0.58.0 | MIT OR Apache-2.0 |
| windows-implement | 0.59.0 | MIT OR Apache-2.0 |
| windows-interface | 0.58.0 | MIT OR Apache-2.0 |
| windows-interface | 0.59.3 | MIT OR Apache-2.0 |
| windows-link | 0.1.3 | MIT OR Apache-2.0 |
| windows-link | 0.2.1 | MIT OR Apache-2.0 |
| windows-result | 0.2.0 | MIT OR Apache-2.0 |
| windows-result | 0.3.4 | MIT OR Apache-2.0 |
| windows-strings | 0.1.0 | MIT OR Apache-2.0 |
| windows-strings | 0.3.1 | MIT OR Apache-2.0 |
| windows-sys | 0.61.2 | MIT OR Apache-2.0 |
| windows-targets | 0.52.6 | MIT OR Apache-2.0 |
| windows-targets | 0.53.5 | MIT OR Apache-2.0 |
| zerocopy | 0.8.66 | BSD-2-Clause OR Apache-2.0 OR MIT |
| zmij | 1.0.23 | MIT |