#!/usr/bin/env bash
# Build omnipanel-native with the already-installed stable rustc (1.99.1).
# Does not rustup install/update. Single job, no incremental, no debuginfo.
# Refuse to start unless MemAvailable is high enough; do not guess through OOM.
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-/workspace/omnipanel-native-mvp/target-rs199}"
export CARGO_INCREMENTAL=0
export CARGO_TERM_COLOR=never
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-1}"
# 4 GiB floor: public reports show a single rustc can still peak in the
# multi-GB range; this host has no swap. Official refs:
# https://doc.rust-lang.org/stable/cargo/guide/build-performance.html
# https://doc.rust-lang.org/stable/cargo/reference/config.html (build.jobs)
# https://github.com/rust-lang/cargo/issues/17205
MIN_KB=4194304
avail_kb=$(awk '/MemAvailable:/ {print $2}' /proc/meminfo)
echo "rustc: $(rustc +stable --version)"
echo "MemAvailable_kB=$avail_kb CARGO_BUILD_JOBS=$CARGO_BUILD_JOBS TARGET=$CARGO_TARGET_DIR"
if [ "${avail_kb:-0}" -lt "$MIN_KB" ]; then
  echo "Refusing to start: need at least 4 GiB MemAvailable for a -j1 gpui-kit compile (host has no swap)." >&2
  echo "Current MemAvailable is $((avail_kb/1024)) MiB." >&2
  exit 78
fi
exec cargo +stable build -p omnipanel-native -j"${CARGO_BUILD_JOBS}"
