# Changelog

## Unreleased

### Fixed

- `kiss viz` Mermaid output gave two different modules the same node id when their names differed only in `.` versus `_` (for example `analyze/cache.rs` and `analyze_cache/mod.rs`). Node ids are now numbered.
- `kiss viz` `.dot` labels showed a literal `\n` instead of a line break.
- `kiss viz` checks that the output directory exists before analyzing, and its errors name the path.
- `kiss test` runs the orphan gate again. With `orphan_detection = true`, a passing run now exits 1 and prints `VIOLATION:orphan:...` lines. Runs with a target report only orphans inside that target. The gate had been disconnected, so repositories that set `orphan_detection = true` may see violations that went unreported.
- `kiss test` enforces `max_num_tests` again. Bare `kiss test` and `kiss test .` compare each language's test population with its limit after the tests pass; a run with a narrower target does not apply this gate.
- Rust test discovery evaluates `target_os`, `target_family`, and `target_arch` conditions, file-level `#![cfg(...)]`, and `#[cfg(...)]` on `mod` declarations, so tests compiled out on the host are no longer requested or counted, and a full run no longer warns about them.
- The orphan analysis counts names in Rust attribute arguments, such as `#[arg(value_parser = parse_count)]` and `#[serde(default = "default_limit")]`, as references.
- Rust test discovery no longer drops tests behind a negated condition it cannot decide, such as `#[cfg(not(feature = "x"))]`.

### Added

- `kiss viz OUT.md --level N`: an architecture summary. Modules are grouped by the first N segments of their module path, and the report lists the dependency cycles between groups, a minimal set of light dependencies whose removal breaks every cycle (with the module dependencies behind each), the layers, fan-in and fan-out rankings, and a Mermaid diagram of the group graph. With `.mmd`, `.dot`, or `.txt` output, `--level` writes the group graph.
- `kiss viz OUT.txt`: a compact adjacency list (`module: dependency dependency(count)`, sorted). For this repository it is about a third the size of the Mermaid output.
- `kiss viz` warns when Mermaid output exceeds Mermaid's default limits of 500 edges or 50,000 characters.
- `top_level_cycle_size` (`[python]`, `[rust]`, `[shared]`, `[thresholds]`): the number of top-level modules in a dependency cycle between top-level modules, which catches subsystem tangles that have no file-level cycle. `kiss stats` reports it, and `kiss check` enforces it only when the key is set; the default is unlimited. Each violation lists the top-level modules in the cycle and the file edges that connect them.

### Changed

- `kiss viz --zoom` and `--num-nodes` coarsen along the module tree instead of by directory prefix, hash, and community detection. The output is the same on every run, uses the same modules as the full graph, meets `--num-nodes` exactly, and labels each node with its module count and each edge with its number of module dependencies. Edges inside a dependency cycle are drawn as thick arrows in Mermaid and in red in `.dot` output. No node is named "mixed".
- `kiss viz` no longer writes a `.kissconfig`. Without one, it uses the built-in defaults.
- `kiss viz` module names and paths are relative to the current directory (or, failing that, drop the prefix that all modules share), so Python modules no longer carry the absolute path.
- `[test] test_coverage_threshold` and `test_coverage_scope` still load, but `kiss` now prints a warning that they have no effect.
- In the Rust dependency graph, a file included with `include!()` is now part of the module that includes it (or of the inline `mod` that contains the `include!()`) instead of a separate node. Its references are resolved in that module's scope, and cycles no longer pass through the fragment, so `cycle_size` values and graph node counts can drop.
- Dependencies are updated, including `tree-sitter` 0.27, `tree-sitter-python` 0.25, `syn` 3, and `petgraph` 0.8. Five are removed: `fa-leiden-cd`, `cargo-config2`, and `notify` were unused, the standard library's file locks replace `fs2`, and `serde_json` replaces the unmaintained `bincode`. Building `kiss` now needs Rust 1.89 or later.
- The check cache and the Cargo target cache are now stored as JSON. Caches written by earlier versions are ignored, so the first run after upgrading is slower.

## 0.4.13 — 2026-10-10

### Removed

- The watcher (`kiss test-watch`). `kiss test` always runs in the foreground; concurrent `kiss test` runs in one repository still wait for each other.
- The `[test] watch_settle_seconds` setting. Existing `.kissconfig` files that set it still load; the value is ignored.
- Coverage support: the `test_coverage` gate, its `kiss rules` entry, coverage report fields, and the coverage metrics tooling. `[test] test_coverage_threshold` and `test_coverage_scope` still load; their values are ignored.
- The Python runtime line-coverage cache. `kiss test` now selects Python tests the way it selects Rust tests: any change to a Python source reruns every Python test. Orphan detection is purely static.
- `kiss test --retry-bad`. `kiss test` always runs the tests selected by TARGET, including tests that passed on a previous run. A stored pass is not a reason to skip a selected test.

### Changed

- At the end of a run, `kiss test` reprints the status line of each FAIL and TIMEOUT.
- `cargo-llvm-cov` is no longer needed for Rust. `kiss test` runs Rust tests with `cargo nextest run` and reads pass, fail, timeout, and timing from nextest's output. Rust tests record no coverage, so any change to a Rust input reruns every Rust test.

### Changed

- `[python] num_jobs_pytest` and `[rust] num_jobs_nextest` replace those `[test]` settings. `[rust] num_jobs_llvm_cov` still loads as an alias for `num_jobs_nextest`. `[test] num_jobs` is unchanged.
- Orphan detection judges Rust code by static references alone. It now counts names used inside macro calls and `use` paths, treats trait impl methods as reachable, and reaches a `mod.rs` module by its directory name.

## 0.4.11 — 2026-09-17

Release of the `dsweet/iml_2` line (version bump since 0.4.10 on crates.io).

### Highlights

- Faster, size-balanced multi-shard `kiss check` (more shards, lightest-bin packing by file size).
- `kiss test --watch` and `kiss test --retry-bad`, plus broader coverage/cache and tool-identity work for colder/warmer runs.
- Orphan detection moved onto the `kiss test` path (`[test] orphan_detection`); `kiss check` no longer reports orphans.
- Eval harness under `evals/` and `ops/evaluate.py` for repeatable timing and behavior metrics.
- README documents `kiss test` external toolchains (Rust: `cargo-llvm-cov` + `cargo-nextest`; Python: `pytest`).

### Notes

- `kiss test` still excludes doctests; failing doctests can fail `cargo test` while `kiss test` passes.
- Requires a recent Rust toolchain (`edition = "2024"`).

## 0.4.10 — 2026-08-25

Previous crates.io release.
