# Agent Notes For `rustfuzz` Evolution

## Context

The current project is a Python package with a Rust extension, based `rustfuzz`, at `https://github.com/mynl/rustfuzz`. Please read and digest this old repo - it is very straightforward.

The old name, rustfuzz, is now considered misleading because `fuzz` usually suggests general-purpose fuzzy string matching: Levenshtein distance, token ratios, record linkage, typo correction, and dirty-data matching. The actual project is closer to an in-process fzf/skim-style fuzzy finder for Python.

The current rustfuzz implementation wraps the Rust `fuzzy-matcher` crate, specifically `SkimMatcherV2`. It exposes Python-facing matchers for candidate selection, including multi-token matching and highlight indices. The package scans candidates, scores matches, sorts by score, and returns top matches. The intended use case is interactive selection over references, filenames, titles, authors, and other structured labels, especially in the `archivum` ecosystem.

## Core Conceptual Distinction

There are two different problems that are often both called fuzzy matching.

fzf/skim-style matching treats the query as an abbreviation. The query characters must appear in the candidate in order, and good alignments are rewarded. Good matches occur at word boundaries, camel-case transitions, early in the string, consecutively, and compactly. This is ideal for interactive selection, where a user types abbreviations like `fs sf 2011` to find `Follmer and Schied, Stochastic Finance, 2011`.

Levenshtein/RapidFuzz-style matching treats one string as a corrupted or misspelled version of another. It is excellent for typos, OCR noise, deduplication, record linkage, token reordering, and dirty string comparison. It is not the same problem as fzf-style abbreviation matching.

The project should position itself clearly as an in-process fzf/skim-style abbreviation matcher for Python, not as a general edit-distance fuzzy matching library.

## Naming Direction

The current name `rustfuzz` is a poor long-term name for three reasons.

First, PyPI already has a package named `rustfuzz`. Second, the name suggests a generic fuzzy matching toolkit, similar to RapidFuzz or Levenshtein wrappers. Third, it describes the implementation language rather than the user-facing purpose.

The preferred new name is:

```text
skimmatch
```

Rationale: it hints at the skim/fzf lineage, says what the package does, avoids claiming to be fzf itself, and avoids the broader `fuzz` ambiguity.

Suggested packaging layout:

```text
PyPI project: skimmatch
Python import: skimmatch
Rust crate/module: internal, or skimmatch-core if separated
Optional CLI: skimmatch
```

Avoid names like `pyfzf`, `PyFzf`, or `fzfmatch` if the package does not wrap the actual `fzf` executable or precisely implement fzf behavior. Avoid `rustfuzz` and probably avoid names ending in plain `fuzz`.

Suggested description:

```text
skimmatch is an in-process fzf/skim-style fuzzy finder for Python, implemented in Rust. It is designed for ranked abbreviation matching over candidate strings, with match indices for highlighting.
```

## Current Backend

The original backend, `SkimMatcherV2` from the Rust `fuzzy-matcher` crate, is a sensible compatibility implementation. It is fzf-like in spirit, simple to call, and useful for Python bindings because it returns scores and match indices.

The project should keep this backend for compatibility, but treat it as one backend among several rather than as the whole design. The current default backend is `nucleo`.

Suggested backend name:

```text
backend="skim"
```

## Modernization Idea: Pluggable Backends

The best architectural direction is to make the Rust matching core pluggable while keeping a stable Python API. The public API should express behavior, not the underlying Rust crate.

Sketch:

```python
matcher = Matcher(candidates, backend="nucleo")
results = matcher.search("fs sf 2011", limit=20)
```

Potential backends:

```text
backend="skim"      # SkimMatcherV2 backend; stable compatibility path
backend="nucleo"    # modern fzf-like default backend
backend="frizbee"   # experimental fast and typo-tolerant backend
```

Important design principle: do not call Rust once per candidate from Python. Python should send candidates to Rust in bulk, Rust should scan/rank internally, and Python should receive only the top-k results with candidate indices, scores, and optional highlight positions.

## Backend Candidate: nucleo

`nucleo` is the strongest candidate for the next backend and likely the best future default.

It is used in the modern Rust fuzzy-finder ecosystem, including Helix-related tooling. It is designed for the same broad use case as fzf and skim. It reportedly uses fzf's scoring system and implements a Smith-Waterman-style algorithm more faithfully than fzf's one-matrix variant.

There are two crates to distinguish:

```text
nucleo          high-level, managed, parallel picker/search engine
nucleo-matcher  lower-level matcher core
```

For this package, Codex should investigate whether `nucleo` or `nucleo-matcher` is the correct integration point. The low-level matcher may be sufficient for batch matching, but the high-level crate may handle candidate injection, parallelism, cancellation, and incremental query updates better.

