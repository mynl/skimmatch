# skimmatch

`skimmatch` is an in-process fzf/skim-style fuzzy finder for Python,
implemented in Rust. It is designed for ranked abbreviation matching over
candidate strings, with match indices for highlighting.

The first backend is `backend="skim"`, using `SkimMatcherV2` from the Rust
`fuzzy-matcher` crate. The public API is structured so additional backends can
be added without changing the Python-facing matcher classes.
