#!/bin/sh
# An assist binary that asks no server, for the CLI's tests (decision #149, assist/README.md): it
# states the identity in FAKE_ASSIST_IDENTITY and exits FAKE_ASSIST_IDENTITY_EXIT; on `ask SERVER
# FILE PAGES [MODEL] <PDF` it writes its argv to FAKE_ASSIST_LOG, the PDF it read to
# FAKE_ASSIST_LOG.pdf and the key it was given to FAKE_ASSIST_LOG.key, copies FAKE_ASSIST_REPLIES
# to FILE when set, says FAKE_ASSIST_SAYS on stderr, and exits FAKE_ASSIST_EXIT. With
# FAKE_ASSIST_NOISE, it first writes that many bytes to stderr, before reading the PDF. On `render
# --without-images - PAGE -` (decision #199) it reads the PDF from stdin, appends PAGE to
# FAKE_ASSIST_LOG.pages when FAKE_ASSIST_LOG is set, and writes the file FAKE_ASSIST_PNG to stdout,
# or says FAKE_ASSIST_SAYS on stderr and exits FAKE_ASSIST_EXIT when that is set. A FAKE_ASSIST_PNG
# it cannot read exits 2, which no page refusal is, so a broken fixture ends the run rather than
# reading as `render-failed`. The real binary's protocol is held by assist/tests/.
case "$1" in
identity)
    printf '%s\n' "$FAKE_ASSIST_IDENTITY"
    exit "${FAKE_ASSIST_IDENTITY_EXIT:-0}"
    ;;
ask)
    printf '%s\n' "$@" >"$FAKE_ASSIST_LOG"
    if [ -n "${FAKE_ASSIST_NOISE-}" ]; then
        head -c "$FAKE_ASSIST_NOISE" /dev/zero | tr '\0' x >&2
        echo >&2
    fi
    cat >"$FAKE_ASSIST_LOG.pdf"
    printf '%s' "${ETHOS_PARSER_ASSIST_KEY-}" >"$FAKE_ASSIST_LOG.key"
    if [ -n "${FAKE_ASSIST_REPLIES-}" ]; then cp "$FAKE_ASSIST_REPLIES" "$3"; fi
    if [ -n "${FAKE_ASSIST_SAYS-}" ]; then printf '%s\n' "$FAKE_ASSIST_SAYS" >&2; fi
    exit "${FAKE_ASSIST_EXIT:-0}"
    ;;
render)
    [ "$2" = --without-images ] && [ "$3" = - ] && [ "$5" = - ] || exit 2
    cat >/dev/null
    if [ -n "${FAKE_ASSIST_LOG-}" ]; then printf '%s\n' "$4" >>"$FAKE_ASSIST_LOG.pages"; fi
    if [ -n "${FAKE_ASSIST_EXIT-}" ]; then
        printf '%s\n' "${FAKE_ASSIST_SAYS-}" >&2
        exit "$FAKE_ASSIST_EXIT"
    fi
    cat "$FAKE_ASSIST_PNG" || exit 2
    ;;
*) exit 2 ;;
esac
