#!/usr/bin/env bash
# Build, VERIFY and package the release binaries.
#
#   ci/release-artifacts.sh                          # every target this host can build
#   ci/release-artifacts.sh --target T               # just one
#   ci/release-artifacts.sh --native                 # only the host's own target: what each CI runner runs
#   ci/release-artifacts.sh --tag v0.58.0            # and refuse unless Cargo.toml says 0.58.0
#   ci/release-artifacts.sh --fingerprint-only BIN   # print BIN's fingerprint over the gate corpus; build nothing
#                                                    # (BIN's recognizer: beside it, or at ETHOS_PARSER_OCR;
#                                                    # its assist binary: beside it)
#   ci/release-artifacts.sh --assemble DIR           # CI's verify job: one set of bytes from every runner's
#                                                    # output under DIR/*/, or no SHA256SUMS.txt at all
#   ci/release-artifacts.sh --allow-dirty            # for trying it out; never for a release
#
# # Why this is a script, and what the workflow does with it
#
# `docs/OPEN-WORK.md` item 6.3 asks for GitHub Releases on three platforms. When this was written,
# GitHub Actions would not allocate a runner on this account, so a `release.yml` would have been a
# file that had never executed — and a job that never ran proves nothing about the artifact it
# claims to produce. So the machinery is a script that runs, here, now. Runners run since the
# repository went public, and `.github/workflows/release-artifacts.yml` calls this script
# unchanged: every runner with `--native`, so it builds and EXECUTES only the target it is, and the
# `verify` job with `--assemble` over what the runners uploaded. The workflow publishes nothing; the
# owner attaches its output by hand (docs/RELEASING.md §8).
#
# # The rule this script exists to enforce
#
# **A packaged binary must have been EXECUTED and its artifacts compared.** For a parser whose
# product is byte-identical reruns, shipping a binary that was only compiled is shipping an
# untested claim. Cross-compilation makes that trivially easy to do by accident: `cargo build
# --target x86_64-pc-windows-gnu` on a Mac produces a plausible .exe that nobody has ever run.
#
# So every target is one of two states, and the manifest says which:
#
#   verified   built, executed on this host, and every artifact digest equal to the native build's
#   compiled   built only — this host cannot execute it
#
# `compiled` artifacts are still packaged, because a release that omits Linux helps nobody, but
# they are labelled in `SHA256SUMS.txt` and in the manifest so a release note cannot silently
# imply they were tested. Promoting one to `verified` needs a machine of that platform, which is
# what `docs/OPEN-WORK.md` item 6.1 is for.
#
# Across runners the comparison is stricter, because there is no native build to defer to: under
# `--assemble`, a target is `verified` only when its fingerprint is byte-identical to EVERY other
# runner's, and one difference fails the assembly with nothing written. Identical is not enough
# either — every fingerprint must also show the whole corpus PRODUCED (`require_produced`), or a
# corpus every runner refused would compare clean.
#
# # The recognizer rides in every archive
#
# `ethos-parser-ocr`, the recognizer behind `--ocr`, is its own workspace on its own pinned compiler
# (ocr/rust-toolchain.toml). It is built for the same target and packaged beside `ethos-parser`,
# which is where `--ocr` looks for it, and the fingerprint reads one committed scan with
# `extract --ocr`, so it is executed and compared as the engine is. It refuses an x86-64 CPU without
# AVX2 and FMA, which Rosetta 2 reports only when ROSETTA_ADVERTISE_AVX is set; this script sets it.
# A recognizer that still refuses the CPU leaves its `--ocr` row empty, and `require_produced`
# fails the target by that row.
#
# # So does the assist binary, and no model file ever does
#
# `ethos-parser-assist`, the assist lane's own process (assist/README.md), is a third workspace on
# its own pinned compiler (assist/rust-toolchain.toml), built and staged beside the engine in the
# same way. Its fingerprint row is `identity`, which names the build, hayro's version and the page
# rule, so every runner must print the same one. Its `render` pixels are not compared: with images
# drawn they differ between CPUs, and `render --without-images` is pinned by ci.yml's
# `assist-platforms` instead (assist/README.md). Its `ask` and `check` need a model server. An archive holds the three binaries, LICENSE, NOTICE and
# README.md and nothing else (`archive_holds_only`), so no model file ships, whatever its name
# (the owner, 2026-11-15). The lane's model runs in a server the user starts, and the
# recognizer's models are built into its binary.
#
# # The engine is built by profile
#
# A target this host can run gets its engine built twice: instrumented, which runs the fingerprint's
# corpus and the small fixtures (`small_fingerprint`), and again from the counts those runs left, so
# the compiler favours the code a document really takes (docs/measurements/memory-ceiling/README.md
# §24 holds the readings). The counts are taken afresh for every build and never committed, so they
# cannot go stale. The packaged engine must give every digest the instrumented one gave over both, or
# the target fails: a profile may move time and nothing else. A target this host cannot run is built
# without one, and the script says so.
#
# # What this does NOT check
#
# The gate. `ci/release-preflight.sh` invokes `ci/gate.sh` and this script refuses to run unless
# the tree is clean, so what is packaged is built from the source the gate saw. It is not the binary
# the gate ran, whose engine has no profile; the digests above are what speak for this one.
# Re-implementing a gate check here would be the defect this repository keeps finding — a second copy
# that goes stale.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

