#!/usr/bin/env bash
# Cargo's runner for the test step (check.sh): runs one test binary and logs each test's time.
#
# Usage: TEST_TIMES=DIR scripts/test-times.sh BINARY [ARG]...
#   DIR gets one file per binary, a line per test: `ok some::test <1.234s>`.
#
# libtest prints times only behind an unstable flag; RUSTC_BOOTSTRAP is set for the test binary
# alone, so no crate is compiled any differently for it.
set -euo pipefail

bin=$1
shift
if [[ -z ${TEST_TIMES:-} ]] || ! "$bin" --help 2>/dev/null | grep -q -- --report-time; then
  exec "$bin" "$@"
fi
RUSTC_BOOTSTRAP=1 exec "$bin" -Z unstable-options --report-time \
  --logfile "$TEST_TIMES/${bin##*/}" "$@"
