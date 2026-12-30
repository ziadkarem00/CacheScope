# CacheScope

A small Windows x64 project space analyzer written in Rust with no external crates.
**Early release. Start with a disposable project. Confirmation permanently removes one verified dependency graph and bypasses the Recycle Bin.**

![Welcome screen from the localhost UI on Linux](welcome.png)

*Actual welcome screen in the Linux UI test shell. Project scanning and cleanup are Windows-only.*

## Download and open

[**Download CacheScope v0.1.0 (Windows x64 ZIP)**](https://github.com/ziadkarem00/CacheScope/releases/download/v0.1.0/CacheScope-win64.zip) · [Published checksum](https://github.com/ziadkarem00/CacheScope/releases/download/v0.1.0/SHA256SUMS) · [Release notes](https://github.com/ziadkarem00/CacheScope/releases/tag/v0.1.0)

The portable ZIP is about 159 KiB and unsigned. No Rust installation is required to
run the published executable. Before extracting or running it, compare the downloaded
ZIP's SHA-256 with the published checksum. In PowerShell, from the folder containing
the ZIP:

```powershell
Get-FileHash .\CacheScope-win64.zip -Algorithm SHA256
```

Extract the ZIP, then double-click **cachescope.exe**. Windows may warn about the
unsigned publisher. Run only if you trust the publisher and the checksum matches;
do not run elevated. The app opens its private loopback page in your default browser.
If it does not, open the address printed in the console. Keep the console open while
using the app and close it when finished. Do not share that session URL: anyone with
access to it can operate the app.

## Try a disposable project

Scanning is read-only. Most projects are scan-only, and there is no bulk-cleanup
feature. Use a trusted disposable project first, not your main workspace.

1. Enter a local project path such as C:\Projects\demo and choose **Scan project**.
2. Compare top-level logical byte totals, largest first. Skips include restricted
   names, inaccessible files and redirects. A skipped branch may contain many files.
   Traversal stops at depth 48 or 200,000 entries. Hard links can inflate size.
3. For eligible projects, choose one file and **Preview removal**. Preview holds
   exclusive handles for up to 30 seconds, which can interrupt a build. Close build
   tools first. Cancel to release the handles.
4. **Delete file** permanently marks the selected file for deletion by handle.
   This bypasses the Recycle Bin. Compare the estimate with the signed change in
   available volume bytes. Compression, delayed release and unrelated writes affect it.

## Scope and limitations

Only explicit uppercase C: or D: paths on local hard disk volumes with at least
two folders and conservative ASCII names are accepted. No volume discovery.
Other platforms expose a UI test shell that refuses every scan.

Cleanup targets only an existing dep-graph.bin in a single completed Rust incremental
session under target\debug or target\release. Evidence includes a simple standalone
Cargo binary manifest, main source file, Cargo cache tag, exclusive profile and
session locks, matching executable and absolute depfile, generated session layout
and RSIC header. Workspaces, many valid projects, paths with spaces in depfiles,
custom environments and multiple sessions may yield no candidates.
Only the selected file can be removed. No directory deletion or shell cleanup.

CacheScope checks local evidence. It cannot establish that another project never
pointed to this directory through external configuration, detect every non-Cargo
writer, or authenticate forged Cargo output. Use only trusted, private projects.
Snapshot comparison covers file identity, attributes, size and timestamps, without
content hashing. A volume mapping change or hostile concurrent filesystem changes
have not been tested. Do not run elevated.

## Verification

[Windows CI run 52776317836](https://github.com/ziadkarem00/CacheScope/actions/runs/52776317836)
tested both the freshly packaged executable and the SHA-256-checked public v0.1.0 ZIP.
For each, Edge drove the extracted app through scan, selection, preview and confirmation
in a separate disposable Rust 1.90 project with incremental compilation enabled.
Only the selected debug `dep-graph.bin` disappeared. The other 47 entries matched
the original inventory, including hashes for source, OCR, release, installer and
unrelated files.

In each trial the graph contained 69,846 logical bytes (about 68.2 KiB), and available
volume space rose by 73,728 bytes (72 KiB). These measure different things; neither
number is a promise of future disk-space savings. Volume changes can be zero or negative
because of concurrent writes, allocation units or delayed release.

The freshly built app also passed cancellation and refusal tests for changed files,
locked graphs, a busy build lock, a junction, hard links, shared and redirected
caches, and disallowed paths. Windows denied a write attempt during preview.
Other compiler layouts and release-profile removal were not tested.
The README inside the original ZIP predates this verification. The later
[documentation-follow-up CI run 52776651738](https://github.com/ziadkarem00/CacheScope/actions/runs/52776651738)
also passed tests, release build, packaging and extracted-app smoke checks.

## Build from source

On Windows, install Rust 1.90 or later and run from the repository root:

```powershell
cargo test --locked
cargo build --release --locked
.\target\release\cachescope.exe
```

MIT © Ziad Karem
