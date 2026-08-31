# skimmatch

Adds to `V:\dev\CLAUDE.md` (house rules). Project detail only — see **Deltas** at the foot.

An in-process fzf/skim-style fuzzy finder for Python, implemented in Rust (PyO3, built by
maturin). Candidates are handed to Rust once; each query scans and ranks them there and returns
only the top-k with indices, scores, and optional highlight positions. The query is treated as an
**abbreviation** (`fs sf 2011` finds `Follmer and Schied, Stochastic Finance, 2011`): word
boundaries, consecutive and early matches are rewarded. It is *not* an edit-distance library —
typo correction, record linkage, and RapidFuzz-style ratios are non-goals. Published to PyPI as
`skimmatch`; consumers on this machine are archivum and querexfuzz (both via PyPI).

Successor to `rustfuzz` (name retired 2026; the legacy `FuzzyMatcher*` classes keep its return
shapes).

## Commands

```
uv sync                    # venv + lock; compiles the extension via maturin
uv run maturin develop     # recompile into the venv after editing src/lib.rs (target/ in checkout)
uv run pytest              # tests/test_skimmatch.py
uv build                   # wheel (compiled) + sdist into dist/
cargo fmt --check          # Rust formatting
```

## Publishing

Steve publishes; Claude prepares. Once per machine, create a PyPI API token and store it as
`UV_PUBLISH_TOKEN` in the user environment (never in the repo). Per release, bump the version in
**both** `pyproject.toml` and `Cargo.toml` (see Deltas), then:

```
uv build
uv publish
```

`.python-version` pins the venv to 3.13, so the wheel is `cp313-win_amd64`; for another interpreter
run `uv run --python 3.14 maturin build --release` (wheels land in `target/wheels/`). Other
platforms build from the sdist, which needs a Rust toolchain on the installing machine.

## Architecture

| File | Role |
|---|---|
| `src/lib.rs` | The whole extension: `CoreMatcher` with a private backend enum (`skim`, `nucleo`, `frizbee`), the `Matcher.search()` API, and the legacy `FuzzyMatcher`, `FuzzyMatcherMulti`, `FuzzyMatcherMultiHi` classes |
| `python/skimmatch/__init__.py` | Re-exports and `__version__` from package metadata |
| `tests/test_skimmatch.py` | API, ranking, highlight, and backend tests |

Backends: `nucleo` (default, fzf scoring via `nucleo-matcher`), `skim` (`fuzzy-matcher`'s
`SkimMatcherV2`, the compatibility path), `frizbee` (SIMD Smith-Waterman, typo-tolerant, byte-level
so Unicode highlight offsets need care — treat as experimental). Never call Rust once per
candidate from Python; bulk in, top-k out.

## Deltas from house rules

- **Build backend is maturin**, not hatchling: required to compile the Rust extension.
- **Layout is `python/` + `src/`**, not `src/PACKAGE`: `python/skimmatch/` holds the Python
  package, `src/lib.rs` the crate, as maturin's `python-source` layout expects.
- **Version lives in two places**, kept equal by hand: `pyproject.toml` (what maturin and PyPI
  read) and `Cargo.toml` (which propagates to `Cargo.lock` on build). The crate is not published
  to crates.io, so drift is harmless but untidy; bump both together.
- Compiled `*.pyd` files for several Python versions may sit in `python/skimmatch/`; they are
  ignored and come from parallel debugging environments — not cleanup targets.