`nucleo` is closest to fzf in expected feel. Since the user finds fzf "kinda magical," this backend deserves priority over more generic fuzzy-matching approaches.

## Backend Candidate: frizbee

`frizbee` is an interesting experimental backend. It is a SIMD fuzzy matcher based on Smith-Waterman with affine gaps, similar to fzf/fzy-style sequence alignment. It supports typo-resistant matching by allowing insertion, deletion, and substitution-like behavior.

That means `frizbee` may bridge two worlds: fzf-style abbreviation matching and typo-tolerant fuzzy matching. It may be very fast, possibly faster than fzf, skim, or nucleo in some benchmarks.

However, there is an important caveat: it appears to operate at the byte level and ignore Unicode. That may be awkward for bibliography/reference matching, author names, accents, and LaTeX-cleaned strings. If used, the package may need an explicit normalization layer and careful mapping from normalized-byte match offsets back to original Python string indices for highlighting.

Suggested backend name:

```text
backend="frizbee"
```

Treat as experimental until Unicode, highlighting, and ranking behavior are evaluated.

## Algorithmic Expectations

The package should be optimized for abbreviation-style candidate selection, not general string similarity.

Good fzf-style behavior includes rewards for:

- word-boundary matches;
- camel-case or punctuation-separated transitions;
- consecutive query-character matches;
- compact alignments;
- early matches;
- matching all whitespace-separated query tokens;
- useful highlight indices for UI display.

Poor behavior to avoid:

- treating a short abbreviation as a bad edit-distance match against a long title;
- ranking only by Levenshtein-like similarity;
- losing highlight information;
- returning opaque scores with no stable ordering behavior;
- making users install or shell out to the external `fzf` executable.

## Potential API Direction

A good API should support preloaded candidate sets and fast repeated queries.

Possible direction:

```python
from skimmatch import Matcher

matcher = Matcher(candidates, backend="nucleo")
results = matcher.search("fs sf 2011", limit=20, highlights=True)
```

Result objects should probably include:

```text
index       original candidate index
score       backend score, normalized or raw but documented
text        optional candidate text, or omit to avoid copying
matches     highlight positions in original string indices
backend     optional backend/debug field
```

For `archivum`, candidate rows may correspond to structured fields rather than one string. A future field-aware matcher could score fields separately:

```text
author > title > journal > year
```

But the initial modernization should preserve the simple list-of-strings model.

## Compatibility And Migration

## Versioning

When implementing a new public feature, backend, API behavior, or otherwise
meaningful user-facing change, bump the package version appropriately in all
version-bearing project files before finishing. For this mixed Rust/Python
package, that currently means keeping `Cargo.toml`, `Cargo.lock`,
`pyproject.toml`, and `uv.lock` in sync.

Use semantic versioning judgment:

- patch version for fixes and documentation-only release notes;
- minor version for new backends, new API options, or compatible feature
  additions;
- major version for breaking API or behavior changes.

Do not treat local ignored Python extension builds for other Python versions as
cleanup targets unless the user explicitly asks. They may be from parallel
debugging environments.

Recommended first steps for Codex:

1. Review the current Rust/Python interface and identify where `SkimMatcherV2` is hard-coded.
2. Introduce a backend abstraction internally, initially with only the existing skim backend.
3. Preserve current behavior and tests.
4. Add `nucleo` as a second backend behind `backend="nucleo"`.
5. Benchmark `skim` versus `nucleo` on representative candidate lists.
6. Investigate `frizbee` only after `nucleo` is working.
7. Plan a package rename from `rustfuzz` to `skimmatch`, keeping backward-compatible aliases only if worthwhile.

## Benchmarking Suggestions

Benchmarks should reflect real interactive use rather than synthetic pairwise string similarity.

Use candidate sets such as:

- bibliography entries;
- filenames;
- author-title-year strings;
- Python symbols or CLI command names;
- mixed long and short labels.

Queries should include abbreviation-style inputs:

```text
fs sf
kska
rf cat
jst risk sharing
wang distortion
arch ref
```

Measure:

```text
cold construction time
query time over N candidates
top-k extraction time
highlight extraction time
ranking quality by eyeballing top 10
Unicode/accent behavior
multi-token behavior
memory use
```

For Python usability, query time over preloaded candidates matters more than one-off matching speed.

## Non-Goals

Do not turn the package into a RapidFuzz replacement. Do not prioritize Levenshtein, token-sort ratios, BM25, or embeddings in this package unless they are explicitly secondary/fallback modes. Those are useful tools, but they solve a different problem.

Do not require the external `fzf` executable. The point of the package is an in-process matcher usable inside Python applications, web apps, TUIs, and CLIs.

Do not make the Rust implementation language the main brand. The user-facing value is fast, ranked, highlightable abbreviation matching.
