#!/bin/bash
# Under tools/heavy.sh, pass a release binary and a new folder for the private session.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../.." && pwd)
[ -n "${UK_OWN_SOUND:-}" ] || exec "$root/tools/own-sound.sh" "$0" "$@"
app=$(realpath "$1")
mkdir "$2"
work=$(realpath "$2")
mkdir -p "$work/data/settings"
"$here/evening-songs.py" "$work/songs" --sofa
echo '{"port":18976,"autoStart":false,"pinEnabled":false}' > "$work/data/settings/songbook.json"
base=http://127.0.0.1:18976
timeout 250 "$here/nested.sh" "$app" --data-dir "$work/data" --songs "$work/songs" --engine-folder /nowhere \
  --usdb-url http://127.0.0.1:9 --check "$work/check" --check-part sofa --check-sound --check-seconds 230 > "$work/app.log" 2>&1 &
session=$!
for _ in {1..450}; do
  [ -f "$work/check/ready.json" ] && break
  kill -0 "$session" || { tail "$work/app.log"; exit 1; }
  sleep .1
done
[ -f "$work/check/ready.json" ] || { tail "$work/app.log"; wait "$session"; exit 1; }
result=0
timeout 170 python3 "$root/crates/uk-songbook/tools/sofa_check.py" "$base" "$work/pictures" || result=$?
curl -fsS --max-time 5 -H 'Content-Type: application/json' -d '{"action":"add","name":"Check finished"}' "$base/api/singers" >/dev/null
wait "$session"
cat "$work/check/check.json"
exit "$result"
