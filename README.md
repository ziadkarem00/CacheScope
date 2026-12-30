# CacheScope

A small Windows x64 project space analyzer written in Rust with no external crates.
**Early release. Start with a disposable project. Confirmation permanently removes one verified dependency graph and bypasses the Recycle Bin.**

![Windows scan showing project sizes, a selected debug graph and a scan-only release profile](screenshots/scan.png)

*Edge on a Windows CI runner with a disposable project. The scan shows logical size, eligible files and skipped branches. Scroll the ranked list to see more items.*

## Download and open

[**Download CacheScope v0.2.0 (Windows x64 ZIP)**](https://github.com/ziadkarem00/CacheScope/releases/download/v0.2.0/CacheScope-win64.zip) · [Published checksum](https://github.com/ziadkarem00/CacheScope/releases/download/v0.2.0/SHA256SUMS) · [Release notes](https://github.com/ziadkarem00/CacheScope/releases/tag/v0.2.0)

The portable ZIP is about 164 KiB and unsigned. No Rust installation is required to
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
4. **Delete file permanently** permanently marks the selected file for deletion by handle.
   This bypasses the Recycle Bin. Compare the estimate with the signed change in
   available volume bytes. Compression, delayed release and unrelated writes affect it.

Use Tab to move between controls and Space to select a graph. Preview shows the exact file and byte count. Cancel has initial focus. Escape, Cancel or expiry closes the preview without removing anything. Scan again if a build changes the file.

![Windows confirmation dialog with the full file path, exact estimate and focused Cancel button](screenshots/preview.png)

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

[Windows release-tag CI run 52779829968](https://github.com/ziadkarem00/CacheScope/actions/runs/52779829968) passed tests, release build, packaging and extracted-app Edge smoke checks on the exact v0.2.0 tag. [Earlier Windows CI run 52778850539](https://github.com/ziadkarem00/CacheScope/actions/runs/52778850539) also exercised the v0.2.0 dashboard build through scan, selection, preview and confirmation of a single debug graph in a disposable Rust 1.90 project; that workflow checked the SHA-256 of the earlier v0.1.0 download and tested it separately.

In the v0.2.0 fixture, only the selected dep-graph.bin disappeared. All 47 remaining entries matched the original inventory, including file hashes for source, OCR, release, installer and unrelated data. The graph measured 69,846 logical bytes. Available volume space increased by 73,728 bytes. Other disk activity can make that change zero or negative.

The new UI passed keyboard selection, Escape, cancellation, focus return, preview expiry and empty-folder checks. Windows denied a write attempt during preview. Tests also covered locked files, a busy build lock, a changed graph, a junction, hard links, shared and redirected caches, and rejected paths. Other compiler layouts and release-profile removal remain untested.

## Build from source

On Windows, install Rust 1.90 or later and run from the repository root:

```powershell
cargo test --locked
cargo build --release --locked
.\target\release\cachescope.exe
```

MIT © Ziad Karem
