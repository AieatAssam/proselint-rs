# Proselint Rust

A native Rust implementation of [Proselint](https://github.com/amperser/proselint), the English prose linter. This repository contains the Rust crate and CLI; the original project and its Python package remain at [amperser/proselint](https://github.com/amperser/proselint).

The functional Rust CLI conversion is complete for the verified Unix scope against pinned Proselint 0.16.0: all 106 unique registered rule paths are implemented, and the release gate passes **1,560/1,560 accepted cases across 158 capabilities**. Two oracle-smoke cases are excluded, and documented Python runtime-identity and platform differences remain. See the [compatibility status](rust/docs/COMPATIBILITY.md) for scope and limits.

## Build and run

Build the Rust CLI from the crate manifest:

```sh
cargo build --release --manifest-path rust/Cargo.toml
```

The binary is named `proselint-rs`. `--help` prints `proselint` deliberately for upstream CLI parity. Without a configuration file, the CLI uses its bundled defaults. To override them, save a JSON configuration such as this as `proselint.json` to enable the `misc.suddenly` rule:

```json
{
  "max_errors": 1000,
  "checks": {
    "misc": {
      "suddenly": true
    }
  }
}
```

Then run it on a file:

```sh
./rust/target/release/proselint-rs check --config proselint.json --output-format json text.md
```

The Rust library crate is `proselint_rs`, defined alongside the CLI in [`rust/Cargo.toml`](rust/Cargo.toml). Its library API is currently unstable; the CLI is the primary complete interface.

## Benchmarks

Paired fresh-process CLI measurements against pinned Python Proselint `0.16.0` on Linux `x86_64` (25 paired samples per workload after 3 warmups, with exact live output parity verified beforehand; combined selected-rule profile enabling `misc.suddenly` and `psychology.p_equals_zero`):

| Workload | Input | Python median | Rust median | Median speedup |
| --- | ---: | ---: | ---: | ---: |
| Small authored positive | 82 B | 199.75 ms | 4.75 ms | **42.05×** |
| Ordinary generated prose | 9,280 B | 211.80 ms | 7.45 ms | **28.43×** |
| Dense generated triggers | 6,400 B | 262.53 ms | 15.36 ms | **17.10×** |

In an earlier isolated `misc.suddenly` comparison that also measured repeated in-memory scans (1,000 scans per sample, excluding process startup), Rust ran **7.21×–10.93× faster** in-memory and **17.23×–55.11× faster** end-to-end via the CLI.

> **Scope note:** These figures measure selected-rule workloads on one Linux host and do not claim a universal or full default-config speedup. See [Python and Rust benchmark results](rust/docs/BENCHMARKS.md) for full methodology, IQRs, and evidence hashes.

## Rust version: advantages and disadvantages

### Advantages

- **Much faster CLI startup and execution:** Eliminates Python interpreter and import overhead (~4.8 ms vs. ~200 ms on small inputs), making it well suited for editor save hooks, pre-commit checks, and CI pipelines.
- **Zero-runtime deployment:** Compiles to a single standalone native binary with no Python interpreter, virtual environment, or `google-re2` C++ extension setup required.
- **High Unix CLI parity:** Implements all 106 unique registered Proselint `0.16.0` rule paths, backed by a 1,560-case differential test gate against the pinned Python oracle and 971 Rust tests.
- **Predictable performance and safety:** Uses cached linear-time regexes (`LazyLock`) and stack-safe JSON config parsing (`serde_stacker`) to avoid catastrophic backtracking and recursion overflows.

### Disadvantages

- **Tracks a specific upstream release:** Targets Proselint `0.16.0`; new upstream checks or rule changes must be ported rather than inherited automatically.
- **CLI-first (unstable library API, no Python plugins):** The `proselint_rs` crate API is not yet stabilized, and Python-native integrations, web apps, or custom Python checks cannot load directly into the Rust binary.
- **Platform and edge-case limits:** Verified on Unix (Linux/macOS); Windows signal handling and Windows per-file glob parity are unverified, and a few Python runtime-identity details (`--version` format, Python version metadata in JSON, demo file path) intentionally differ. See [compatibility status](rust/docs/COMPATIBILITY.md).
- **Recent Rust toolchain needed to build from source:** Requires Rust edition 2024 (`rust-version = "1.99"`).

## Project information

- [Compatibility status](rust/docs/COMPATIBILITY.md)
- [Pinned Python baseline](rust/docs/BASELINE.md)
- [Python and Rust benchmark results](rust/docs/BENCHMARKS.md)
- [License](LICENSE.md)

For the original Python package, its integrations, and its full documentation, visit [the upstream Proselint project](https://github.com/amperser/proselint).
