#!/usr/bin/env bash
# Native store test of the desktop binary under a private Xvfb display, in a disposable
# profile (never the owner's XDG directories).
# Usage: native_store_smoke.sh <debug binary> <out-dir>
#
# Three launches of the real window:
#   1. save:   the lesson opens, the slider gets three Right key presses through X11
#              (xdotool), and a debug-only stand-in script for the stage 02 wiring sends
#              the value through the granted `thread_state_save` command. The database in
#              the profile must then hold scene {"param":58} (55 + 3) for the smoke thread.
#   2. verify: a restart with the same profile reads the thread back through
#              `thread_open`; the host logs the stored scene, nothing was migrated again.
#   3. newer:  a copy of the database (left in WAL mode) marked with a newer schema, opened through the
#              ATLAS_DATA_DIR override, is refused with `unsupported_version` and left
#              byte for byte unchanged; the window still opens (the D1 check still runs).
# Each launch must exit by itself with code 0 (debug smoke mode). Output in <out-dir>:
#   4. answer: (stage 02) a fresh store; the first sine task is answered with real keys
#              (Right x35, Enter) and a note is typed in the Notes sheet; the host logs
#              attempt_submit and note_save.
#   5. reopen: a restart shows the second task (the answer was kept) and the note; the
#              store holds at least one attempt and one note.
# native-store-*.log, native-store.png, native-store-answer.png, native-store-*db.json.
set -euo pipefail

BIN=$(realpath "$1")
OUT=$(realpath -m "$2")
INSPECT=${INSPECT:-$(dirname "$BIN")/examples/store_inspect}
WAIT_WINDOW_S=${WAIT_WINDOW_S:-90}
WAIT_EXIT_S=${WAIT_EXIT_S:-30}
THREAD=t-store-smoke
EXPECT_SCENE='{"param":58}'

[[ -x "$INSPECT" ]] || { echo "native-store: FAIL missing $INSPECT (cargo build -p atlas-store --example store_inspect)"; exit 1; }

mkdir -p "$OUT/native-profiles"
PROFILE=$(mktemp -d "$OUT/native-profiles/store-XXXXXX")
mkdir -p "$PROFILE"/{config,data,cache,runtime}
chmod 700 "$PROFILE/runtime"
DB="$PROFILE/data/atlas/atlas.sqlite3"

XVFB_PID=""
APP_PID=""
cleanup() {
  [[ -n "$APP_PID" ]] && kill "$APP_PID" 2>/dev/null || true
  [[ -n "$XVFB_PID" ]] && kill "$XVFB_PID" 2>/dev/null || true
}
trap cleanup EXIT

# Private X display with a fresh cookie (same pattern as native_smoke.sh).
DISPFILE="$PROFILE/display"
AUTH="$PROFILE/Xauthority"
: >"$AUTH"
chmod 600 "$AUTH"
COOKIE=$(od -An -N16 -tx1 /dev/urandom | tr -d ' \n')
echo "ffff 0000  0000  0012 4d49542d4d414749432d434f4f4b49452d31 0010 $COOKIE" | xauth -f "$AUTH" nmerge -
export XAUTHORITY="$AUTH"
Xvfb -displayfd 3 -auth "$AUTH" -screen 0 1280x800x24 -br -nolisten tcp 3>"$DISPFILE" 2>"$OUT/xvfb-store.log" &
XVFB_PID=$!
for _ in $(seq 1 100); do
  [[ -s "$DISPFILE" ]] && break
  sleep 0.1
done
[[ -s "$DISPFILE" ]] || { echo "native-store: Xvfb did not start"; exit 1; }
DISP=":$(tr -d '[:space:]' <"$DISPFILE")"
echo "native-store: Xvfb on $DISP"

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

