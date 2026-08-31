# Plan 0.3.1: migrate skimmatch to DOOB

Per-project record for the tree-level plan `V:\dev\dev\plan-doob-migration.md`, which holds the
goal, the 19-step checklist, and the decisions. This file records what was found and done here.

## Found (2026-08-31)

- Tree clean, in sync with `mynl/skimmatch` (`master`). Every file, including `.git/`, carried
  the Windows read-only attribute from the snapshot copy; cleared with `attrib -R /S /D`.
- The lightest of the four: `uv.lock`, `[dependency-groups] dev`, and `__version__` via
  `importlib.metadata` were already in place.
- `build-local.ps1` and `dev.ps1` set `CARGO_TARGET_DIR` to a path under the user profile (the
  old synced-tree workaround) before running `uv build` / `uv run maturin develop`.
- Tracked junk: `python/skimmatch/_skimmatch.pdb` (7.9 MB debug symbols). Untracked: a stray
  `.uv-cache/` holding editable-install pointers for archivum, `*.sublime-*`.
- No `LICENSE` file although metadata said MIT. Author was `TELOS`. `agent.md` held the design
  brief from the rustfuzz → skimmatch rewrite.
- Local 0.3.0 is ahead of PyPI (0.2.1) and unpublished.

## Done

- [git] `.pdb` untracked; both `.ps1` scripts, `agent.md`, `.uv-cache/`, `*.sublime-*` removed;
  `.gitignore` replaced with the house standard plus `target/`, `*.so`, `*.pyd`, `*.pdb`.
- [paths] None remain (the scripts were the only carriers).
- [pyproject] Author `Stephen J. Mildenhall <steve@mynl.com>`; `license = "MIT"` with
  `license-files = ["LICENSE"]`; version 0.3.1 in `pyproject.toml`, `Cargo.toml`, `Cargo.lock`.
  Build backend stays maturin.
- [env + build] `uv sync`, `uv run maturin develop`, `uv build` with `target/` in the checkout;
  `uv run pytest` green.
- [docs] `CLAUDE.md`, `CHANGELOG.md`, this plan. README untouched (nothing it says is false).
- [close] Bumped 0.3.0 → 0.3.1, one commit.

## Open

- Publish 0.3.1 to PyPI (step 19, Steve). archivum and querexfuzz currently resolve 0.2.1 from
  PyPI, so they do not yet see the `nucleo`/`frizbee` backends or `Matcher.search()`.
- The `frizbee` backend is byte-level; Unicode highlight offsets are not verified.
