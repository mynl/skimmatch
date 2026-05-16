//! Python bindings for `skimmatch`.
//!
//! This crate exposes a small Python extension module backed by the Rust
//! `fuzzy-matcher` crate's `SkimMatcherV2` implementation. The important
//! design choice is that candidate strings live inside Rust after construction:
//! Python passes the full candidate list once, then each query asks Rust to scan
//! and rank that already-owned list.
//!
//! The public Python API currently has two layers:
//!
//! - legacy classes (`FuzzyMatcher`, `FuzzyMatcherMulti`,
//!   `FuzzyMatcherMultiHi`) that preserve the old `rustfuzz` return shapes;
//! - the newer `Matcher.search(...)` API, which returns dictionaries with
//!   result metadata and optional text/highlight fields.
//!
//! Internally both API layers use the same `CoreMatcher`, so behavior stays
//! consistent and future backends can be added in one place.

use fuzzy_matcher::skim::SkimMatcherV2;
use fuzzy_matcher::FuzzyMatcher as SkimMatcherTrait;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;

/// The matching implementation selected for a `CoreMatcher`.
///
/// Only `Skim` exists today. Keeping this enum even while it has a single
/// variant makes the intended extension point explicit: adding a `nucleo` or
/// `frizbee` backend should not require changing the Python-facing classes.
#[derive(Clone, Copy)]
enum BackendKind {
    /// Use `fuzzy_matcher::skim::SkimMatcherV2`.
    Skim,
}

impl BackendKind {
    /// Parse the optional Python `backend=` argument.
    ///
    /// `None` means "use the default backend", which is currently `"skim"`.
    /// A Python `ValueError` is returned for unknown names because bad backend
    /// selection is a user-input problem, not an internal Rust failure.
    fn parse(value: Option<&str>) -> PyResult<Self> {
        match value.unwrap_or("skim") {
            "skim" => Ok(Self::Skim),
            other => Err(PyValueError::new_err(format!(
                "unknown backend '{other}'; expected 'skim'"
            ))),
        }
    }
}

/// Shared Rust-side matcher state.
///
/// This type is deliberately not marked `#[pyclass]`. Python users interact
/// with the wrapper classes below, while those wrappers delegate all real
/// matching work here. Keeping the core private gives us freedom to reorganize
/// the implementation without changing the Python ABI.
struct CoreMatcher {
    /// Candidate strings to scan on every query.
    ///
    /// These are owned by Rust. Construction copies Python strings into this
    /// vector once, then repeated queries avoid re-crossing the Python/Rust
    /// boundary for every candidate.
    candidates: Vec<String>,
    /// Backend selected at construction time.
    backend: BackendKind,
}

impl CoreMatcher {
    /// Build a matcher from Python-provided candidate strings and backend name.
    fn new(candidates: Vec<String>, backend: Option<&str>) -> PyResult<Self> {
        Ok(Self {
            candidates,
            backend: BackendKind::parse(backend)?,
        })
    }

    /// Run one query against the stored candidate list.
    ///
    /// Parameters:
    /// - `query`: the raw query string from Python.
    /// - `top_k`: maximum number of matches to return.
    /// - `multi`: when true, split the query on whitespace and require every
    ///   token to match the candidate.
    /// - `highlights`: when true, ask the backend for matched character
    ///   positions as well as scores.
    ///
    /// The returned `MatchResult` values are already sorted by descending score
    /// and truncated to `top_k`.
    fn query(&self, query: &str, top_k: usize, multi: bool, highlights: bool) -> Vec<MatchResult> {
        match self.backend {
            BackendKind::Skim => {
                // `SkimMatcherV2` is cheap to construct and stateless for our
                // purposes. Keeping it local also makes `CoreMatcher` simpler
                // when more backends are introduced.
                let matcher = SkimMatcherV2::default();
                match_skim(&matcher, &self.candidates, query, top_k, multi, highlights)
            }
        }
    }
}