# launch <log> <env assignments...>: starts the app in the profile, sets APP_PID.
launch() {
  local log=$1
  shift
  : >"$log"
  env -u WAYLAND_DISPLAY -u DBUS_SESSION_BUS_ADDRESS -u ATLAS_DATA_DIR -u CRASTUM_DATA_DIR \
    DISPLAY="$DISP" GDK_BACKEND=x11 \
    XDG_CONFIG_HOME="$PROFILE/config" XDG_DATA_HOME="$PROFILE/data" \
    XDG_CACHE_HOME="$PROFILE/cache" XDG_RUNTIME_DIR="$PROFILE/runtime" \
    NO_AT_BRIDGE=1 WEBKIT_DISABLE_DMABUF_RENDERER=1 LIBGL_ALWAYS_SOFTWARE=1 \
    "$@" \
    dbus-run-session --config-file="$BUSCONF" -- "$BIN" >"$log" 2>&1 &
  APP_PID=$!
}

# wait_title: waits for the lesson window showing the native value; prints the window ID.
wait_title() {
  local deadline=$((SECONDS + WAIT_WINDOW_S)) wid t
  while ((SECONDS < deadline)); do
    kill -0 "$APP_PID" 2>/dev/null || return 1
    for wid in $(DISPLAY="$DISP" xdotool search --name 'Crastum' 2>/dev/null || true); do
      t=$(DISPLAY="$DISP" xprop -id "$wid" _NET_WM_NAME 2>/dev/null | sed -n 's/^_NET_WM_NAME(UTF8_STRING) = "\(.*\)"$/\1/p')
      if [[ "$t" == *0.8192* && "$t" == *native* ]]; then
        echo "$wid"
        return 0
      fi
    done
    sleep 0.25
  done
  return 1
}

# wait_exit <log>: the app must quit by itself with code 0.
wait_exit() {
  local deadline=$((SECONDS + WAIT_EXIT_S)) rc=""
  while ((SECONDS < deadline)); do
    if ! kill -0 "$APP_PID" 2>/dev/null; then
      rc=0
      wait "$APP_PID" || rc=$?
      break
    fi
    sleep 0.25
  done
  if [[ -z "$rc" ]]; then
    echo "native-store: FAIL app did not exit within ${WAIT_EXIT_S}s"
    tail -n 30 "$1"
    kill "$APP_PID" 2>/dev/null || true
    APP_PID=""
    return 1
  fi
  APP_PID=""
  echo "native-store: app exit code $rc"
  [[ "$rc" == 0 ]]
}

need() { # need <log> <fixed string> <what>
  if ! grep -qF -- "$2" "$1"; then
    echo "native-store: FAIL $3 (missing: $2)"
    tail -n 30 "$1"
    exit 1
  fi
}

# ---- 1. save -------------------------------------------------------------------------
LOG1="$OUT/native-store-save.log"
launch "$LOG1" ATLAS_SMOKE_STORE=save ATLAS_SMOKE_EXIT_MS=1500
echo "native-store: save run started (pid $APP_PID)"
WID=$(wait_title) || { echo "native-store: FAIL lesson window did not show the native value"; tail -n 30 "$LOG1"; exit 1; }
sleep 1
# No window manager on Xvfb: give the window the X input focus, then press real keys.
DISPLAY="$DISP" xdotool windowfocus --sync "$WID" 2>/dev/null || DISPLAY="$DISP" xdotool windowfocus "$WID"
DISPLAY="$DISP" xdotool key --delay 120 Right Right Right
sleep 0.6
DISPLAY="$DISP" import -window root "$OUT/native-store.png"
echo "native-store: screenshot $OUT/native-store.png"
wait_exit "$LOG1"
# The schema this build migrates to (stage 03 wrote 3; stage 04 adds migration 4).
SCHEMA=$(sed -n 's/^pub const SCHEMA_VERSION: u32 = \([0-9][0-9]*\);$/\1/p' crates/store/src/migrate.rs)
[[ -n $SCHEMA ]] || { echo "native-store: FAIL no SCHEMA_VERSION in crates/store/src/migrate.rs"; exit 1; }
need "$LOG1" "atlas-desktop: store ready schema=$SCHEMA migrated_from=0" "the first launch did not create the store"
need "$LOG1" "atlas-desktop: command thread_create ok" "the smoke thread was not created through IPC"
need "$LOG1" "atlas-desktop: command thread_state_save ok" "no thread_state_save reached the host"
need "$LOG1" "atlas-desktop: smoke store saved thread $THREAD" "the host did not see the save"
[[ -f "$DB" ]] || { echo "native-store: FAIL no database at the D-14 location in the profile"; exit 1; }
"$INSPECT" "$DB" --thread "$THREAD" >"$OUT/native-store-db.json"
"$INSPECT" "$DB" >>"$OUT/native-store-db.json"
echo "native-store: database (read-only inspection):"
cat "$OUT/native-store-db.json"
python - "$OUT/native-store-db.json" "$EXPECT_SCENE" "$SCHEMA" <<'PY'
import json, sys
lines = open(sys.argv[1]).read().splitlines()
state, status = json.loads(lines[0]), json.loads(lines[1])
want = json.loads(sys.argv[2])
schema = int(sys.argv[3])
if state is None or state.get("scene") != want:
    sys.exit(f"native-store: FAIL stored scene {state and state.get('scene')} != {want}")
