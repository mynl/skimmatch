# Changelog

Notable changes to skimmatch. Keep a Changelog form; versions follow `project.version` in
`pyproject.toml`, mirrored in `Cargo.toml`. History before 0.3.1 is not reconstructed;
0.3.0 (unpublished) added the `nucleo` and `frizbee` backends and multithreading.

## [0.3.1] - 2026-08-31

### Changed

- Migrated to DOOB: the Rust build directory is `target/` in the checkout; the two helper
  scripts that redirected it to a user-profile path are gone (`uv run maturin develop` and
  `uv build` are the commands).
- Author metadata corrected; `LICENSE` file added and declared in PEP 639 form.
- Debug-symbol file (`_skimmatch.pdb`) untracked; `.gitignore` brought to the house standard.

### Added

- `CLAUDE.md` (absorbing the design notes from `agent.md`, now deleted), `CHANGELOG.md`, and
  `dev/plan-0.3.1-doob-migration.md`.
