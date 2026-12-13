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

"""The Python SDK — a thin surface over the ``ethos-parser`` CLI (v1.2-S2).

# What this is, and the one property it is arranged to have

`docs/history/13-V12-MILESTONES.md` S2 asks for "a thin Python surface over the same library or CLI, **so
it cannot diverge from what the CLI prints**". This package spends one process spawn to make that
a tautology rather than a promise: :func:`extract`, :func:`ground` and :func:`locate` run the same
subcommands a shell would run and hand back the bytes those subcommands printed, parsed as JSON.
There is no second serialization anywhere in this package, so there is nowhere for the artifact to
change.

That is also why there is no native extension. PyO3 would reach the library by a second path,
which is a second thing that can disagree with the first — plus a wheel matrix and a fifth build
surface, for a saving nobody has measured a need for.

# The handle law, which decides these four signatures

`docs/history/12-V12-SCOPE.md` §3, carried here unchanged from MCP: **the engine mints every locator,
returns it as an opaque handle, and re-validates it on the way back in.** In Python that means:

- **A locator is returned, never accepted as prose.** No public function here takes a page, a
  box, an ``x``/``y``, a width, a height or a row/column pair. Not optionally, not keyword-only,
  not behind a flag. ``tests/test_handle_law.py`` reads the signatures and fails on those names.
- **A handle travels back as the bytes that were handed out.** :func:`node_get` takes a node id
  string copied out of a representation this engine returned.
- **A handle this engine did not mint fails closed** — :class:`NodeNotFound`, never ``None`` and
  never ``{}``. An empty answer tells a caller its guess was merely unlucky; an exception tells
  it the guess was not admissible.

# What is deliberately absent

``markdown`` and ``html`` exist on the CLI and are not wrapped here: neither proves anything this
slice claims, and a function that exists because it was cheap is a surface to keep honest
forever. ``verify`` is not here for a stronger reason — it relays the pinned Ethos CLI, and
`docs/07-VERIFY-BOUNDARY.md` is the boundary a host's convenience must not bend. A Python
function named ``verify`` would look like this package had an opinion about whether a claim is
supported. It does not, and neither does the engine.

The four functions here are not an MCP client. MCP is a process; this is a library, and they are
two callers of the same binary. The ``ground`` tool in :mod:`ethos_parser.langchain` is the one
exception: it makes one ``tools/call`` to ``ethos-parser mcp``, because the words it returns are the
server's.

# Locating the binary

``ETHOS_PARSER`` first and **authoritatively** — a path named there and not present is
:class:`EngineNotFound`, not a reason to go looking for some other build — then ``ethos-parser`` on
``PATH``. That is the precedent ``VerifierBinary::resolve`` sets for ``ETHOS_BIN``, and the
reason is the same: resolving to a binary nobody chose means relaying bytes from a parser nobody
chose. Nothing here downloads or vendors one.
"""

import contextlib
import json
import os
import shutil
import subprocess
import tempfile

from ._c14n import CanonicalizationError, c14n_bytes, sha256_hex

__all__ = [
    "__version__",
    "REPRESENTATION_ARTIFACT_TYPE",
    "EngineError",
    "EngineFailed",
    "EngineNotFound",
    "EngineTimeout",
    "FingerprintMismatch",
    "NodeNotFound",
    "NotARepresentation",
    "extract",
    "ground",
    "locate",
    "node_get",
]

#: Tracks the workspace version, and `tests/test_cli_surface.py` asserts it against
#: `Cargo.toml`. An SDK claiming a version the engine does not is the same class of lie
#: `parser_version` exists to prevent.
__version__ = "0.68.0-dev.1"

#: The ``artifact_type`` ``ethos-parser extract`` stamps on a representation.
REPRESENTATION_ARTIFACT_TYPE = "ethos.parser.representation.v0"

#: The one representation shape this package reads, beside ``REPRESENTATION_ARTIFACT_TYPE``.
#: ``crates/ethos-parser-cli/tests/sdk_versions.rs`` pins both to the engine's.
_REPRESENTATION_SCHEMA_VERSION = "0.10.0"

#: The environment variable that pins the binary, named to match ``ETHOS_BIN``.
_BINARY_ENV = "ETHOS_PARSER"


