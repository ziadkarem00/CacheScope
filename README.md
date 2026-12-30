# CacheScope

A small Windows x64 project space analyzer written in Rust with no external crates.
**Early release. Start with a disposable project. Confirmation permanently removes one verified dependency graph and bypasses the Recycle Bin.**

![Welcome screen from the localhost UI on Linux](welcome.png)

## Try a disposable project

Build with Rust 1.90 or later using cargo build --release --locked on Windows.
Launch target\release\cachescope.exe. Open the printed loopback address if the browser
does not open automatically. Keep the console open while using the app and close it
when finished. Anyone with access to that private session URL can operate the app.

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

In each trial the graph contained 69,846 bytes and available volume space rose by
73,728 bytes. These measure different things. Volume changes can be zero or negative
because of concurrent writes, allocation units or delayed release.

The freshly built app also passed cancellation and refusal tests for changed files,
locked graphs, a busy build lock, a junction, hard links, shared and redirected
caches, and disallowed paths. Windows denied a write attempt during preview.
Other compiler layouts and release-profile removal were not tested.
The README inside the original ZIP predates this verification.

MIT © Ziad Karem