OUT="$ROOT/target/release-artifacts"
ALLOW_DIRTY=0
ONLY_TARGET=""
NATIVE_ONLY=0
TAG=""
FINGERPRINT_ONLY=""
ASSEMBLE=""

while [ $# -gt 0 ]; do
  case "$1" in
    --allow-dirty) ALLOW_DIRTY=1; shift ;;
    --target) ONLY_TARGET="${2:-}"; shift 2 ;;
    --native) NATIVE_ONLY=1; shift ;;
    --tag) TAG="${2:-}"; shift 2 ;;
    --fingerprint-only) FINGERPRINT_ONLY="${2:-}"; shift 2 ;;
    --assemble) ASSEMBLE="${2:-}"; shift 2 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done

fail() { printf '\n\033[1;31mrelease-artifacts: %s\033[0m\n' "$1" >&2; shift; for l in "$@"; do printf '%s\n' "$l" | sed 's/^/  /' >&2; done; exit 1; }
ok()   { printf '\033[1;32m  ok\033[0m       %s\n' "$1"; }
note() { printf '\033[1;33m  note\033[0m     %s\n' "$1"; }

version="$(grep -m1 '^version = ' Cargo.toml | sed 's/.*"\(.*\)".*/\1/')"
[ -n "$version" ] || fail "could not read the workspace version from Cargo.toml"

# A tag names a version. `--tag` is CI's assertion that the ref it was handed is the one Cargo.toml
# describes, so a workflow started on the wrong tag stops before it builds anything.
if [ -n "$TAG" ] && [ "$TAG" != "v$version" ]; then
  fail "tag $TAG does not name version $version." \
       "Cargo.toml says $version, so the tag for this tree is v$version. A tag that says otherwise" \
       "names a different tree, and its artifacts would carry the wrong parser_version."
fi

# sha256 of stdin, as hex. `shasum -a 256` is what macOS has and what this script has always used;
# Linux and Git Bash on Windows have coreutils' `sha256sum`. Both print `hex  name`, so the first
# field is the digest on every host.
case "$(uname -s)" in
  Darwin) sha256() { shasum -a 256 | cut -d' ' -f1; } ;;
  *)      sha256() { sha256sum | cut -d' ' -f1; } ;;
esac

# sha256 of zero bytes: what a refused subcommand's stdout digests to.
EMPTY=e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855

# The scan `fingerprint` reads with `extract --ocr`: a committed page whose recognized words
# ocr/tests/data/expected.jsonl pins on every CPU (ci.yml's `ocr-platforms`).
OCR_FIXTURE=ocr/tests/data/nist-171r3-p55.png
# Rosetta 2 reports no AVX2 or FMA unless asked to, and the recognizer refuses an x86-64 CPU without
# them. Asked, it reports both (measured 2026-11-14 on macOS 26), and the recognizer's AVX2 path
# gives its NEON bytes (docs/35-OCR-SCOPE.md §3). A process not under Rosetta ignores it.
export ROSETTA_ADVERTISE_AVX=1

# The newest glibc a Linux gnu binary may need (docs/INSTALL.md): what the workflow's
# ubuntu-22.04 runner has. A binary that references a newer GLIBC_ version fails its release.
GLIBC_FLOOR=2.35