# -----------------------------------------------------------------------------------------
# Failures, each one named
# -----------------------------------------------------------------------------------------
#
# Distinct types rather than one, for the reason the CLI keeps three exit codes apart: a caller
# that cannot tell "the check failed" from "the check did not run" is the defect this project
# refuses. A forged handle and a missing binary are not the same news.


class EngineError(Exception):
    """Base class for every failure the four public functions raise.

    Everything, deliberately: a serialization refusal from :mod:`ethos_parser._c14n` is
    re-raised as :class:`NotARepresentation` rather than escaping as a bare
    :class:`ValueError`, so ``except EngineError`` is a complete catch and a caller never has to
    know this package canonicalizes anything.
    """


class EngineNotFound(EngineError):
    """No ``ethos-parser`` binary could be located, or the one pinned by ``ETHOS_PARSER`` is absent."""


class EngineTimeout(EngineError):
    """The engine was still running when the wall clock ran out, and was killed.

    Distinct from :class:`EngineFailed` on purpose. A refusal is an answer — the engine read the
    document and said no, with a reason on stderr and one of three exit codes. A timeout is the
    absence of an answer, and a caller retrying, alerting or falling back wants to tell those
    apart. Collapsing them into "non-zero exit" would put "this PDF is encrypted" and "this
    process never came back" in the same branch.

    Until v2-S15 there was no timeout at all, at any layer, so this condition was an unbounded
    hang instead of an exception.
    """

    def __init__(self, args, seconds, stderr):
        super().__init__(
            "`ethos-parser {}` did not finish within {} seconds and was killed{}".format(
                " ".join(str(a) for a in args),
                seconds,
                ": {}".format(stderr.strip()) if stderr.strip() else "",
            )
        )
        #: The argument vector, under a name :class:`BaseException` does not already claim.
        self.command_args = tuple(args)
        #: The budget that expired, in seconds.
        self.seconds = seconds
        #: Whatever the engine had written to stderr before it was killed.
        self.stderr = stderr


class EngineFailed(EngineError):
    """The engine ran and refused.

    Carries the exit status and the engine's own stderr, unedited: the CLI already says what
    went wrong and in what terms, and paraphrasing it here would be a second account of the same
    failure that could drift from the first.
    """

    def __init__(self, args, returncode, stderr):
        self.args_ = list(args)
        self.returncode = returncode
        self.stderr = stderr
        super().__init__(
            "`ethos-parser {}` exited {}: {}".format(
                " ".join(self.args_), returncode, stderr.strip() or "(no stderr)"
            )
        )


class NotARepresentation(EngineError):
    """The value handed in is not a ``DocumentRepresentation`` this package will read."""


class FingerprintMismatch(EngineError):
    """A representation's payload does not hash to its own declared digest.

    Names both digests, as ``verify_fingerprint`` does, so the failure is diagnosable rather
    than merely detected.
    """

    def __init__(self, declared, actual):
        self.declared = declared
        self.actual = actual
        super().__init__(
            "declared representation_c14n_sha256 is {} but the payload hashes to {}. This is not "
            "a record this engine will speak for: something edited the artifact after it was "
            "minted.".format(declared, actual)
        )


class NodeNotFound(EngineError):
    """A node id is not a node of the representation it was looked up in.

    **This is the handle law failing closed.** Not ``None``, not ``{}``, not the nearest node.
    """

    def __init__(self, node_id, fingerprint):
        self.node_id = node_id
        self.fingerprint = fingerprint
        super().__init__(
            "`{}` is not a node of this representation ({}). A node id is an opaque handle this "
            "engine minted: copy one from the artifact rather than composing it.".format(
                node_id, fingerprint
            )
        )


# -----------------------------------------------------------------------------------------
# The public surface — four functions, and not one of them names a coordinate
# -----------------------------------------------------------------------------------------


def extract(pdf_path):
    """Read a document and return ``DocumentRepresentation v0``, as the CLI's ``extract`` prints it.

    Any of the nine formats ``extract`` reads: PDF, DOCX, XLSX, PPTX, ODT, ODS, ODP, RTF or EPUB.

    Every locator a later call needs is minted here. Pass this object back to :func:`ground` or
    :func:`node_get` rather than composing one.

    A page that lost text says so in the artifact: an entry of its ``assurance.limitations`` holding
    ``lost``, with the page in ``scope`` and ``kept`` beside it where that is counted; its ``code``
    says what is counted.

    :param pdf_path: path to the document, as :class:`str` or :class:`os.PathLike`.
    :returns: the parsed canonical artifact.
    :raises EngineNotFound: no binary.
    :raises EngineFailed: the engine could not read the document.
    """
    return _parse(_run(["extract", os.fspath(pdf_path)]))