if status["schema_version"] != schema or status["inventory"]["thread_states"] < 1:
    sys.exit(f"native-store: FAIL unexpected status {status}")
print(f"native-store: stored scene {state['scene']} at seq {state['seq']}, schema {status['schema_version']}")
PY

# ---- 2. verify after restart ---------------------------------------------------------
LOG2="$OUT/native-store-verify.log"
launch "$LOG2" ATLAS_SMOKE_STORE=verify ATLAS_SMOKE_EXIT_MS=500
echo "native-store: verify run started (pid $APP_PID)"
wait_exit "$LOG2"
need "$LOG2" "atlas-desktop: store ready schema=$SCHEMA migrated_from=$SCHEMA" "the restart did not reopen the same store"
need "$LOG2" "atlas-desktop: command thread_open ok" "thread_open did not succeed"
need "$LOG2" "atlas-desktop: smoke store reopened thread $THREAD scene $EXPECT_SCENE" "the restart did not read the saved scene"

# ---- 3. newer schema is refused, file untouched --------------------------------------
NEWER="$PROFILE/newer"
mkdir -p "$NEWER"
cp "$DB" "$NEWER/atlas.sqlite3"
python - "$NEWER/atlas.sqlite3" <<'PY'
import sqlite3, sys
c = sqlite3.connect(sys.argv[1])
c.execute("PRAGMA user_version=99")
c.commit()
c.close()
# Left in WAL mode, as Atlas leaves it (header byte 18 = 2).
assert open(sys.argv[1], "rb").read(20)[18] == 2, "not a WAL database"
PY
BEFORE=$(sha256sum "$NEWER/atlas.sqlite3" | cut -d' ' -f1)
LOG3="$OUT/native-store-newer.log"
launch "$LOG3" ATLAS_SMOKE_EXIT_MS=500 ATLAS_DATA_DIR="$NEWER"
echo "native-store: newer-schema run started (pid $APP_PID)"
wait_title >/dev/null || { echo "native-store: FAIL the window did not open with an unavailable store"; tail -n 30 "$LOG3"; exit 1; }
wait_exit "$LOG3"
need "$LOG3" "atlas-desktop: store unavailable error=unsupported_version" "a newer schema was not refused"
AFTER=$(sha256sum "$NEWER/atlas.sqlite3" | cut -d' ' -f1)
if [[ "$BEFORE" != "$AFTER" ]]; then
  echo "native-store: FAIL the newer database was modified"
  exit 1
fi
if ls "$NEWER" | grep -qv '^atlas.sqlite3$'; then
  echo "native-store: FAIL files were created next to the newer database: $(ls "$NEWER" | tr '\n' ' ')"
  exit 1
fi
echo "native-store: newer schema refused, file unchanged ($AFTER)"

