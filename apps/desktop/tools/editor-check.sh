#!/bin/bash
# The check that protects somebody's song collection: the editor with the real engine on COPIES of songs. Every song is
# opened and left (nothing on the disk may change), then one note of each is moved (one line of each chart may change).
# Then the first kept version of each is put back: every file is the original again.
# The same again in a new data folder into which the projects were imported, and for a song the engine made itself.
#   tools/editor-check.sh <program> <work folder> <folder of songs> <data folder of a song made with the engine> <song>...
# The work folder is emptied. The engine's models are not needed.
set -u
APP=$1 W=$2 SONGS=$3 MADE=$4; shift 4
HERE=$(cd "$(dirname "$0")" && pwd); FAILED=0
rm -rf "$W"; mkdir -p "$W/direct/library" "$W/generated/library"; W=$(cd "$W" && pwd)
for song in "$@"; do cp -a "$SONGS/$song" "$W/direct/library/"; done
chmod -R u+w "$W"

sums() { (cd "$1/library" && find . -type f -print0 | sort -z | xargs -0 sha256sum); }

# run <set> <part>: what it changed is in <set>/changed-<part>.txt
run() {
  local set=$W/$1 part=$2
  rm -rf "$set/before"; cp -a "$set/library" "$set/before"
  sums "$set" > "$set/sums-before.txt"
  WIDTH=1920 HEIGHT=1080 timeout 260 "$HERE/nested.sh" "$APP" --data-dir "$set/data" --songs "$set/library" \
    --engine-folder "$HERE/../../../creator/backend" --engine-python "$HERE/../../../.venv/bin/python" --usdb-url http://127.0.0.1:9 --check "$set/check-$part" --check-part "$part" --check-seconds 240 > "$set/log-$part.txt" 2>&1
  local code=$?
  sums "$set" > "$set/sums-after.txt"
  diff "$set/sums-before.txt" "$set/sums-after.txt" > "$set/changed-$part.txt"
  local files; files=$(grep '^[<>]' "$set/changed-$part.txt" | sed 's/^[<>] [0-9a-f]*  //' | sort -u)
  echo "== $1, $part: exit $code, $(wc -l < "$set/sums-before.txt") files, changed: $([ -n "$files" ] && wc -l <<< "$files" || echo 0)"
  [ $code = 0 ] || FAILED=1
  [ "$part" != editor-restore ] || return
  if [ "$part" != editor-edit ]; then
    [ -z "$files" ] || { echo "$files"; FAILED=1; }
    return
  fi
  [ "$(wc -l <<< "$files")" = "$(find "$set/library" -name "*.txt" | wc -l)" ] || { echo "not every chart, or more than the charts"; FAILED=1; }
  while IFS= read -r file; do
    echo "-- $file: $(diff -a "$set/before/$file" "$set/library/$file" | grep -ac '^>') lines"
    [ "${file##*.}" = txt ] || { echo "not a chart"; FAILED=1; continue; }
    python3 "$HERE/chart-diff.py" "$set/before/$file" "$set/library/$file" || FAILED=1
  done <<< "$files"
}

# other_data <set> <data folder> <its song folder>: that data folder as another computer's, its songs being those of the set
other_data() {
  # With their times: by these the engine knows that a file is still the one of the song folder
  cp -a "$2" "$W/$1/other-data"; rm -rf "$W/$1/other-data/models" "$W/$1/other-data/tools"
  sed -i "s#$3/#$W/$1/library/#g" "$W/$1"/other-data/sessions/*.json
}

run direct editor-look
mkdir -p "$W/imported"; cp -a "$W/direct/library" "$W/imported/library"
other_data imported "$W/direct/data/creator" "$W/direct/library"
cp "$W/direct/sums-before.txt" "$W/direct/sums-original.txt"
run direct editor-edit
run direct editor-restore
diff "$W/direct/sums-original.txt" "$W/direct/sums-after.txt" && echo "every file is the original again" || FAILED=1

run imported editor-import
run imported editor-edit

made=$(python3 -c 'import glob,json,sys; print(json.load(open(glob.glob(sys.argv[1] + "/creator/sessions/*.json")[0]))["song_output"]["directory"])' "$MADE")
cp -a "$made" "$W/generated/library/"
other_data generated "$MADE/creator" "$(dirname "$made")"
run generated editor-import
run generated editor-edit
[ $FAILED = 0 ] && echo "NOTHING BUT THE EDITS CHANGED" || echo "FAILED"
exit $FAILED