def ground(representation):
    """Project a representation into ``ethos.grounding.v1``, as ``ethos-parser ground`` prints it.

    Takes the artifact :func:`extract` returned — the object itself, or a path to bytes this
    engine wrote — mirroring the MCP tool of the same name. **The engine re-validates it**: a
    payload that does not hash to its declared digest is refused there, by the same
    ``verify_fingerprint`` every other subcommand runs, rather than by a second check here that
    could drift from it.

    On success the engine may write up to four declarations to stderr, and this function returns
    the artifact and discards them: nodes omitted for having no measurable ink box, which the
    representation's ``geometry-absent-not-groundable`` limitation also carries; spans withheld
    past the schema's span cap, which the artifact shows as ``capabilities.spans`` false without
    the count; elements omitted for a string past the schema's byte limit, which leaves no trace in
    the artifact or the representation; and tables withheld past the schema's limits, shown as
    ``capabilities.tables`` false without the count. The ``ground`` tool in
    :mod:`ethos_parser.langchain` carries ``ethos-parser mcp``'s summary of all four.

    :param representation: the artifact object, or a path to it.
    :returns: the parsed ``ethos.grounding.v1`` artifact.
    :raises EngineFailed: the representation was refused, fingerprint included.
    """
    with _representation_path(representation) as path:
        # `--` so a path beginning with `-` is a path, as it is to `ethos-parser mcp`, and never a flag.
        return _parse(_run(["ground", "--", path]))


def locate(representation, quote):
    """Report where ``quote`` lies in a representation, as ``ethos-parser locate`` prints it.

    Takes the artifact :func:`extract` returned — the object itself, or a path to bytes this
    engine wrote — on the same terms as :func:`ground`, and a string. **It answers where, and
    nothing else**: no boolean, no score, no evidence tier. A string that occurs nowhere is an
    ``occurrences`` list of length zero and the same artifact a found one produces, which is
    decision #30's own bound — so this raises nothing for it, and a caller reading the list
    length is reading the only answer there is.

    **The match rule is not ported here.** One process spawn, and the engine's own bytes back.
    ``docs/26-LOCATE-SCOPE.md`` §6.3 gives the reason and it is the asymmetry with
    :func:`node_get`, the right way round: a ported rule would be a second implementation of the
    *answer*, and two implementations of a text-matching rule that can disagree is the one thing
    ``locate`` must not be.

    **The quote travels in a file, never on argv** (§6.1). argv cannot carry every string a
    representation can contain: a NUL cannot appear in an argument at all, a newline survives only
    through correct quoting, and a quoting mistake changes the searched string *silently* — which
    changes what was searched with nothing on the wire saying so. So the quote's UTF-8 bytes are
    written to a temporary file, verbatim and with nothing appended, and the file is removed
    afterwards whether or not the call succeeded.

    :param representation: the artifact object, or a path to it.
    :param quote: the string to look for, taken verbatim — untrimmed, unnormalized, unfolded.
    :returns: the parsed ``ethos.parser.locations.v0`` artifact.
    :raises EngineFailed: the representation was refused, fingerprint included, or the quote was
        refused — empty, past the 16,384-byte ceiling. A refusal is not the not-found answer, and
        §4.1 is explicit that the two must not be read as one.
    """
    with _representation_path(representation) as path, _quote_path(quote) as quote_file:
        # `--` so a path beginning with `-` is a path, as it is to `ethos-parser mcp`, and never a flag.
        return _parse(_run(["locate", "--quote-file", quote_file, "--", path]))


@contextlib.contextmanager
def _quote_path(quote):
    """A path to a file holding the quote's UTF-8 bytes, for as long as the ``with`` block runs.

    The same :mod:`tempfile` facility :func:`_representation_path` uses, and the bytes are the
    encoding and nothing else — no newline appended, no BOM. The CLI reads them verbatim, so a
    byte added here would change the string that was searched.
    """
    with tempfile.TemporaryDirectory(prefix="ethos-parser-") as directory:
        path = os.path.join(directory, "quote.txt")
        with open(path, "wb") as handle:
            handle.write(quote.encode("utf-8"))
        yield path