/// One backend-independent match result.
///
/// The Python wrappers convert this internal shape either into legacy tuples
/// or into the newer dictionary-based result objects.
#[derive(Clone)]
struct MatchResult {
    /// Zero-based index into `CoreMatcher.candidates`.
    index: usize,
    /// Raw backend score. Higher is better.
    score: i64,
    /// Optional character indices suitable for highlighting.
    ///
    /// The indices come from `fuzzy-matcher`. They are byte offsets for ASCII
    /// text and are used here as Python integers without further translation.
    /// This is acceptable for the current smoke tests, but Unicode-heavy UI
    /// highlighting may eventually need a stricter offset policy.
    matches: Option<Vec<usize>>,
}

/// Split a query according to single-token or multi-token matching mode.
///
/// In multi-token mode, every whitespace-separated token must match the same
/// candidate. In single-token mode, the entire query string is passed to the
/// backend unchanged.
fn split_query(query: &str, multi: bool) -> Vec<&str> {
    if multi {
        query.split_whitespace().collect()
    } else {
        vec![query]
    }
}

/// Apply the stable result ordering used by all APIs.
///
/// Results are sorted by score descending. Equal scores are sorted by original
/// candidate index ascending so repeated calls return deterministic output even
/// when the backend gives the same score to multiple candidates.
fn sort_and_truncate(results: &mut Vec<MatchResult>, top_k: usize) {
    results.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.index.cmp(&b.index)));
    results.truncate(top_k);
}

/// Match one query with the `SkimMatcherV2` backend.
///
/// This function contains the only backend-specific scanning loop currently in
/// the crate. It is intentionally written against slices and plain Rust values,
/// so it can be tested or reused without involving PyO3.
///
/// Matching rules:
/// - `top_k == 0` returns no results immediately.
/// - a blank query, or a multi-token query that splits to no tokens, returns no
///   results;
/// - when `multi` is true, all query tokens must match a candidate;
/// - token scores are summed to produce the candidate's final score;
/// - highlight indices are only computed when the caller asks for them, because
///   `fuzzy_indices` does more work than `fuzzy_match`.
fn match_skim(
    matcher: &SkimMatcherV2,
    candidates: &[String],
    query: &str,
    top_k: usize,
    multi: bool,
    highlights: bool,
) -> Vec<MatchResult> {
    if top_k == 0 {
        return Vec::new();
    }

    let tokens = split_query(query, multi);
    // `split_whitespace` returns an empty list for an all-whitespace query.
    // In single-token mode an empty `query` becomes `[""]`. Both cases should
    // produce no matches rather than asking the backend to define empty-query
    // semantics for us.
    if tokens.iter().any(|token| token.is_empty()) {
        return Vec::new();
    }

    let mut results = Vec::new();
    for (index, candidate) in candidates.iter().enumerate() {
        let mut score = 0;
        // Allocate highlight storage only on code paths that will return it.
        let mut match_indices = if highlights { Some(Vec::new()) } else { None };
        let mut matched = true;

        for token in &tokens {
            if highlights {
                // `fuzzy_indices` returns both the score and the matched
                // character positions. It is the right call for UI highlighting
                // but is more expensive than score-only matching.
                if let Some((token_score, indices)) = matcher.fuzzy_indices(candidate, token) {
                    score += token_score;
                    if let Some(all_indices) = &mut match_indices {
                        all_indices.extend(indices);
                    }
                } else {
                    matched = false;
                    break;
                }
            } else if let Some(token_score) = matcher.fuzzy_match(candidate, token) {
                // Score-only path. This avoids collecting and sorting highlight
                // indices when the caller only needs ranking.
                score += token_score;
            } else {
                matched = false;
                break;
            }
        }

        if matched {
            if let Some(indices) = &mut match_indices {
                // Different query tokens can match the same candidate
                // character. Sorting and deduping gives callers a clean
                // highlight list and deterministic output.
                indices.sort_unstable();
                indices.dedup();
            }
            results.push(MatchResult {
                index,
                score,
                matches: match_indices,
            });
        }
    }

    sort_and_truncate(&mut results, top_k);
    results
}

