# Temporary Agent Handoff

## Current task

Implement `backend="nucleo"` for `skimmatch`, using the plan that chose
`nucleo-matcher` over `frizbee`.

## Current repo state

The implementation has been started and files are modified:

- `Cargo.toml`: added `nucleo-matcher = "0.3.1"`.
- `Cargo.lock`: cargo resolved and added `nucleo-matcher`, `memchr`, and
  `unicode-segmentation`.
- `src/lib.rs`: added `BackendKind::Nucleo`, a `Candidate` wrapper, nucleo
  matching functions, and `Matcher.search` text access through `Candidate`.
- `tests/test_skimmatch.py`: changed the invalid-backend test to use
  `"bad-backend"` and added nucleo backend tests.
- `README.md`: updated backend documentation to mention `"skim"` and
  `"nucleo"`.
- `uv.lock`: modified by previous `uv` activity.

`cargo check` passed after allowing network access:

```text
cargo check
Finished `dev` profile [unoptimized + debuginfo]
```

## Environment problem encountered

The shell had Conda active:

```text
CONDA_PREFIX = C:\Users\steve\miniconda3\envs\working313
python.exe   = C:\Users\steve\miniconda3\envs\working313\python.exe
maturin.exe  = C:\Users\steve\miniconda3\envs\working313\Scripts\maturin.exe
```

At the same time, `uv run maturin develop` used the project `.venv` and built
for CPython 3.14:

```text
Found CPython 3.14 at C:\S\TELOS\Rust\skimmatch\.venv\Scripts\python.exe
```

This left two local extension builds:

```text
python/skimmatch/_skimmatch.cp313-win_amd64.pyd  # old, only supports "skim"
python/skimmatch/_skimmatch.cp314-win_amd64.pyd  # new, supports "nucleo"
```

Direct import with `.venv\Scripts\python.exe` confirmed `backend="nucleo"`
works:

```text
FuzzyMatcher(['abc'], backend='nucleo').query('a', 1) -> ([0], [36])
```

But `uv run pytest ...` still failed because it imported the stale CPython 3.13
extension, which reported:

```text
ValueError: unknown backend 'nucleo'; expected 'skim'
```

## Recommended restart procedure

Best option: restart the terminal with Conda deactivated, then work only through
`uv`/the project `.venv`.

In the new shell, confirm there is no Conda environment:

```powershell
Get-ChildItem Env:CONDA_PREFIX,Env:CONDA_DEFAULT_ENV,Env:CONDA_SHLVL -ErrorAction SilentlyContinue
```

This should print nothing.

Then run:

```powershell
cd C:\S\TELOS\Rust\skimmatch
$env:UV_CACHE_DIR = "$PWD\.uv-cache"
uv run maturin develop
uv run python -c "from skimmatch import FuzzyMatcher; print(FuzzyMatcher(['abc'], backend='nucleo').query('a', 1))"
uv run pytest tests/test_skimmatch.py -q
cargo fmt --check
cargo check
```

If `uv run pytest` still imports the wrong extension, inspect:

```powershell
uv run python -c "import sys, skimmatch, skimmatch._skimmatch as m; print(sys.executable); print(sys.version); print(skimmatch.__file__); print(m.__file__)"
```

## Cleanup option

Once the intended Python version is chosen, remove or rebuild the stale `.pyd`
for the other version. Do not keep an old `_skimmatch.cp313-win_amd64.pyd` next
to a new `_skimmatch.cp314-win_amd64.pyd` if tests may run under both Python
versions.

## Next implementation checks

After the environment is clean, run the tests. If nucleo tests fail on ranking
rather than import errors, inspect the actual top results and adjust tests only
to reflect legitimate nucleo ranking differences, not to hide backend bugs.