@contextlib.contextmanager
def _representation_path(representation):
    """A path to the representation's bytes, for as long as the ``with`` block runs.

    A path is used as given. An object is written as canonical bytes — this package's one
    serializer, the same one the fingerprint is computed over — so what reaches the engine is what
    the engine printed, and removed afterwards.
    """
    if not isinstance(representation, dict):
        yield os.fspath(representation)
        return
    try:
        body = c14n_bytes(representation)
    except CanonicalizationError as e:
        raise NotARepresentation(
            "this object will not canonicalize, so it is not the artifact `extract` "
            "printed: {}".format(e)
        ) from e
    with tempfile.TemporaryDirectory(prefix="ethos-parser-") as directory:
        path = os.path.join(directory, "representation.json")
        with open(path, "wb") as handle:
            handle.write(body)
        yield path


def node_get(representation, node_id):
    """Return one node from ``representation``, by the id the engine minted for it.

    **The handle law, made mechanical**, and the one function here with no subcommand behind it.
    ``ethos-parser node-get`` does not exist and this slice does not add it — MCP already carries the
    tool, and a third CLI verb nobody asked for is surface to keep honest forever. So the checks
    are ported rather than shelled out, in the order ``mcp.rs`` runs them:

    1. the value is a representation;
    2. its payload is re-canonicalized and re-hashed, and must equal its declared digest —
       an artifact edited on the way through is refused **before** any lookup happens;
    3. ``node_id`` is looked up among *that* artifact's own nodes.

    A miss raises. There is no argument by which to ask for a node by page or by position.

    :param representation: the artifact :func:`extract` returned.
    :param node_id: a node id copied verbatim out of that artifact.
    :returns: the node record the artifact carries, verbatim.
    :raises NotARepresentation: the value is not a representation.
    :raises FingerprintMismatch: the payload does not hash to its declared digest.
    :raises NodeNotFound: nothing minted that id — the forged-handle case, failing closed.
    """
    payload, declared = _validated_payload(representation)
    for node in payload["nodes"]:
        if isinstance(node, dict) and node.get("id") == node_id:
            return node
    raise NodeNotFound(node_id, declared)


# -----------------------------------------------------------------------------------------
# Internals
# -----------------------------------------------------------------------------------------


def _validated_payload(representation):
    """Re-validate a representation and return ``(payload, declared_fingerprint)``."""
    if not isinstance(representation, dict):
        raise NotARepresentation(
            "expected a representation object, got {}".format(
                type(representation).__name__
            )
        )

    artifact_type = representation.get("artifact_type")
    schema_version = representation.get("schema_version")
    if (
        artifact_type != REPRESENTATION_ARTIFACT_TYPE
        or schema_version != _REPRESENTATION_SCHEMA_VERSION
    ):
        raise NotARepresentation(
            "artifact_type {!r} at schema_version {!r}; this package reads only `{}` `{}`. "
            "`ground` and `node_get` read the artifact `extract` minted, not a projection of it, "
            "and not a shape this build does not know.".format(
                artifact_type,
                schema_version,
                REPRESENTATION_ARTIFACT_TYPE,
                _REPRESENTATION_SCHEMA_VERSION,
            )
        )

    declared = representation.get("representation_c14n_sha256")
    payload = representation.get("representation")
    if not isinstance(declared, str) or not isinstance(payload, dict):
        raise NotARepresentation(
            "a representation carries a `representation` object and a "
            "`representation_c14n_sha256` string; this one does not"
        )

    try:
        actual = "sha256:" + sha256_hex(payload)
    except CanonicalizationError as e:
        # A payload the canonical serializer refuses cannot be the payload that digest covers,
        # so this is the same news as a mismatch and not a lookup that half-happened.
        raise NotARepresentation(
            "this payload will not canonicalize, so it cannot be the one `{}` covers: {}".format(
                declared, e
            )
        ) from e
    if actual != declared:
        raise FingerprintMismatch(declared, actual)

    nodes = payload.get("nodes")
    if not isinstance(nodes, list):
        raise NotARepresentation("the payload carries no `nodes` list")
    return payload, declared