/// Convert internal results into the legacy two-list return shape.
///
/// Python receives `(indices, scores)`, where both lists are aligned by
/// position. This preserves the old `rustfuzz` API.
fn legacy_without_highlights(results: Vec<MatchResult>) -> (Vec<usize>, Vec<i64>) {
    let indices = results.iter().map(|result| result.index).collect();
    let scores = results.iter().map(|result| result.score).collect();
    (indices, scores)
}

/// Convert internal results into the legacy three-list highlight return shape.
///
/// Python receives `(indices, scores, highlights)`. `highlights[n]` belongs to
/// `indices[n]` and `scores[n]`.
fn legacy_with_highlights(results: Vec<MatchResult>) -> (Vec<usize>, Vec<i64>, Vec<Vec<usize>>) {
    let indices = results.iter().map(|result| result.index).collect();
    let scores = results.iter().map(|result| result.score).collect();
    let highlights = results
        .into_iter()
        .map(|result| result.matches.unwrap_or_default())
        .collect();
    (indices, scores, highlights)
}

/// Legacy single-query matcher.
///
/// Python API:
/// `FuzzyMatcher(candidates, backend=None).query(query, top_k) -> (indices, scores)`
///
/// The full query string is sent to the backend as one pattern. Use
/// `FuzzyMatcherMulti` or `Matcher.search(..., multi=True)` when each word in
/// the query should be required separately.
#[pyclass]
struct FuzzyMatcher {
    core: CoreMatcher,
}

#[pymethods]
impl FuzzyMatcher {
    /// Create a legacy single-query matcher.
    ///
    /// Args:
    ///     candidates: Candidate strings to keep in Rust and search repeatedly.
    ///     backend: Optional backend name. Currently only `"skim"` is valid.
    #[new]
    #[pyo3(signature = (candidates, backend = None))]
    fn new(candidates: Vec<String>, backend: Option<&str>) -> PyResult<Self> {
        Ok(Self {
            core: CoreMatcher::new(candidates, backend)?,
        })
    }

    /// Search with the whole query treated as one skim/fzf-style pattern.
    ///
    /// Returns:
    ///     A pair `(indices, scores)`. `indices[i]` is the original candidate
    ///     index for `scores[i]`.
    fn query(&self, query: &str, top_k: usize) -> (Vec<usize>, Vec<i64>) {
        legacy_without_highlights(self.core.query(query, top_k, false, false))
    }
}

/// Legacy multi-token matcher without highlight output.
///
/// Python API:
/// `FuzzyMatcherMulti(candidates, backend=None).query(query, top_k) -> (indices, scores)`
///
/// The query is split on whitespace. Every token must match for a candidate to
/// be returned, and the per-token scores are summed.
#[pyclass]
struct FuzzyMatcherMulti {
    core: CoreMatcher,
}

#[pymethods]
impl FuzzyMatcherMulti {
    /// Create a legacy multi-token matcher.
    ///
    /// Args:
    ///     candidates: Candidate strings to keep in Rust and search repeatedly.
    ///     backend: Optional backend name. Currently only `"skim"` is valid.
    #[new]
    #[pyo3(signature = (candidates, backend = None))]
    fn new(candidates: Vec<String>, backend: Option<&str>) -> PyResult<Self> {
        Ok(Self {
            core: CoreMatcher::new(candidates, backend)?,
        })
    }

    /// Search with all whitespace-separated query tokens required.
    ///
    /// Returns:
    ///     A pair `(indices, scores)`. `indices[i]` is the original candidate
    ///     index for `scores[i]`.
    fn query(&self, query: &str, top_k: usize) -> (Vec<usize>, Vec<i64>) {
        legacy_without_highlights(self.core.query(query, top_k, true, false))
    }
}

/// Legacy multi-token matcher with highlight output.
///
/// Python API:
/// `FuzzyMatcherMultiHi(candidates, backend=None).query(query, top_k)
/// -> (indices, scores, highlights)`
///
/// This is the compatibility class to use when existing code expects
/// rustfuzz-style highlight indices.
#[pyclass]
struct FuzzyMatcherMultiHi {
    core: CoreMatcher,
}

