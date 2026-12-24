#!/usr/bin/env bash
# Launch the experimental Linux OmniPanel native GUI.
# Does not install packages, change the host keyboard layout, gsettings,
# Xft.dpi, or other system display settings, or connect to production.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BIN="${OMNIPANEL_NATIVE_BIN:-$ROOT/target-rs199/debug/omnipanel-native}"
if [ ! -x "$BIN" ]; then
  # Packed layout: binary sits next to this script.
  if [ -x "$(cd "$(dirname "$0")" && pwd)/omnipanel-native" ]; then
    BIN="$(cd "$(dirname "$0")" && pwd)/omnipanel-native"
  fi
fi
if [ ! -x "$BIN" ]; then
  echo "omnipanel-native not found at $BIN" >&2
  echo "Build first: CARGO_BUILD_JOBS=1 $ROOT/scripts/build-native.sh" >&2
  exit 1
fi
export OMNIPANEL_NATIVE_HOME="${OMNIPANEL_NATIVE_HOME:-$HOME/.omnipd-native}"
mkdir -p "$OMNIPANEL_NATIVE_HOME"

# Round 10 GUI: first launch window.scale_factor stayed 1.0; explicit
# GPUI_X11_SCALE_FACTOR=1.5 made type readable. Auto-detect from
# Xft.dpi / GDK_SCALE / gsettings did not actually take effect. The
# launcher keeps 1.5 for this environment unless the user already set
# a scale or wrote an override file. It does not change the system.
if [ -z "${GPUI_X11_SCALE_FACTOR:-}" ] && [ -z "${OMNIPANEL_NATIVE_SCALE:-}" ]; then
  SCALE_FILE=""
  if [ -f "$OMNIPANEL_NATIVE_HOME/gui-scale" ]; then
    SCALE_FILE="$OMNIPANEL_NATIVE_HOME/gui-scale"
  elif [ -f "$ROOT/gui-scale" ]; then
    SCALE_FILE="$ROOT/gui-scale"
  elif [ -f "$(dirname "$BIN")/gui-scale" ]; then
    SCALE_FILE="$(dirname "$BIN")/gui-scale"
  fi
  if [ -n "$SCALE_FILE" ]; then
    export GPUI_X11_SCALE_FACTOR="$(tr -d '[:space:]' < "$SCALE_FILE")"
    echo "omnipanel-native launcher: GPUI_X11_SCALE_FACTOR=${GPUI_X11_SCALE_FACTOR} from ${SCALE_FILE} (explicit override, not auto-detect)" >&2
  else
    export GPUI_X11_SCALE_FACTOR=1.5
    echo "omnipanel-native launcher: GPUI_X11_SCALE_FACTOR=1.5 (this-desktop default after Round 10; not auto-detect). Override with GPUI_X11_SCALE_FACTOR, OMNIPANEL_NATIVE_SCALE, or $OMNIPANEL_NATIVE_HOME/gui-scale." >&2
  fi
elif [ -z "${GPUI_X11_SCALE_FACTOR:-}" ] && [ -n "${OMNIPANEL_NATIVE_SCALE:-}" ]; then
  export GPUI_X11_SCALE_FACTOR="$OMNIPANEL_NATIVE_SCALE"
  echo "omnipanel-native launcher: GPUI_X11_SCALE_FACTOR=${GPUI_X11_SCALE_FACTOR} from OMNIPANEL_NATIVE_SCALE" >&2
fi

exec "$BIN" "$@"