def _binary():
    """Locate the engine. ``ETHOS_PARSER`` is authoritative; ``PATH`` is the fallback."""
    pinned = os.environ.get(_BINARY_ENV)
    if pinned:
        if os.path.isfile(pinned):
            return pinned
        raise EngineNotFound(
            "{}={!r} names a file that is not there. An explicit pin is authoritative: falling "
            "back to some other build would mean returning artifacts from a parser nobody "
            "chose.".format(_BINARY_ENV, pinned)
        )

    found = shutil.which("ethos-parser")
    if found:
        return found

    raise EngineNotFound(
        "no `ethos-parser` binary. Tried, in order:\n"
        "  {} (unset)\n"
        "  `ethos-parser` on PATH (not found)\n\n"
        "This package is a surface over that binary and computes nothing without it. Build it "
        "with `cargo build --release`, then put it on PATH or point {} at it. Nothing here "
        "downloads one.".format(_BINARY_ENV, _BINARY_ENV)
    )


#: Wall clock for one engine invocation, in seconds. Override with ``ETHOS_PARSER_TIMEOUT``; set
#: it to ``0`` to wait forever, which is what every version before v2-S15 did unconditionally.
#:
#: Ten minutes is chosen rather than derived, and it is deliberately far above any healthy run:
#: the largest document in the corpus extracts in seconds, so this is not a performance budget. It
#: is the line past which "slow" has become "never", and a caller that has been blocked for ten
#: minutes on one document is better served by an exception it can route than by a process it
#: cannot see. The number is a choice, which is the point — the previous behaviour was no ceiling
#: at all, and "no ceiling" is not a decision anybody made.
_DEFAULT_TIMEOUT_SECONDS = 600


def _timeout_seconds():
    """The configured wall clock, or ``None`` for no limit."""
    raw = os.environ.get("ETHOS_PARSER_TIMEOUT")
    if raw is None:
        return _DEFAULT_TIMEOUT_SECONDS
    try:
        value = float(raw)
    except ValueError:
        raise EngineError(
            "ETHOS_PARSER_TIMEOUT={!r} is not a number of seconds. Set it to a positive value, "
            "or to 0 to wait forever.".format(raw)
        ) from None
    if value < 0:
        raise EngineError(
            "ETHOS_PARSER_TIMEOUT={!r} is negative. Use 0 to wait forever.".format(raw)
        )
    return None if value == 0 else value


def _run(args, stdin=None):
    """Run a subcommand and return its stdout. A non-zero exit is raised, never swallowed.

    ``stdin`` is bytes to write to the engine, for the one caller that speaks to ``ethos-parser
    mcp``; every other call passes nothing, as before.
    """
    binary = _binary()
    timeout = _timeout_seconds()
    try:
        # No `env=`: the engine is deterministic and handing it an environment this package
        # composed would be one more input nobody declared.
        #
        # `subprocess.run` with a timeout kills the child and reaps it before re-raising, which
        # is the part a bare `TimeoutExpired` handler around `Popen` would have to do by hand —
        # and forgetting it leaves the engine running after the caller has given up.
        completed = subprocess.run(
            [binary] + list(args),
            input=stdin,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            check=False,
            timeout=timeout,
        )
    except subprocess.TimeoutExpired as e:
        raise EngineTimeout(
            args,
            timeout,
            (e.stderr or b"").decode("utf-8", errors="replace"),
        ) from e
    except OSError as e:
        raise EngineNotFound("`{}` could not be run: {}".format(binary, e)) from e

    if completed.returncode != 0:
        raise EngineFailed(
            args,
            completed.returncode,
            completed.stderr.decode("utf-8", errors="replace"),
        )
    return completed.stdout


def _parse(stdout):
    """Parse canonical JSON the engine printed.

    ``parse_constant`` refuses ``NaN`` and ``Infinity``, which Python's parser accepts by default
    and c14n v1 does not admit at all. The engine never prints them; a parser that would accept
    them is a hole in the one place this package reads bytes it did not write.
    """
    try:
        return json.loads(stdout.decode("utf-8"), parse_constant=_reject_constant)
    except (UnicodeDecodeError, ValueError) as e:
        raise EngineError(
            "the engine exited 0 but its output is not canonical JSON: {}".format(e)
        ) from e


def _reject_constant(name):
    raise ValueError("`{}` is not a value c14n v1 admits".format(name))
