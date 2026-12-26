#!/usr/bin/env bash
# Native launch test of the desktop binary under a private Xvfb display.
# Usage: native_smoke.sh <binary> <out-dir>
#        ATLAS_NATIVE_ROUTE=<lesson|plan|lab|settings|...> ATLAS_NATIVE_THEME=<dark|light> native_smoke.sh ...
#
# Without ATLAS_NATIVE_ROUTE/THEME: the D1 lesson check, output native.png and native.log.
# With them: the app opens that screen in that theme (debug-only preset seeded before the page
# loads) and the output is native-<route>-<theme>.{png,log}. The lesson preset keeps every D1
# check below; other screens must show their page title instead of the native value.
#
# Passes only when all of these hold:
#   1. the binary logs that the Tauri command `sine_height` served angle 55,
#   2. the X11 window title (set from document.title by the native host) shows the
#      value 0.8192 with source "native", which the UI writes only after the
#      command result arrives through the Tauri bridge,
#   3. a screenshot of the display is saved and is not blank,
#   4. the process exits by itself with code 0 (smoke mode: ATLAS_SMOKE_EXIT_MS).
set -euo pipefail

BIN=$(realpath "$1")
OUT=$(realpath -m "$2")
EXPECT_VALUE=${EXPECT_VALUE:-0.8192}
WAIT_WINDOW_S=${WAIT_WINDOW_S:-90}
WAIT_EXIT_S=${WAIT_EXIT_S:-30}

ROUTE=${ATLAS_NATIVE_ROUTE:-}
THEME=${ATLAS_NATIVE_THEME:-}
PRESET_ENV=()
if [[ -n "$ROUTE" || -n "$THEME" ]]; then
  ROUTE=${ROUTE:-lesson}
  THEME=${THEME:-dark}
  case "$ROUTE" in lesson | plan | practice | lab | library | skills | settings) ;; *)
    echo "native-smoke: unknown route '$ROUTE'"
    exit 2
    ;;
  esac
  case "$THEME" in dark | light) ;; *)
    echo "native-smoke: unknown theme '$THEME'"
    exit 2
    ;;
  esac
  NAME="native-$ROUTE-$THEME"
  PRESET_ENV=(ATLAS_SMOKE_ROUTE="$ROUTE" ATLAS_SMOKE_THEME="$THEME")
else
  ROUTE=lesson
  THEME=dark
  NAME=native
fi
# Window title the UI sets once the screen is ready (ui/src/shell: "<page> · Crastum").
case "$ROUTE" in
  lesson) EXPECT_TITLE="" ;;
  plan) EXPECT_TITLE="My plan · Crastum" ;;
  practice) EXPECT_TITLE="Practice · Crastum" ;;
  lab) EXPECT_TITLE="Lab · Crastum" ;;
  library) EXPECT_TITLE="Library · Crastum" ;;
  skills) EXPECT_TITLE="Skills · Crastum" ;;
  settings) EXPECT_TITLE="Settings · Crastum" ;;
esac
# Dominant background of the content area per theme (ui/src/lib/design/tokens.css).
case "$THEME" in
  dark) EXPECT_BG="12,13,14" ;;
  light) EXPECT_BG="ff,ff,ff" ;;
esac

mkdir -p "$OUT"
LOG="$OUT/$NAME.log"
SHOT="$OUT/$NAME.png"
: >"$LOG"

# Fresh, isolated profile per run: never touch the owner's real XDG directories.
mkdir -p "$OUT/native-profiles"
PROFILE=$(mktemp -d "$OUT/native-profiles/run-XXXXXX")
mkdir -p "$PROFILE"/{config,data,cache,runtime}
chmod 700 "$PROFILE/runtime"

XVFB_PID=""
APP_PID=""
cleanup() {
  [[ -n "$APP_PID" ]] && kill "$APP_PID" 2>/dev/null || true
  [[ -n "$XVFB_PID" ]] && kill "$XVFB_PID" 2>/dev/null || true
}
trap cleanup EXIT

# Private X display, number chosen by Xvfb itself.
DISPFILE="$PROFILE/display"
# Fresh MIT cookie in a wildcard entry (any display number), so Xvfb can still pick the number.
AUTH="$PROFILE/Xauthority"
: >"$AUTH"
chmod 600 "$AUTH"
COOKIE=$(od -An -N16 -tx1 /dev/urandom | tr -d ' \n')
echo "ffff 0000  0000  0012 4d49542d4d414749432d434f4f4b49452d31 0010 $COOKIE" | xauth -f "$AUTH" nmerge -
export XAUTHORITY="$AUTH"
Xvfb -displayfd 3 -auth "$AUTH" -screen 0 1280x800x24 -br -nolisten tcp 3>"$DISPFILE" 2>"$OUT/xvfb.log" &
XVFB_PID=$!
for _ in $(seq 1 100); do
  [[ -s "$DISPFILE" ]] && break
  sleep 0.1
done
[[ -s "$DISPFILE" ]] || { echo "native-smoke: Xvfb did not start"; cat "$OUT/xvfb.log"; exit 1; }
DISP=":$(tr -d '[:space:]' <"$DISPFILE")"
echo "native-smoke: Xvfb on $DISP"
# The display must refuse clients without the cookie.
if XAUTHORITY=/dev/null xprop -display "$DISP" -root >/dev/null 2>&1; then
  echo "native-smoke: Xvfb accepted a client without the cookie"
  exit 1
fi

# Private session bus without service directories: nothing on the host (portals,
# a11y, systemd user units) is activated by the test. The socket goes to /tmp because
# AF_UNIX paths are limited to 108 bytes and a deep checkout would overflow.
BUSCONF="$PROFILE/session-bus.conf"
cat >"$BUSCONF" <<BUS
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <type>session</type>
  <listen>unix:tmpdir=/tmp</listen>
  <auth>EXTERNAL</auth>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
  </policy>
