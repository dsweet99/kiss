# kiss

Global code feedback for LLM coding agents

## tl;dr
`kiss check` provides feedback to LLMs about code complexity and duplication; `kiss test` runs your unit tests and enforces time, test-count, and orphan gates. Add an AI coder rule (e.g., in `AGENTS.md`) like
```
When you write code, always make sure `pytest -sv tests`, `ruff check`, `kiss check`, and `kiss test` pass.
Iterate until they do.
```
kiss will help your agent produce simpler, clearer, more maintainable code. kiss works on Python and Rust.


## The Problem: Missing Global Context
LLMs operate locally, focusing on whatever code they are editing plus bits and pieces of other, relevant code. They ignore the overall structure of the codebase because they don't see it. Over time, code tends to be a little more tangled, a little less DRY, harder to read and harder to update. To counteract this, LLMs need global information about the codebase.

kiss attempts to provide that in the form of stats about files, functions, etc., code-graph metrics, and detected duplication. `kiss check` stays fast and static; run `kiss test` when you need test gates. kiss's output is compact, so it won't bloat context. `orphan` (under `[test] orphan_detection`) is a flood-fill reachability check run by `kiss test` after tests pass: a production unit that no test, main, or test-executed unit names. `kiss check` does not report orphans.

## Installation

```bash
cargo install kiss-ai
```

`kiss check`, `kiss stats`, and `kiss viz` need only the installed binary. `kiss test` also needs the language toolchains for the repos you run it on:

