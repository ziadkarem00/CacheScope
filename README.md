# CacheScope

A small Windows x64 project space analyzer written in Rust with no external crates.
**Early release. Start with a disposable project. Permanent deletion has not been exercised in CI.**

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

The Windows workflow tests path rejection, builds and extracts a portable ZIP,
and drives the extracted server in Edge with a generated Cargo project. It tests
preview, cancellation, locked and changed files, a junction, shared and redirected
caches, and sentinel preservation. No confirmation is issued during the smoke test.
The fixture uses Rust 1.90 with incremental compilation enabled. Other compiler versions can produce incompatible layouts. Actual deletion and observed-space accuracy remain unverified.
CI artifacts are for review. No automatic publishing.

MIT © Ziad Karem