</busconfig>
BUS

env -u WAYLAND_DISPLAY -u DBUS_SESSION_BUS_ADDRESS \
  DISPLAY="$DISP" GDK_BACKEND=x11 \
  XDG_CONFIG_HOME="$PROFILE/config" XDG_DATA_HOME="$PROFILE/data" \
  XDG_CACHE_HOME="$PROFILE/cache" XDG_RUNTIME_DIR="$PROFILE/runtime" \
  NO_AT_BRIDGE=1 WEBKIT_DISABLE_DMABUF_RENDERER=1 LIBGL_ALWAYS_SOFTWARE=1 \
  ATLAS_SMOKE_EXIT_MS=4000 "${PRESET_ENV[@]}" \
  dbus-run-session --config-file="$BUSCONF" -- "$BIN" >"$LOG" 2>&1 &
APP_PID=$!
echo "native-smoke: started $BIN (pid $APP_PID)"

# Wait for a window whose title carries the native result.
title=""
deadline=$((SECONDS + WAIT_WINDOW_S))
while ((SECONDS < deadline)); do
  if ! kill -0 "$APP_PID" 2>/dev/null; then
    echo "native-smoke: app exited before the window showed the value"
    break
  fi
  for wid in $(DISPLAY="$DISP" xdotool search --name 'Crastum' 2>/dev/null || true); do
    t=$(DISPLAY="$DISP" xprop -id "$wid" _NET_WM_NAME 2>/dev/null | sed -n 's/^_NET_WM_NAME(UTF8_STRING) = "\(.*\)"$/\1/p')
    if [[ -z "$EXPECT_TITLE" && "$t" == *"$EXPECT_VALUE"* && "$t" == *native* ]] ||
      [[ -n "$EXPECT_TITLE" && "$t" == "$EXPECT_TITLE" ]]; then
      title=$t
      break 2
    fi
  done
  sleep 0.25
done

if [[ -z "$title" ]]; then
  if [[ -n "$EXPECT_TITLE" ]]; then
    echo "native-smoke: FAIL no window titled '$EXPECT_TITLE' within ${WAIT_WINDOW_S}s"
  else
    echo "native-smoke: FAIL no window titled with value $EXPECT_VALUE and source native within ${WAIT_WINDOW_S}s"
  fi
  DISPLAY="$DISP" import -window root "$SHOT" 2>/dev/null && echo "native-smoke: diagnostic screenshot $SHOT"
  echo "--- app log (tail) ---"
  tail -n 40 "$LOG"
  exit 1
fi
echo "native-smoke: window title: $title"

# Let the WebView paint the final frame, then capture the whole display (overwrites the old shot).
sleep 0.5
DISPLAY="$DISP" import -window root "$SHOT"
echo "native-smoke: screenshot $SHOT"

# The app quits by itself in smoke mode; it must exit 0.
rc=""
deadline=$((SECONDS + WAIT_EXIT_S))
while ((SECONDS < deadline)); do
  if ! kill -0 "$APP_PID" 2>/dev/null; then
    rc=0
    wait "$APP_PID" || rc=$?
    break
  fi
  sleep 0.25
done
APP_PID_DONE=$APP_PID
APP_PID=""
if [[ -z "$rc" ]]; then
  echo "native-smoke: FAIL app did not exit within ${WAIT_EXIT_S}s"
  kill "$APP_PID_DONE" 2>/dev/null || true
  exit 1
fi
echo "native-smoke: app exit code $rc"

echo "--- app log ---"
cat "$LOG"
echo "---------------"

fail=0
if [[ "$ROUTE" == lesson ]]; then
  if ! grep -q 'atlas-desktop: command sine_height angle_deg=55 ' "$LOG"; then
    echo "native-smoke: FAIL log lacks the sine_height command line"
    fail=1
  fi
  if ! grep -q "atlas-desktop: window title .*${EXPECT_VALUE}.*native" "$LOG"; then
    echo "native-smoke: FAIL log lacks the native window title line"
    fail=1
  fi
fi
if [[ "$NAME" != native ]] && ! grep -q "atlas-desktop: smoke preset route=$ROUTE theme=$THEME" "$LOG"; then
  echo "native-smoke: FAIL the app did not apply the route/theme preset"
  fail=1
fi
if [[ "$rc" != 0 ]]; then
  echo "native-smoke: FAIL exit code $rc"
  fail=1
fi

# Screenshot must show the themed shell with rendered content, not a blank or black frame.
python - "$SHOT" "$EXPECT_BG" "$THEME" <<'PY' || fail=1
import sys
from PIL import Image
img = Image.open(sys.argv[1]).convert("RGB")
bg = tuple(int(c, 16) for c in sys.argv[2].split(","))
theme = sys.argv[3]
w, h = img.size
colors = img.getcolors(maxcolors=w * h)  # [(count, (r, g, b)), ...]
near_bg = sum(n for n, p in colors if all(abs(a - b) <= 3 for a, b in zip(p, bg)))
distinct = len(colors)
share = near_bg / (w * h)
print(f"native-smoke: screenshot {w}x{h}, {theme} background share {share:.2%}, distinct colours {distinct}")
if share < 0.30:
    sys.exit(f"native-smoke: FAIL {theme} background not dominant")
if distinct < 50:
    sys.exit("native-smoke: FAIL screenshot looks blank (too few colours)")
PY

if [[ $fail -ne 0 ]]; then
  exit 1
fi
echo "native-smoke: PASS"