- **Rust tests:** [`cargo-nextest`](https://crates.io/crates/cargo-nextest) on `PATH` (kiss drives `cargo nextest run`).
- **Python tests:** a `python` interpreter with [`pytest`](https://pypi.org/project/pytest/) importable.

```bash
cargo install cargo-nextest
# Python: pip install pytest   # or your environment's equivalent
```

## Quickstart

In your repo root, run:
```bash
kiss check
```
If `.kissconfig` is missing, `kiss check` will write one with thresholds set so that your repo *just* passes `kiss check`. Any future code complexity increases will be flagged as violations.

When your LLM runs `kiss check` it will see whether any of the code it has written has violated a constraint. For example:
```
VIOLATION:positional_args:src/shipping.py:12:calculate_shipping: Function 'calculate_shipping' has 6 positional arguments (threshold: 3) Consider using keyword-only arguments, a config object, or the builder pattern.
```
Too many arguments is a [code smell](https://stackoverflow.com/questions/68069305/how-to-avoid-code-smell-too-many-parameters). kiss tells exactly where to find the problem and suggests solutions.

LLMs like to write long try/except blocks, which is terrible practice as it can hide errors and frustrate debugging.
```
VIOLATION:statements_per_try_block:src/api.py:40:process_batch: Function 'process_batch' has 12 statements in try block (threshold: 3) Keep try blocks narrow: wrap only the code that can raise the specific exception.
```

Finally, LLMs have a tendency to rewrite small functions rather than finding and reusing them in the codebase, so kiss has a built-in (very fast!) duplicate-code detector:
```
VIOLATION:duplication:src/users.py:10:create_user: 80% similar, 2 copies: [src/users.py:10-40, src/accounts.py:8-38]. Extract common code into a shared function.
```

## `kiss test`

`kiss test` runs your unit tests and flags too-long-running unit tests, too many tests, and (optionally) orphan units as violations. The test-count and orphan gates run after the tests pass and make `kiss test` exit 1. The test-count gate applies to whole-repository runs. With a target, the orphan gate reports only orphans inside that target, although reachability is always computed over the whole repository.
`kiss test` is designed to be an efficient and robust unit test runner for both Python and Rust. It supports
- Caching, to avoid reruns of working tests
- Parallelization, to speed up test running
- Separate interpreters for each Python test, to reduce test flakiness and failures of the test runner
- Timeouts with feedback for your agent to motivate it to write faster tests


---


## Exploring your code: `kiss stats` and `kiss viz`

At any time you can run
```bash
kiss stats
```
to see the distribution of metrics for your codebase. For example

```
$ kiss stats
kiss stats - Summary Statistics
Analyzed from: .
Config: defaults + ./.kissconfig (found)

Analyzed: N files, N code_units, N statements, N graph_nodes, N graph_edges
Violations: 0 duplicate, 0 comment, 0 doc

=== Rust (N files) ===
metric_id                        N   p50   p90   p95   p99   max
----------------------------------------------------------------
statements_per_function        ...   ...   ...   ...   ...   ...
positional_args                ...   ...   ...   ...   ...   ...
```

The header columns are `metric_id`, `N`, `p50`…`max`. File counts and percentiles come from your tree.

If you notice some outliers, try editing `.kissconfig` then asking your LLM to make `kiss check` pass. Watch it refactor and simplify your codebase.

To get an overview of your architecture, try
```bash
kiss viz summary.md
```
This writes a short Markdown report meant to be read by a person or an LLM agent. Modules are grouped first by crate or package, then by directory: the largest group is split until there are at least 8 groups, and if a split would give more than 25, its largest children (by lines of code) are kept and the rest are listed together as one "other modules" group. Group names always come from a crate, package, directory, or file. The report contains:

- a **Groups** table: for each group, its size (modules, files, lines, statements), its location, its interface (the modules other groups use most), its entry points (`main.rs`, `src/bin/*`, `[[bin]]` targets, `#[pymodule]`, `__main__` guards, `__main__.py`, `pyproject.toml` console scripts, and the library root `lib.rs`), and a description (the first line of the group's top module doc comment, docstring, or README);
- **Where to start reading**: the entry points, then the most-used modules, each with its file path;
- the dependency cycles between groups, a minimal set of light group-to-group dependencies whose removal would break every cycle (each listed with the module dependencies behind it), the layers of the group graph, the groups and modules with the most incoming and outgoing dependencies, and a Mermaid diagram of the group graph.

Options:

- `--focus GROUP` writes the same report for the modules under one module path, for example `kiss viz summary.md --focus test_runner` or `--focus ennbo.o1`. It adds a **Boundary** section: which outside groups use the group and through which of its modules, and which outside groups it uses.
- `--num-nodes N` sets the maximum number of groups in the report (default 25).
- `--level N` groups modules by the first N segments of their module path instead (`--level 1` is the top level: one group per crate or package in a workspace). It can be combined with `--num-nodes N` to keep only the N largest groups. With `--level`, the other output formats write the group graph itself.

In a Cargo workspace with more than one package, Rust module names start with the crate name, for example `ennbo.error` and `ennbo_bpann.error`, so same-named files in different crates stay separate modules for both `kiss viz` and `kiss check`. A single-crate project keeps unprefixed names.

If a `mod` declaration points to a missing file, `kiss viz` prints a warning, skips that module, and still writes its output.

To visualize your code graph, try
```bash
kiss viz graph.md --zoom=0.25
```
This will create a Mermaid plot inside the markdown file graph.md (viewable in VSCode/Cursor). For `.md` output a summary report is the default, so pass `--zoom` (for example `--zoom=1`) to get the plot; the other formats draw the graph by default. Graph nodes are modules (files). An edge means one module uses code defined in another; these are the same edges `kiss check` uses to find `cycle_size` cycles, so any cycle it reports appears in the drawing as a thick arrow (red in `.dot` output). (In Rust, `mod` declarations and `pub use` re-exports are not edges by themselves.)

- `--zoom=1.0` includes every module, `--zoom=0.0` produces one node for the entire codebase, and values in between keep that fraction of the modules. `--num-nodes=N` asks for exactly N nodes. Both merge modules along the module tree, smallest packages first, so each node is a package such as `test_runner.lang_rust`. When a package must be split to meet the target, its smallest children are merged into the sibling they depend on most, and the node is named after its largest members, for example `test_runner.{gate, lang_rust, +2 more}`. Node labels give the number of modules, and edge labels give the number of module dependencies behind each edge. The output is the same on every run.
- The output format follows the file extension: `.md` (Mermaid inside Markdown), `.mmd`/`.mermaid`, `.dot` (Graphviz), or `.txt`. The `.txt` format is a compact adjacency list meant for LLM agents: one line per node, `module: dependency dependency(count)`, sorted.
- Module names and paths are relative to the current directory when possible.
- Mermaid's default limits are 500 edges and 50,000 characters. Above them, `kiss viz` prints a warning that suggests `--level`, `--num-nodes`, or another format.
- `kiss viz` reads `.kissconfig` if it exists but never writes one.

In Rust, a file pulled in with `include!()` is part of the module that includes it, so it is not a separate node: its references count as references made by the including module (or by the inline `mod` that contains the `include!()`).

`kiss stats` also reports `top_level_cycle_size`: files are grouped into top-level modules (in Rust, the first segment of the module path, such as `graph` for `src/graph/orphan.rs`; in Python, the first package level below any package prefix that every module shares), and a cycle between those groups is a tangle between subsystems even when no files form a cycle. It is not enforced unless you set it, e.g. `top_level_cycle_size = 0` under `[python]` or `[rust]`. A violation lists the top-level modules in the cycle and one file-to-file edge for each dependency between them.

![Dependency graph example](images/graph.png)


## kiss rules

You can help your LLM produce rule-following code by adding the output of `kiss rules` (see below) to its context before it starts coding (e.g., in AGENTS.md):
```
FIRST STEP: After the user's first request, before doing anything else, call `kiss rules`
```


The rules that `kiss rules` dumps to stdout are enforced by `kiss check` for static rules and by `kiss test` for time, test-count, and orphan gates. Threshold numbers come from your `.kissconfig`, or from `--config FILE` when you pass that flag. Run `kiss rules` for the live catalog. Example line:

```
RULE: [Python] [positional_args <= 3] positional_args is the maximum number of positional parameters in a Python function definition.
```

Complexity and size maxima print `<= N` because a value equal to the configured maximum is legal.


