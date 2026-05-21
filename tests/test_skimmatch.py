from importlib.metadata import version

import pytest

import skimmatch
from skimmatch import FuzzyMatcher, FuzzyMatcherMulti, FuzzyMatcherMultiHi, Matcher


CANDIDATES = [
    "Follmer and Schied, Stochastic Finance, 2011",
    "Mildenhall-Major pricing insurance risk theory practice",
    "Wang distortion risk measures",
    "Archive reference catalogue",
    "Completely unrelated title",
]


def test_version_comes_from_package_metadata():
    assert skimmatch.__version__ == version("skimmatch")


def test_single_matcher_returns_legacy_shape_and_respects_limit():
    matcher = FuzzyMatcher(CANDIDATES)

    indices, scores = matcher.query("sf", 1)

    assert isinstance(indices, list)
    assert isinstance(scores, list)
    assert len(indices) == len(scores) == 1
    assert indices[0] == 0


def test_multi_matcher_requires_all_tokens():
    matcher = FuzzyMatcherMulti(CANDIDATES)

    indices, scores = matcher.query("pricing insurance", 10)

    assert indices == [1]
    assert len(scores) == 1


def test_multi_hi_returns_legacy_shape():
    matcher = FuzzyMatcherMultiHi(CANDIDATES)

    indices, scores, highlights = matcher.query("pricing insurance", 10)

    assert indices == [1]
    assert len(scores) == 1
    assert len(highlights) == 1
    assert all(isinstance(index, int) for index in highlights[0])


def test_multi_hi_highlights_are_sorted_and_deduped():
    matcher = FuzzyMatcherMultiHi(["alpha alpha"])

    _, _, highlights = matcher.query("aa aa", 1)

    assert highlights[0] == sorted(highlights[0])
    assert len(highlights[0]) == len(set(highlights[0]))


def test_scores_are_descending():
    matcher = FuzzyMatcher(CANDIDATES)

    _, scores = matcher.query("risk", 10)

    assert scores == sorted(scores, reverse=True)


def test_top_k_zero_returns_empty_lists():
    matcher = FuzzyMatcherMultiHi(CANDIDATES)

    assert matcher.query("risk", 0) == ([], [], [])


def test_unknown_backend_raises_value_error():
    with pytest.raises(ValueError, match="unknown backend"):
        FuzzyMatcher(CANDIDATES, backend="bad-backend")


def test_threads_must_be_positive():
    with pytest.raises(ValueError, match="threads must be at least 1"):
        Matcher(CANDIDATES, backend="nucleo", threads=0)


def test_nucleo_threaded_results_match_single_threaded_results():
    candidates = [
        f"{author}, {topic} risk finance catalogue entry {year}"
        for year in range(1990, 2030)
        for author in ["Follmer", "Schied", "Wang", "Mildenhall"]
        for topic in ["stochastic", "insurance", "distortion", "archive"]
    ]

    single = Matcher(candidates, backend="nucleo", threads=1)
    threaded = Matcher(candidates, backend="nucleo", threads=4)

    assert threaded.search("wang distortion", limit=12) == single.search(
        "wang distortion", limit=12
    )


def test_frizbee_threaded_results_match_single_threaded_results():
    candidates = [
        f"{author}, {topic} risk finance catalogue entry {year}"
        for year in range(1990, 2030)
        for author in ["Follmer", "Schied", "Wang", "Mildenhall"]
        for topic in ["stochastic", "insurance", "distortion", "archive"]
    ]

    single = Matcher(candidates, backend="frizbee", threads=1)
    threaded = Matcher(candidates, backend="frizbee", threads=4)

    assert threaded.search("wang distortion", limit=12) == single.search(
        "wang distortion", limit=12
    )


def test_matcher_search_returns_structured_results():
    matcher = Matcher(CANDIDATES)

    results = matcher.search("wang distortion", limit=5, highlights=True, include_text=True)

    assert results[0]["index"] == 2
    assert results[0]["text"] == CANDIDATES[2]
    assert isinstance(results[0]["score"], int)
    assert isinstance(results[0]["matches"], list)


def test_matcher_search_can_omit_text_and_highlights():
    matcher = Matcher(CANDIDATES)

    results = matcher.search("risk", limit=1, highlights=False, include_text=False)

    assert "index" in results[0]
    assert "score" in results[0]
    assert "text" not in results[0]
    assert "matches" not in results[0]


