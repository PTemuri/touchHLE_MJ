#!/bin/sh
# Replays an input recording on a connected Android device while simpleperf
# samples touchHLE's emulator process, then prints where the CPU time went.
# See dev-docs/performance.md.
#
# Usage: dev-scripts/profile-on-android.sh <app.ipa> <recording.txt> [seconds]
#
# Samples for [seconds] (default 60) from a fresh save. Needs the Android NDK
# (ANDROID_NDK_HOME) for the host side of simpleperf, and the unstripped
# libtouchHLE.so of the installed build in target/aarch64-linux-android/release.
# Leaves perf.data and the reports in ./profile/.
#
# Environment:
#   TOUCHHLE_PACKAGE  Android package of the touchHLE build to use
#                     (default: org.touchhle.android.unofficial)
#   PROFILE_START     Seconds from starting the app to starting to sample
#                     (default 25, past Mega Jump's loading)

set -eu

if [ $# -lt 2 ]; then
    sed -n '2,19p' "$0" | sed 's/^# \{0,1\}//'
    exit 64
fi

IPA=$1
RECORDING=$2
SECONDS_TO_SAMPLE=${3:-60}
PACKAGE=${TOUCHHLE_PACKAGE:-org.touchhle.android.unofficial}
DIR=/sdcard/Android/data/$PACKAGE/files
HERE=$(cd "$(dirname "$0")" && pwd)
LIBS=$HERE/../target/aarch64-linux-android/release
SIMPLEPERF=$ANDROID_NDK_HOME/simpleperf
OUT=profile

if adb shell dumpsys trust | grep -q 'deviceLocked=1'; then
    echo "The device is locked"
    exit 2
fi

SANDBOX=$(python3 - "$IPA" <<'EOF'
import plistlib, sys, zipfile
with zipfile.ZipFile(sys.argv[1]) as ipa:
    name = next(n for n in ipa.namelist() if n.count('/') == 2 and n.endswith('.app/Info.plist'))
    info = plistlib.loads(ipa.read(name))
version = info.get('CFBundleShortVersionString') or info.get('CFBundleVersion') or ''
version = ''.join(c if c.isalnum() or c in '.-' else '_' for c in version)
print(info['CFBundleIdentifier'] + ('_' + version if version else ''))
EOF
)

cleanup() {
    adb shell "rm -f '$DIR/touchHLE_apps/replay-app.ipa' '$DIR/replay-input.txt' /data/local/tmp/touchHLE.perf.data" >/dev/null 2>&1 || true
    adb shell am force-stop "$PACKAGE" >/dev/null 2>&1 || true
}
trap cleanup EXIT

adb shell am force-stop "$PACKAGE"
adb shell "mkdir -p '$DIR/touchHLE_apps'; rm -rf '$DIR/touchHLE_sandbox/$SANDBOX'" >/dev/null
adb push "$IPA" "$DIR/touchHLE_apps/replay-app.ipa" >/dev/null
adb push "$RECORDING" "$DIR/replay-input.txt" >/dev/null
adb shell "am start -n $PACKAGE/org.touchhle.android.MainActivity --es app replay-app.ipa --es options '--replay-input=replay-input.txt --exit-after-replay'" >/dev/null
adb shell sleep "${PROFILE_START:-25}"
# Hardware counters and sampling another app's process are not open to the
# shell on every device; sampling the CPU clock as the app itself is.
adb shell simpleperf record --app "$PACKAGE" -e cpu-clock -f 1000 \
    --duration "$SECONDS_TO_SAMPLE" -o /data/local/tmp/touchHLE.perf.data >/dev/null 2>&1

mkdir -p "$OUT"
adb pull /data/local/tmp/touchHLE.perf.data "$OUT/perf.data" >/dev/null
(cd "$OUT" && python3 "$SIMPLEPERF/binary_cache_builder.py" -i perf.data -lib "$LIBS" >/dev/null)
HOST_SIMPLEPERF=$(ls "$SIMPLEPERF"/bin/darwin/*/simpleperf "$SIMPLEPERF"/bin/linux/*/simpleperf 2>/dev/null | head -1)
"$HOST_SIMPLEPERF" report -i "$OUT/perf.data" --symfs "$OUT/binary_cache" --sort dso \
    > "$OUT/by-library.txt"
"$HOST_SIMPLEPERF" report -i "$OUT/perf.data" --symfs "$OUT/binary_cache" --sort dso,symbol \
    > "$OUT/by-function.txt"
sed -n '1,30p' "$OUT/by-library.txt"
grep -m 40 '%' "$OUT/by-function.txt"
