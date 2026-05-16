use fuzzy_matcher::skim::SkimMatcherV2;
use fuzzy_matcher::FuzzyMatcher as SkimMatcherTrait;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;

#[derive(Clone, Copy)]
enum BackendKind {
    Skim,
}

impl BackendKind {
    fn parse(value: Option<&str>) -> PyResult<Self> {
        match value.unwrap_or("skim") {
            "skim" => Ok(Self::Skim),
            other => Err(PyValueError::new_err(format!(
                "unknown backend '{other}'; expected 'skim'"
            ))),
        }
    }
}

struct CoreMatcher {
    candidates: Vec<String>,
    backend: BackendKind,
}

impl CoreMatcher {
    fn new(candidates: Vec<String>, backend: Option<&str>) -> PyResult<Self> {
        Ok(Self {
            candidates,
            backend: BackendKind::parse(backend)?,
        })
    }

    fn query(&self, query: &str, top_k: usize, multi: bool, highlights: bool) -> Vec<MatchResult> {
        match self.backend {
            BackendKind::Skim => {
                let matcher = SkimMatcherV2::default();
                match_skim(&matcher, &self.candidates, query, top_k, multi, highlights)
            }
        }
    }
}

#[derive(Clone)]
struct MatchResult {
    index: usize,
    score: i64,
    matches: Option<Vec<usize>>,
}

fn split_query(query: &str, multi: bool) -> Vec<&str> {
    if multi {
        query.split_whitespace().collect()
    } else {
        vec![query]
    }
}

fn sort_and_truncate(results: &mut Vec<MatchResult>, top_k: usize) {
    results.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.index.cmp(&b.index)));
    results.truncate(top_k);
}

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
    if tokens.iter().any(|token| token.is_empty()) {
        return Vec::new();
    }

    let mut results = Vec::new();
    for (index, candidate) in candidates.iter().enumerate() {
        let mut score = 0;
        let mut match_indices = if highlights { Some(Vec::new()) } else { None };
        let mut matched = true;

        for token in &tokens {
            if highlights {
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
                score += token_score;
            } else {
                matched = false;
                break;
            }
        }

        if matched {
            if let Some(indices) = &mut match_indices {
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

fn legacy_without_highlights(results: Vec<MatchResult>) -> (Vec<usize>, Vec<i64>) {
    let indices = results.iter().map(|result| result.index).collect();
    let scores = results.iter().map(|result| result.score).collect();
    (indices, scores)
}

fn legacy_with_highlights(results: Vec<MatchResult>) -> (Vec<usize>, Vec<i64>, Vec<Vec<usize>>) {
    let indices = results.iter().map(|result| result.index).collect();
    let scores = results.iter().map(|result| result.score).collect();
    let highlights = results
        .into_iter()
        .map(|result| result.matches.unwrap_or_default())
        .collect();
    (indices, scores, highlights)
}

#[pyclass]
struct FuzzyMatcher {
    core: CoreMatcher,
}

#[pymethods]
impl FuzzyMatcher {
    #[new]
    #[pyo3(signature = (candidates, backend = None))]
    fn new(candidates: Vec<String>, backend: Option<&str>) -> PyResult<Self> {
        Ok(Self {
            core: CoreMatcher::new(candidates, backend)?,
        })
    }

    fn query(&self, query: &str, top_k: usize) -> (Vec<usize>, Vec<i64>) {
        legacy_without_highlights(self.core.query(query, top_k, false, false))
    }
}

#[pyclass]
struct FuzzyMatcherMulti {
    core: CoreMatcher,
}

#[pymethods]
impl FuzzyMatcherMulti {
    #[new]
    #[pyo3(signature = (candidates, backend = None))]
    fn new(candidates: Vec<String>, backend: Option<&str>) -> PyResult<Self> {
        Ok(Self {
            core: CoreMatcher::new(candidates, backend)?,
        })
    }

    fn query(&self, query: &str, top_k: usize) -> (Vec<usize>, Vec<i64>) {
        legacy_without_highlights(self.core.query(query, top_k, true, false))
    }
}

#[pyclass]
struct FuzzyMatcherMultiHi {
    core: CoreMatcher,
}

#[pymethods]
impl FuzzyMatcherMultiHi {
    #[new]
    #[pyo3(signature = (candidates, backend = None))]
    fn new(candidates: Vec<String>, backend: Option<&str>) -> PyResult<Self> {
        Ok(Self {
            core: CoreMatcher::new(candidates, backend)?,
        })
    }

    fn query(&self, query: &str, top_k: usize) -> (Vec<usize>, Vec<i64>, Vec<Vec<usize>>) {
        legacy_with_highlights(self.core.query(query, top_k, true, true))
    }
}

#[pyclass]
struct Matcher {
    core: CoreMatcher,
}

#[pymethods]
impl Matcher {
    #[new]
    #[pyo3(signature = (candidates, backend = None))]
    fn new(candidates: Vec<String>, backend: Option<&str>) -> PyResult<Self> {
        Ok(Self {
            core: CoreMatcher::new(candidates, backend)?,
        })
    }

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

#[pymodule]
fn _skimmatch(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<FuzzyMatcher>()?;
    m.add_class::<FuzzyMatcherMulti>()?;
    m.add_class::<FuzzyMatcherMultiHi>()?;
    m.add_class::<Matcher>()?;
    Ok(())
}