def test_unicode_smoke_case_with_varied_titles():
    candidates = [
        "Buhlmann, Mathematical Methods in Risk Theory",
        "Bühlmann, Mathematical Methods in Risk Theory",
        "Cramér, Collective Risk Theory",
        "Embrechts, Klüppelberg, and Mikosch, Modelling Extremal Events",
        "Mildenhall and Major, Pricing Insurance Risk",
        "Delbaen, Coherent Risk Measures on General Probability Spaces",
        "Kaas, Goovaerts, Dhaene, and Denuit, Modern Actuarial Risk Theory",
        "Café pricing notes for insurance examples",
    ]
    matcher = FuzzyMatcherMultiHi(candidates)

    indices, _, highlights = matcher.query("risk theory", 5)

    assert indices
    assert highlights[0]


def test_nucleo_single_matcher_returns_legacy_shape():
    matcher = FuzzyMatcher(CANDIDATES, backend="nucleo")

    indices, scores = matcher.query("sf", 1)

    assert isinstance(indices, list)
    assert isinstance(scores, list)
    assert len(indices) == len(scores) == 1
    assert indices[0] == 0


def test_nucleo_multi_matcher_requires_all_tokens():
    matcher = FuzzyMatcherMulti(CANDIDATES, backend="nucleo")

    indices, scores = matcher.query("pricing insurance", 10)

    assert indices == [1]
    assert len(scores) == 1


def test_nucleo_multi_hi_highlights_are_sorted_and_deduped():
    matcher = FuzzyMatcherMultiHi(["alpha alpha"], backend="nucleo")

    _, _, highlights = matcher.query("aa aa", 1)

    assert highlights[0] == sorted(highlights[0])
    assert len(highlights[0]) == len(set(highlights[0]))


def test_nucleo_search_can_omit_text_and_highlights():
    matcher = Matcher(CANDIDATES, backend="nucleo")

    results = matcher.search("risk", limit=1, highlights=False, include_text=False)

    assert "index" in results[0]
    assert "score" in results[0]
    assert "text" not in results[0]
    assert "matches" not in results[0]


def test_nucleo_search_finds_expected_top_candidate():
    matcher = Matcher(CANDIDATES, backend="nucleo")

    results = matcher.search("wang distortion", limit=5, highlights=True, include_text=True)

    assert results[0]["index"] == 2
    assert results[0]["text"] == CANDIDATES[2]
    assert isinstance(results[0]["score"], int)
    assert isinstance(results[0]["matches"], list)


def test_nucleo_unicode_smoke_case_with_highlights():
    candidates = [
        "Buhlmann, Mathematical Methods in Risk Theory",
        "Bühlmann, Mathematical Methods in Risk Theory",
        "Cramér, Collective Risk Theory",
        "Café pricing notes for insurance examples",
    ]
    matcher = FuzzyMatcherMultiHi(candidates, backend="nucleo")

    indices, _, highlights = matcher.query("risk theory", 5)

    assert indices
    assert highlights[0]


def test_frizbee_single_matcher_returns_legacy_shape():
    matcher = FuzzyMatcher(CANDIDATES, backend="frizbee")

    indices, scores = matcher.query("wang", 1)

    assert isinstance(indices, list)
    assert isinstance(scores, list)
    assert len(indices) == len(scores) == 1
    assert indices[0] == 2


def test_frizbee_multi_matcher_requires_all_tokens():
    matcher = FuzzyMatcherMulti(CANDIDATES, backend="frizbee")

    indices, scores = matcher.query("pricing insurance", 10)

    assert indices == [1]
    assert len(scores) == 1


def test_frizbee_highlight_api_returns_empty_lists_for_now():
    matcher = FuzzyMatcherMultiHi(CANDIDATES, backend="frizbee")

    indices, scores, highlights = matcher.query("pricing insurance", 10)

    assert indices == [1]
    assert len(scores) == 1
    assert highlights == [[]]


def test_frizbee_search_can_omit_text_and_highlights():
    matcher = Matcher(CANDIDATES, backend="frizbee")

    results = matcher.search("risk", limit=1, highlights=False, include_text=False)

    assert "index" in results[0]
    assert "score" in results[0]
    assert "text" not in results[0]
    assert "matches" not in results[0]


def test_frizbee_search_finds_expected_top_candidate():
    matcher = Matcher(CANDIDATES, backend="frizbee")

    results = matcher.search("wang distortion", limit=5, highlights=True, include_text=True)

    assert results[0]["index"] == 2
    assert results[0]["text"] == CANDIDATES[2]
    assert isinstance(results[0]["score"], int)
    assert results[0]["matches"] == []
