# Copyright 2026 The ethos-parser maintainers
#
# Licensed under the Apache License, Version 2.0 (the "License");
# you may not use this file except in compliance with the License.
# You may obtain a copy of the License at
#
#     http://www.apache.org/licenses/LICENSE-2.0
#
# Unless required by applicable law or agreed to in writing, software
# distributed under the License is distributed on an "AS IS" BASIS,
# WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
# See the License for the specific language governing permissions and
# limitations under the License.

"""c14n v1 in Python — the same canonical serialization ``ethos-parser-core/src/c14n.rs`` writes.

**Why this file exists at all.** :func:`ethos_parser.node_get` has no CLI subcommand behind it,
so it is the one function here that computes something rather than relaying it. What it computes
is a fingerprint, and a fingerprint that is *nearly* the engine's is worse than none: it would
accept an artifact the engine would refuse, or refuse one the engine minted, and either way a
caller would be told something false about a document.

So this is a port and not an approximation. The properties are the Rust module's, in its order:

- UTF-8, no whitespace between tokens
- object keys sorted by Unicode code point, **explicitly at write time**
- minimal escaping; no Unicode normalization
- integers only — any non-integer number is a hard error
- ``|n| <= 2**53 - 1``

``tests/test_c14n.py`` runs the Rust module's own parity vectors through this one, and
``tests/test_cli_surface.py`` re-canonicalizes what ``ethos-parser extract`` printed and compares the
bytes. The second is the load-bearing check: it is the whole artifact, not a hand-written value.
"""

import hashlib
import json

__all__ = ["MAX_SAFE_INT", "CanonicalizationError", "c14n_bytes", "sha256_hex"]

#: The integer bound c14n v1 declares, matching ``ethos_parser_core::MAX_SAFE_INT``.
MAX_SAFE_INT = 2**53 - 1


class CanonicalizationError(ValueError):
    """A value could not be canonicalized.

    Carries a deterministic message, exactly as ``C14nError`` does: the same offending value
    produces the same text, so a failure is reproducible from the message alone.
    """


def c14n_bytes(value):
    """Serialize a JSON value to canonical bytes.

    :raises CanonicalizationError: on a non-integer number, an integer past
        :data:`MAX_SAFE_INT`, a non-string object key, or a type that is not JSON.
    """
    _check(value)
    # Over a value `_check` admits, the standard library's encoder writes exactly the rules above:
    # the seven short escapes, lowercase ``\u00xx`` for the other controls, everything else
    # literal, and keys in Python's `str` order, which is by code point. What it would do
    # differently — stringify a non-string key, print a float — is what `_check` refuses.
    text = json.dumps(
        value, ensure_ascii=False, sort_keys=True, separators=(",", ":")
    )
    try:
        return text.encode("utf-8")
    except UnicodeEncodeError as e:
        # A lone surrogate. Rust strings cannot hold one, so this is a value the engine could
        # never have produced — an error rather than a lossy replacement.
        raise CanonicalizationError(
            "value contains text that is not valid UTF-8: {}".format(e)
        ) from e


def sha256_hex(value):
    """Lowercase hex sha256 over the canonical bytes of ``value``."""
    return hashlib.sha256(c14n_bytes(value)).hexdigest()


def _check(value):
    """Refuse whatever is not canonical JSON, naming the first fault in output order."""
    if value is None or isinstance(value, (str, bool)):
        # `bool` before `int`: in Python it is a subclass of it.
        return
    if isinstance(value, int):
        # `abs` is safe here — Python integers do not overflow — so the bound is the only check.
        if abs(value) > MAX_SAFE_INT:
            raise CanonicalizationError("integer exceeds 2^53-1 in canonical value")
    elif isinstance(value, float):
        # Including `1.0`. A float that happens to be integral is still a float, and rounding it
        # would be a silent repair of the exact kind `docs/01-CONTRACT.md` refuses.
        raise CanonicalizationError("non-integer number in canonical value")
    elif isinstance(value, (list, tuple)):
        for item in value:
            _check(item)
    elif isinstance(value, dict):
        for key in value:
            if not isinstance(key, str):
                raise CanonicalizationError(
                    "object key {!r} is not a string in canonical value".format(key)
                )
        # In output order, so that insertion order never reaches a message either.
        for key in sorted(value):
            _check(value[key])
    else:
        raise CanonicalizationError(
            "{} is not a canonical JSON value".format(type(value).__name__)
        )