# ---- 4. stage 02: answer a task and write a note with real keys ---------------------
# A separate data directory (ATLAS_DATA_DIR), so the store starts empty. The debug script
# only moves the focus (slider, then Notes, then the note field); the answer (35 x Right:
# 55 -> 90 degrees, the highest point), Enter, the note text and Escape are X11 key presses.
ANSWER_DIR="$PROFILE/answer"
mkdir -p "$ANSWER_DIR"
NOTE_TEXT="Sine is the height of the point"
LOG4="$OUT/native-store-answer.log"
wait_log() { # wait_log <log> <fixed string> <seconds>
  local deadline=$((SECONDS + $3))
  while ((SECONDS < deadline)); do
    grep -qF -- "$2" "$1" && return 0
    kill -0 "$APP_PID" 2>/dev/null || return 1
    sleep 0.2
  done
  return 1
}
launch "$LOG4" ATLAS_SMOKE_STORE=answer ATLAS_SMOKE_EXIT_MS=1500 ATLAS_DATA_DIR="$ANSWER_DIR"
echo "native-store: answer run started (pid $APP_PID)"
WID=$(wait_title) || { echo "native-store: FAIL lesson window did not open"; tail -n 30 "$LOG4"; exit 1; }
wait_log "$LOG4" "atlas-desktop: command session_begin ok" 30 || { echo "native-store: FAIL the first task did not open"; tail -n 30 "$LOG4"; exit 1; }
sleep 1
DISPLAY="$DISP" xdotool windowfocus --sync "$WID" 2>/dev/null || DISPLAY="$DISP" xdotool windowfocus "$WID"
# shellcheck disable=SC2046
DISPLAY="$DISP" xdotool key --delay 40 $(printf 'Right %.0s' $(seq 1 35))
sleep 0.5
DISPLAY="$DISP" xdotool key Return
wait_log "$LOG4" "atlas-desktop: command attempt_submit ok" 15 || { echo "native-store: FAIL Enter did not submit the answer"; tail -n 30 "$LOG4"; exit 1; }
sleep 1
DISPLAY="$DISP" import -window root "$OUT/native-store-answer.png"
DISPLAY="$DISP" xdotool key Return
sleep 1
DISPLAY="$DISP" xdotool type --delay 30 "$NOTE_TEXT"
sleep 0.2
DISPLAY="$DISP" xdotool key Escape
wait_exit "$LOG4"
need "$LOG4" "atlas-desktop: command attempt_submit ok" "the answer did not reach the host"
need "$LOG4" "atlas-desktop: command note_save ok" "the note did not reach the host"

# ---- 5. stage 02: after a restart the UI finds the answer and the note -------------
LOG5="$OUT/native-store-reopen.log"
launch "$LOG5" ATLAS_SMOKE_STORE=reopen ATLAS_SMOKE_EXIT_MS=500 ATLAS_DATA_DIR="$ANSWER_DIR"
echo "native-store: reopen run started (pid $APP_PID)"
wait_exit "$LOG5"
# The lesson opened on the second task (the first was solved before the restart) and the
# Notes sheet shows the note typed before it.
need "$LOG5" "atlas-desktop: smoke store reopened in the UI: smoke-reopen task=sine-30 note=$NOTE_TEXT" "the restart did not show the answer and the note"
"$INSPECT" "$ANSWER_DIR/atlas.sqlite3" >"$OUT/native-store-answer-db.json"
python - "$OUT/native-store-answer-db.json" <<'PY'
import json, sys
status = json.loads(open(sys.argv[1]).read().splitlines()[0])
inv = status["inventory"]
if inv["attempts"] < 1 or inv["notes"] < 1:
    sys.exit(f"native-store: FAIL the store lacks the attempt or the note: {inv}")
print(f"native-store: stored attempts {inv['attempts']}, notes {inv['notes']}")
PY
echo "native-store: answer and note found after restart" | tee -a "$LOG5"

# Screenshot of the save run must show rendered content.
python - "$OUT/native-store.png" <<'PY'
import sys
from PIL import Image
img = Image.open(sys.argv[1]).convert("RGB")
w, h = img.size
distinct = len(img.getcolors(maxcolors=w * h))
print(f"native-store: screenshot {w}x{h}, distinct colours {distinct}")
if distinct < 50:
    sys.exit("native-store: FAIL screenshot looks blank")
PY
echo "native-store: PASS"