# The corpus a verified binary must reproduce. Small and committed, so this stays cheap: the gate
# corpus is eight documents this repository owns. `LC_ALL=C` so the rows come out in the same
# order on every host — `ls` sorts its arguments by the locale's collation, and a runner's locale
# is not this machine's.
corpus() { LC_ALL=C ls fixtures/gate/*.pdf 2>/dev/null; }

# Whether a document takes the projection half of the fingerprint. The two largest gate documents
# do not — 53Ar5's representation is 950 MB — and they are still compared through `extract` and
# `classify`, which is where a codegen difference would show up first anyway.
projected() {
  case "$(basename "$1" .pdf)" in
    nist-sp-800-53Ar5|nist-sp-800-161r1) return 1 ;;
    *) return 0 ;;
  esac
}

# Digests of every canonical-byte subcommand over the corpus, as one stream.
#
# `extract` and `classify` take a PDF. `markdown`, `html` and `ground` take a
# DocumentRepresentation JSON — handing them a PDF makes them refuse, which compares a refusal
# message and NOT a projection. An earlier draft of this function did exactly that and would have
# marked a binary 'verified' on the strength of comparisons that never projected anything.
#
# So the representation is produced ONCE, by whichever binary is being fingerprinted, and the
# projections run against it. A subcommand that refuses still gets its row — the digest of the
# nothing it wrote — so `require_produced` can name it, rather than the refusal ending this
# function under `pipefail` with no row and no message.
fingerprint() {
  local bin="$1" doc sub repr
  repr="$(mktemp -d)"
  for doc in $(corpus); do
    for sub in extract classify; do
      printf '%s %s ' "$(basename "$doc")" "$sub"
      "$bin" "$sub" "$doc" 2>/dev/null | sha256 || true
    done
    projected "$doc" || continue
    "$bin" extract "$doc" > "$repr/r.json" 2>/dev/null || continue
    for sub in markdown html ground; do
      printf '%s %s ' "$(basename "$doc")" "$sub"
      "$bin" "$sub" "$repr/r.json" 2>/dev/null | sha256 || true
    done
  done
  rm -rf "$repr"
  # One scan through the recognizer `$bin` finds, so the archive's second binary is compared too.
  printf '%s %s ' "$(basename "$OCR_FIXTURE")" extract--ocr
  "$bin" extract --ocr "$OCR_FIXTURE" 2>/dev/null | sha256 || true
  # And the third, beside `$bin`, by its identity line.
  local assist
  assist="$(dirname "$bin")/ethos-parser-assist"
  [ -x "$assist" ] || assist="$assist.exe"
  printf '%s %s ' ethos-parser-assist identity
  "$assist" identity 2>/dev/null | sha256 || true
}

# **Identical is not enough.** Two binaries that refuse every document agree perfectly, and so do
# two whose corpus checkout was empty, so a fingerprint must also show the corpus PRODUCED: every
# row present and every row a non-empty artifact. The count is derived from the corpus on disk,
# never written here — every gate document must extract and classify, and every projected one
# must project, so a gate document a release binary refuses fails the release, not the label.
require_produced() {
  local fp="$1" what="$2" doc docs=0 skipped=0 expected produced refused
  for doc in $(corpus); do
    docs=$((docs + 1))
    projected "$doc" || skipped=$((skipped + 1))
  done
  [ "$docs" -gt 0 ] || fail "fixtures/gate holds no PDF; nothing could have been fingerprinted."
  # The last 2: the scan read with `extract --ocr`, and the assist binary's `identity`.
  expected=$(( 2 * docs + 3 * (docs - skipped) + 2 ))
  produced="$(printf '%s\n' "$fp" | awk -v empty="$EMPTY" 'NF == 3 && $3 != empty { n++ } END { print n + 0 }')"
  if [ "$produced" -ne "$expected" ]; then
    refused="$(printf '%s\n' "$fp" | awk -v empty="$EMPTY" 'NF == 3 && $3 == empty { print "  refused: " $1 " " $2 }')"
    fail "$what produced $produced non-empty artifact(s) over the gate corpus; all $expected are required." \
         "Every gate document must extract and classify, every projected one must project, and" \
         "$OCR_FIXTURE must extract with --ocr through the recognizer beside the engine (or at" \
         "ETHOS_PARSER_OCR), which refuses an x86-64 CPU without AVX2 and FMA by name, and" \
         "ethos-parser-assist beside the engine must print its identity." \
         "A row digesting to the empty digest is a refusal; a missing row is a document whose" \
         "extract failed. Find out which and why. Do not release." "$refused"
  fi
}

# `hash  ./name` for every tarball in the current directory: the line `shasum -a 256 ./*.tar.gz`
# has always printed here, produced the same way on every host.
sums() {
  local f
  for f in ./*.tar.gz; do printf '%s  %s\n' "$(sha256 < "$f")" "$f"; done
}

# **No model file ships** (the owner, 2026-11-15). Staged directory $1 must hold exactly the files
# named after it. An allowlist rather than a list of weight suffixes, which a `.bin` or the next
# format would slip past. A binary's `.exe` is not part of its name here: on Windows Git Bash finds
# `ethos-parser` for `ethos-parser.exe`, so the names reach this function bare while the staged
# files carry the suffix, and the 0.66.0 tag's Windows leg failed on exactly that.
archive_holds_only() {
  local stage="$1" want got
  shift
  want="$(printf '%s\n' "$@" | sed 's/\.exe$//' | LC_ALL=C sort)"
  got="$(cd "$stage" && LC_ALL=C ls -A | sed 's/\.exe$//' | LC_ALL=C sort)"
  [ "$got" = "$want" ] || fail "$(basename "$stage") does not hold exactly the release's files." \
    "No model file ships in a release, whatever its name. Expected:" "$want" "Found:" "$got"
}

# --- --fingerprint-only: one binary's fingerprint, and nothing built or removed ------------------
#
# For comparing a binary this host built against what the workflow's runners produced: their
# `.fingerprint` files ride in the release bundle, and `diff` settles it. The path is relative to
# the repository root, which is the working directory here.
if [ -n "$FINGERPRINT_ONLY" ]; then
  [ -x "$FINGERPRINT_ONLY" ] || fail "no executable at $FINGERPRINT_ONLY"
  fp="$(fingerprint "$FINGERPRINT_ONLY")"
  require_produced "$fp" "$FINGERPRINT_ONLY"
  printf '%s\n' "$fp"
  exit 0
fi

# --- --assemble: CI's verify job ----------------------------------------------------------------
#
# Each DIR/*/ is one runner's target/release-artifacts: a tarball, the fingerprint of the binary
# inside it, and that runner's SHA256SUMS.txt. Every fingerprint must be whole and byte-identical
# to every other, and every tarball must still digest to what its runner recorded; only then is
# DIR/SHA256SUMS.txt written, labelling every target `verified`, with the tarballs and fingerprints
# copied flat beside it. Anything short of that writes nothing, so a bundle without a
# SHA256SUMS.txt is a bundle that failed.
assemble() {
  local dir="$1" run name target recorded digest fp i differing
  local -a runs fps tarballs targets fp_files tarball_files digests
  [ -d "$dir" ] || fail "$dir is not a directory"
  dir="$(cd "$dir" && pwd)"
  # A stale manifest from an earlier attempt must not outlive a failed assembly.
  rm -f "$dir/SHA256SUMS.txt"

  shopt -s nullglob
  runs=("$dir"/*/)
  shopt -u nullglob
  [ ${#runs[@]} -ge 2 ] || fail "found ${#runs[@]} runner output(s) under $dir; at least two are needed." \
       "One runner has nothing to be compared against, and 'verified' here means compared."

  for run in "${runs[@]}"; do
    run="${run%/}"
    shopt -s nullglob
    fps=("$run"/*.fingerprint)
    tarballs=("$run"/*.tar.gz)
    shopt -u nullglob
    [ ${#fps[@]} -eq 1 ] || fail "$run holds ${#fps[@]} fingerprint file(s); one runner's output holds exactly one." \
         "Assemble the runners' outputs only — not an earlier bundle, which holds all of them."
    [ ${#tarballs[@]} -eq 1 ] || fail "$run holds ${#tarballs[@]} tarball(s); one runner's output holds exactly one."
    [ -f "$run/SHA256SUMS.txt" ] || fail "$run has no SHA256SUMS.txt"

    name="$(basename "${fps[0]}" .fingerprint)"
    case "$name" in
      "ethos-parser-$version-"*) target="${name#ethos-parser-$version-}" ;;
      *) fail "${fps[0]} was not built at $version, which this tree is." \
              "A runner built a different commit. Assemble outputs of one ref only." ;;
    esac
    [ "$(basename "${tarballs[0]}")" = "$name.tar.gz" ] || \
      fail "$run: the tarball and the fingerprint name different targets"
    for i in ${targets[@]+"${targets[@]}"}; do
      [ "$i" = "$target" ] && fail "two runner outputs claim $target"
    done

    fp="$(cat "${fps[0]}")"
    require_produced "$fp" "$target"

    # The runner digested the tarball it built; digest what arrived. Equal, or the download is not
    # the build and nothing about it is known.
    recorded="$(awk -v want="./$name.tar.gz" 'length($1) == 64 && $2 == want { print $1 }' "$run/SHA256SUMS.txt")"
    [ -n "$recorded" ] || fail "$run/SHA256SUMS.txt has no digest line for $name.tar.gz"
    digest="$(sha256 < "${tarballs[0]}")"
    [ "$digest" = "$recorded" ] || \
      fail "$name.tar.gz digests to $digest here and to $recorded on its runner; the download is not the build."

    targets+=("$target"); fp_files+=("${fps[0]}"); tarball_files+=("${tarballs[0]}"); digests+=("$digest")
    ok "$target: whole fingerprint, tarball digest as recorded"
  done

  for i in "${!fp_files[@]}"; do
    [ "$i" -eq 0 ] && continue
    if ! cmp -s "${fp_files[0]}" "${fp_files[$i]}"; then
      differing="$(diff "${fp_files[0]}" "${fp_files[$i]}" | awk '/^[<>]/ { print "  " $2 " " $3 }' | sort -u || true)"
      fail "${targets[0]} and ${targets[$i]} produced DIFFERENT artifacts." \
           "This is the determinism claim failing across operating systems, not a packaging problem." \
           "Do not release. The rows that differ (document, subcommand):" "$differing" \
           "  diff ${fp_files[0]} ${fp_files[$i]}"
    fi
  done
  ok "one fingerprint on all ${#targets[@]} runners: ${targets[*]}"

  for i in "${!targets[@]}"; do
    cp -f "${tarball_files[$i]}" "$dir/"
    cp -f "${fp_files[$i]}" "$dir/"
  done

  {
    echo "# ethos-parser $version — release artifacts, assembled from ${#targets[@]} runners"
    echo "#"
    echo "# state 'verified' means the archive's binaries, ethos-parser, ethos-parser-ocr and"
    echo "# ethos-parser-assist, were EXECUTED on the runner that built them and every artifact"
    echo "# digest over the gate corpus equalled every other runner's: one fingerprint on every system"
    echo "# below. That is the operating-system axis of cross-OS byte identity (docs/OPEN-WORK.md,"
    echo "# item 6.1), measured on these binaries. Nothing here is 'compiled' — a fingerprint that"
    echo "# differed would have failed the assembly, and this file would not exist."
    echo "#"
    for i in "${!targets[@]}"; do
      echo "# ${targets[$i]}  ->  verified"
    done
    echo "#"
    echo "# commit $(git rev-parse HEAD 2>/dev/null || echo unknown)"
    if [ -n "${GITHUB_RUN_ID:-}" ]; then
      echo "# run    ${GITHUB_SERVER_URL:-https://github.com}/${GITHUB_REPOSITORY:-}/actions/runs/$GITHUB_RUN_ID"
    fi
    echo
    for i in "${!targets[@]}"; do
      printf '%s  %s\n' "${digests[$i]}" "./ethos-parser-$version-${targets[$i]}.tar.gz"
    done
  } > "$dir/SHA256SUMS.txt"

  echo
  echo "SHA256SUMS.txt"
  sed 's/^/  /' "$dir/SHA256SUMS.txt"
  echo
  echo "release-artifacts: ${#targets[@]} artifact(s) assembled, every one verified across ${#targets[@]} runners."
}

if [ -n "$ASSEMBLE" ]; then
  echo "release-artifacts: ethos-parser $version — assembling $ASSEMBLE"
  echo
  assemble "$ASSEMBLE"
  exit 0
fi

# --- build, execute, package ---------------------------------------------------------------------

if [ "$ALLOW_DIRTY" -eq 0 ] && [ -n "$(git status --porcelain --untracked-files=no)" ]; then
  fail "the working tree has uncommitted changes." \
       "What is packaged would not be built from the source the gate tested." \
       "Commit first, or pass --allow-dirty to try the script out."
fi

host_os="$(uname -s)"
host_arch="$(uname -m)"
# The host's own target, from the compiler rather than from `uname`: `uname -m` says arm64 on
# macOS and aarch64 on Linux for one architecture, and says nothing about the OS or the libc.
NATIVE="$(rustc -vV | sed -n 's/^host: //p')"
[ -n "$NATIVE" ] || fail "could not read the host target from rustc -vV"

# The recognizer's and the assist binary's own compilers, which no runner image carries: each
# installed, then held to its pin, as ci/ocr.sh and ci/assist.sh do in the gate.
for ws in ocr assist; do
  want="$(grep -E '^channel' "$ws/rust-toolchain.toml" | grep -oE '[0-9]+\.[0-9]+\.[0-9]+')"
  rustup toolchain install "$want" --profile minimal >/dev/null
  got="$(cd "$ws" && cargo --version | grep -oE '[0-9]+\.[0-9]+\.[0-9]+' | head -1)"
  [ "$want" = "$got" ] || fail "$ws/rust-toolchain.toml wants $want; cargo in $ws/ reports $got"
done

# The tool that merges a profile's counts, from the engine's own compiler: its format is LLVM's and
# moves with it.
rustup component add llvm-tools-preview >/dev/null
PROFDATA="$(rustc --print sysroot)/lib/rustlib/$NATIVE/bin/llvm-profdata"

# The archive's own recognizer, found beside its engine, is the one fingerprinted.
unset ETHOS_PARSER_OCR

# Whether the compiler that directory $1 pins has target $2, adding it when rustup can.
has_target() {
  (cd "$1" && { rustup target list --installed 2>/dev/null | grep -qx "$2" || rustup target add "$2" >/dev/null 2>&1; })
}

# The highest GLIBC_ symbol version ELF binary $1 references.
glibc_need() { objdump -T "$1" | grep -oE 'GLIBC_[0-9]+(\.[0-9]+)+' | sed 's/^GLIBC_//' | sort -uV | tail -n 1; }

# The profile's build tree, which each target starts empty: cargo does not see a profile's contents
# change, so a tree kept from an earlier run would link objects built from that run's counts.
# `pwd -W` is Git Bash's `D:/...`, which a Windows rustc can open.
mkdir -p target/pgo
PGO="$(cd target/pgo && { pwd -W 2>/dev/null || pwd; })"

# The engine for target $1, compiled with the one rustc flag $2, or none. `--target` keeps the flag
# off build scripts and macros, which are the host's.
build_engine() {
  CARGO_ENCODED_RUSTFLAGS="$2" cargo build --release --locked --target "$1" --target-dir "$PGO" -p ethos-parser-cli
}

# Digests, as `fingerprint` makes them, of what engine $1 writes where the gate corpus does not reach:
# the office formats, `overlay`, `tag` and `elements`. It is also the instrumented engine's training on
# them: code a profile never counted is compiled for size, and on the gate corpus alone office files
# came out 13% costlier. A refusal is a path like any other, and its row is the empty digest.
small_fingerprint() {
  local doc sub
  for doc in fixtures/engine/*/*.pdf fixtures/office/*/*; do
    [ -f "$doc" ] || fail "no file matches $doc, so the engine cannot be trained or compared on it."
    for sub in extract classify "markdown --source" "elements --source" overlay tag; do
      printf '%s %s ' "$doc" "$sub"
      LLVM_PROFILE_FILE="$PGO/small/%m.profraw" "$1" $sub "$doc" 2>/dev/null | sha256 || true
    done
  done
}

# Can this host EXECUTE a binary for the given target? Conservative by design: a target is
# runnable only where that is a fact about this machine, never an assumption.
#   - the native target always runs
#   - an arm64 Mac runs x86_64 Mach-O through Rosetta 2, but only when Rosetta is installed
runnable() {
  case "$1" in
    "$NATIVE") return 0 ;;
    x86_64-apple-darwin)
      [ "$host_os" = Darwin ] && [ "$host_arch" = arm64 ] && /usr/bin/pgrep -q oahd && return 0
      return 1 ;;
    *) return 1 ;;
  esac
}

# Targets worth attempting. A target rustup cannot install, or whose link step fails for want of a
# cross linker, is REPORTED and skipped — never silently dropped. `--native` is what a CI runner
# passes: it is one machine, it builds the target it is, and a cross build there would be the
# `compiled` state this script exists to keep out of a release.
TARGETS=("$NATIVE" x86_64-apple-darwin x86_64-unknown-linux-musl x86_64-pc-windows-gnu)
[ "$NATIVE_ONLY" -eq 1 ] && TARGETS=("$NATIVE")
[ -n "$ONLY_TARGET" ] && TARGETS=("$ONLY_TARGET")

echo "release-artifacts: ethos-parser $version"
echo "  host:    $host_arch ($NATIVE)"
echo "  out:     $OUT"
echo

rm -rf "$OUT"
mkdir -p "$OUT"

built=(); states=()
native_fp=""

for target in "${TARGETS[@]}"; do
  echo "[$target]"

  if ! has_target . "$target" || ! has_target ocr "$target" || ! has_target assist "$target"; then
    note "rustup cannot install this target here for every compiler — skipped"
    echo; continue
  fi

  # `--locked`, as every cargo invocation in ci.yml: the lockfile the gate tested is the one built.
  # The engine, then the recognizer in ocr/ and the assist binary in assist/, each on its own
  # compiler. The compilers' output goes to a log — noise on success locally, the only record of
  # what was built on a runner, and the diagnosis on failure either way.
  log="$OUT/build-$target.log"
  rm -rf "$PGO"
  # Set only where this host can run the target, and everything below asks it rather than `runnable`.
  profile=""
  ! runnable "$target" || profile="$PGO/engine.profdata"
  if ! { build_engine "$target" "${profile:+-Cprofile-generate=$PGO/gate}" &&
         (cd ocr && cargo build --release --locked --target "$target") &&
         (cd assist && cargo build --release --locked --target "$target"); } >"$log" 2>&1; then
    if [ "$target" = "$NATIVE" ]; then
      tail -n 40 "$log" >&2
      fail "the native build failed; the full log is $log" \
           "A native build has no cross linker to be missing. This is a code or toolchain problem."
    fi
    note "build failed — almost always a missing cross LINKER, not a code problem. Log: $log"
    note "  linux-musl needs musl-gcc or cargo-zigbuild; windows-gnu needs mingw-w64."
    note "  Reported rather than skipped silently: a release must not quietly omit a platform."
    echo; continue
  fi
  [ -z "${CI:-}" ] || cat "$log"

  bin="$PGO/$target/release/ethos-parser"
  [ -x "$bin" ] || bin="$bin.exe"
  [ -x "$bin" ] || { note "no binary produced at target/pgo/$target/release — skipped"; echo; continue; }
  ocr="ocr/target/$target/release/ethos-parser-ocr"
  [ -x "$ocr" ] || ocr="$ocr.exe"
  [ -x "$ocr" ] || { note "no recognizer produced at ocr/target/$target/release — skipped"; echo; continue; }
  assist="assist/target/$target/release/ethos-parser-assist"
  [ -x "$assist" ] || assist="$assist.exe"
  [ -x "$assist" ] || { note "no assist binary produced at assist/target/$target/release — skipped"; echo; continue; }

  # Staged before anything runs, so what is fingerprinted is the archive's own binaries, the
  # engine finding the recognizer beside itself as it will wherever the archive is unpacked.
  stage="$OUT/ethos-parser-$version-$target"
  mkdir -p "$stage"
  cp "$bin" "$ocr" "$assist" "$stage/"
  cp LICENSE "$stage/" 2>/dev/null || true
  cp NOTICE "$stage/" 2>/dev/null || true
  cp README.md "$stage/" 2>/dev/null || true
  bin="$stage/$(basename "$bin")"
  ocr="$stage/$(basename "$ocr")"
  assist="$stage/$(basename "$assist")"

  # One thread: the counters are not atomic, and threads that share one lose counts.
  if [ -n "$profile" ]; then
    instrumented_fp="$(RAYON_NUM_THREADS=1 fingerprint "$bin")"
    require_produced "$instrumented_fp" "the instrumented $target"
    instrumented_small="$(RAYON_NUM_THREADS=1 small_fingerprint "$bin")"
    # The gate corpus counts about 90 times what the small fixtures do, so at equal weight office files
    # still came out costlier; at 1000 they do not (§24).
    log="$OUT/build-$target-profile.log"
    if ! { (cd "$PGO" && "$PROFDATA" merge -o engine.profdata -weighted-input=1,gate -weighted-input=1000,small) &&
           build_engine "$target" "-Cprofile-use=$profile"; } >"$log" 2>&1; then
      tail -n 40 "$log" >&2
      fail "the build of $target from its profile failed; the full log is $log"
    fi
    [ -z "${CI:-}" ] || cat "$log"
    # Removed first: macOS kills a binary that is overwritten in place after it has run.
    rm -f "$bin" "$bin.exe"
    cp "$PGO/$target/release/$(basename "$bin")" "$stage/"
  fi
  ok "built  $(wc -c < "$bin" | tr -d ' ') bytes, recognizer $(wc -c < "$ocr" | tr -d ' ') bytes, assist $(wc -c < "$assist" | tr -d ' ') bytes"

  # The glibc floor, so it cannot creep up unnoticed: a gnu binary loads only on a glibc at least
  # as new as every GLIBC_ version it references, weak symbols included (0.65.0's 2.39 came from
  # two weak ones, linked on ubuntu-24.04).
  case "$target" in
    *-linux-gnu)
      command -v objdump >/dev/null || fail "objdump is not on PATH, so the glibc floor of $target cannot be checked."
      for f in "$bin" "$ocr" "$assist"; do
        need="$(glibc_need "$f" || true)"
        [ -n "$need" ] || fail "objdump -T found no GLIBC_ version in $f."
        [ "$(printf '%s\n' "$GLIBC_FLOOR" "$need" | sort -V | tail -n 1)" = "$GLIBC_FLOOR" ] || \
          fail "$(basename "$f") needs glibc $need; the floor is $GLIBC_FLOOR (docs/INSTALL.md)." \
               "The symbols at $need:" "$(objdump -T "$f" | grep "GLIBC_$need")"
        ok "$(basename "$f") needs glibc $need, floor $GLIBC_FLOOR"
      done ;;
  esac

  state="compiled"
  if [ -n "$profile" ]; then
    fp="$(fingerprint "$bin")"
    require_produced "$fp" "$target"
    small="$(small_fingerprint "$bin")"
    [ "$fp $small" = "$instrumented_fp $instrumented_small" ] || fail "$target's engine, built from its profile, produced DIFFERENT artifacts than the instrumented one." \
         "A profile may change how fast the engine is and nothing else. Do not release." \
         "$(diff <(printf '%s\n' "$instrumented_fp" "$instrumented_small") <(printf '%s\n' "$fp" "$small") || true)"
    # Kept beside the tarball: it is what `--assemble` compares across runners, and what a locally
    # built binary is compared against with `--fingerprint-only`.
    printf '%s\n' "$fp" > "$OUT/ethos-parser-$version-$target.fingerprint"
    if [ "$target" = "$NATIVE" ]; then
      native_fp="$fp"
      state="verified"
      ok "executed on this host — this is the reference fingerprint"
    elif [ -n "$native_fp" ] && [ "$fp" = "$native_fp" ]; then
      state="verified"
      ok "executed on this host — every artifact digest equal to $NATIVE"
    elif [ -n "$native_fp" ]; then
      fail "$target produced DIFFERENT artifacts than $NATIVE." \
           "This is the determinism claim failing, not a packaging problem." \
           "Do not release. Diff the fingerprints and find out why."
    fi
  else
    note "this host cannot execute $target — built without a profile, packaged as 'compiled', not 'verified'"
  fi

  archive_holds_only "$stage" "$(basename "$bin")" "$(basename "$ocr")" "$(basename "$assist")" \
    LICENSE NOTICE README.md
  ok "holds the three binaries, LICENSE, NOTICE and README.md, and no other file"
  tar -czf "$OUT/ethos-parser-$version-$target.tar.gz" -C "$OUT" "$(basename "$stage")"
  rm -rf "$stage"
  ok "packaged ethos-parser-$version-$target.tar.gz"

  built+=("$target"); states+=("$state")
  echo
done

rm -rf "$PGO"
[ ${#built[@]} -gt 0 ] || fail "nothing was built"
# The native target, where it is asked for, is built first; a run without its archive has no
# reference to verify against, whichever binary was missing (review). `--target` another skips it.
[ "${TARGETS[0]}" != "$NATIVE" ] || [ "${built[0]}" = "$NATIVE" ] || \
  fail "the native target $NATIVE produced no archive" \
       "Each binary it lacked is named above. A release needs the native archive."

{
  echo "# ethos-parser $version — release artifacts"
  echo "#"
  echo "# state 'verified' means the archive's binaries, ethos-parser, ethos-parser-ocr and"
  echo "# ethos-parser-assist, were EXECUTED on the build host and every artifact digest over the"
  echo "# gate corpus equalled the native build's. State 'compiled' means they were built and never"
  echo "# run: this host could not execute them. A compiled artifact is not evidence of anything"
  echo "# about the platform it targets. See docs/OPEN-WORK.md, item 6.1 (cross-OS byte identity)."
  echo "#"
  for i in "${!built[@]}"; do
    echo "# ${built[$i]}  ->  ${states[$i]}"
  done
  echo
  (cd "$OUT" && sums)
} > "$OUT/SHA256SUMS.txt"

echo "SHA256SUMS.txt"
sed 's/^/  /' "$OUT/SHA256SUMS.txt"
echo
verified=0
for s in "${states[@]}"; do [ "$s" = "verified" ] && verified=$((verified+1)); done
echo "release-artifacts: ${#built[@]} artifact(s), $verified verified, $(( ${#built[@]} - verified )) compiled-only."
[ "$verified" -eq "${#built[@]}" ] || echo "A release note must not imply the compiled-only artifacts were tested."
