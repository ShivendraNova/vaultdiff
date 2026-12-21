# VaultDiff

**Check that a restored folder matches the original, even when a changed file has exactly the same size.**

VaultDiff streams each regular file through BLAKE3 and records its relative path, size and digest. Compare a restore against that record, or compare two saved snapshots with the drives disconnected.

## Try it on this checkout

```sh
cargo run --release --locked -- snapshot ./src ../before.json
cargo run --release --locked -- verify ./src ../before.json
cargo run --release --locked -- snapshot ./src ../after.json
cargo run --release --locked -- diff ../before.json ../after.json
```

For a restore test, snapshot the original first. Replace the directory in the verify command with your restored copy. Use a new output path outside the scanned tree. Store the baseline separately where it cannot be silently replaced.

## Use the JSON in automation

| Exit | Meaning |
| --- | --- |
| 0 | Snapshot written or file contents match |
| 1 | Differences found |
| 2 | Input, read or write failure |

Changed entries include before and after pairs of byte length and BLAKE3 digest. A unique matching signature among removed and added files also appears under `possible_moves`. A move remains in the missing and added lists. Ambiguous matches receive no move hint.

## Scope

The manifest is unsigned. It checks content against a trusted baseline and cannot establish who made the backup. Empty directories, timestamps, permissions, alternate streams and hard-link relationships are outside the comparison. Links and special files cause a failed scan. Manifest names are compared as data and never opened as paths. Use separate snapshots if JSON would exceed 128 MiB.

[Comparison code](src/main.rs) ? [Restore tests](tests/cli.rs) ? [Explore duplicates with DiskLens](https://github.com/ShivendraNova/disklens-rs)

## Build and operating limits

Use stable Rust with Cargo and a native C toolchain for BLAKE3. Tested on Windows. Run `cargo test --release --locked` and `cargo clippy --locked --all-targets -- -D warnings` before changing the implementation.

Scan a stable, trusted local tree with UTF-8 names. The scan is sequential, streams file contents and holds paths and results in memory. It is not an atomic filesystem snapshot. Pause writers before running. Outputs may disclose private paths and hashes. Existing files are never overwritten. Discard any partial output after a write error.
