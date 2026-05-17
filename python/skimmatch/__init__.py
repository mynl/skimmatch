from importlib.metadata import version

from ._skimmatch import FuzzyMatcher, FuzzyMatcherMulti, FuzzyMatcherMultiHi, Matcher

__version__ = version("skimmatch")

__all__ = [
    "FuzzyMatcher",
    "FuzzyMatcherMulti",
    "FuzzyMatcherMultiHi",
    "Matcher",
    "__version__",
]