#[pymethods]
impl FuzzyMatcherMultiHi {
    /// Create a legacy multi-token matcher with highlights.
    ///
    /// Args:
    ///     candidates: Candidate strings to keep in Rust and search repeatedly.
    ///     backend: Optional backend name. Currently only `"skim"` is valid.
    #[new]
    #[pyo3(signature = (candidates, backend = None))]
    fn new(candidates: Vec<String>, backend: Option<&str>) -> PyResult<Self> {
        Ok(Self {
            core: CoreMatcher::new(candidates, backend)?,
        })
    }

    /// Search with all whitespace-separated query tokens required.
    ///
    /// Returns:
    ///     A triple `(indices, scores, highlights)`. `highlights[i]` is the
    ///     sorted, deduplicated list of matched character positions for
    ///     `indices[i]`.
    fn query(&self, query: &str, top_k: usize) -> (Vec<usize>, Vec<i64>, Vec<Vec<usize>>) {
        legacy_with_highlights(self.core.query(query, top_k, true, true))
    }
}

/// New structured matcher API.
///
/// Python API:
/// `Matcher(candidates, backend=None).search(...) -> list[dict]`
///
/// Compared with the legacy classes, this API can include candidate text and
/// highlights directly in each result object, which is easier to consume from
/// application code.
#[pyclass]
struct Matcher {
    core: CoreMatcher,
}

#[pymethods]
impl Matcher {
    /// Create a structured matcher.
    ///
    /// Args:
    ///     candidates: Candidate strings to keep in Rust and search repeatedly.
    ///     backend: Optional backend name. Currently only `"skim"` is valid.
    #[new]
    #[pyo3(signature = (candidates, backend = None))]
    fn new(candidates: Vec<String>, backend: Option<&str>) -> PyResult<Self> {
        Ok(Self {
            core: CoreMatcher::new(candidates, backend)?,
        })
    }

    /// Search candidates and return one dictionary per match.
    ///
    /// Args:
    ///     query: Query string. In multi-token mode this is split on whitespace.
    ///     limit: Maximum number of results to return.
    ///     highlights: Include a `"matches"` list in each result.
    ///     include_text: Include the original candidate string as `"text"`.
    ///     multi: Require all whitespace-separated query tokens to match.
    ///
    /// Returns:
    ///     A list of dictionaries sorted by descending score. Every dictionary
    ///     contains `"index"` and `"score"`. Depending on options it may also
    ///     contain `"text"` and `"matches"`.
    #[pyo3(signature = (query, limit = 20, highlights = true, include_text = true, multi = true))]
    fn search(
        &self,
        py: Python<'_>,
        query: &str,
        limit: usize,
        highlights: bool,
        include_text: bool,
        multi: bool,
    ) -> PyResult<Vec<Py<PyDict>>> {
        let results = self.core.query(query, limit, multi, highlights);
        let mut output = Vec::with_capacity(results.len());

        for result in results {
            // Build Python dictionaries at the boundary after all ranking work
            // is complete. This keeps the hot scan loop free of Python object
            // allocation and reference-counting overhead.
            let dict = PyDict::new(py);
            dict.set_item("index", result.index)?;
            dict.set_item("score", result.score)?;
            if include_text {
                dict.set_item("text", &self.core.candidates[result.index])?;
            }
            if highlights {
                dict.set_item("matches", result.matches.unwrap_or_default())?;
            }
            output.push(dict.unbind());
        }

        Ok(output)
    }
}

/// Define the Python extension module `skimmatch._skimmatch`.
///
/// PyO3 calls this function when Python imports the compiled extension. The
/// pure-Python `skimmatch.__init__` file re-exports these classes for users.
#[pymodule]
fn _skimmatch(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<FuzzyMatcher>()?;
    m.add_class::<FuzzyMatcherMulti>()?;
    m.add_class::<FuzzyMatcherMultiHi>()?;
    m.add_class::<Matcher>()?;
    Ok(())
}
