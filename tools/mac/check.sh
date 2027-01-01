#!/bin/bash
# Silent check for a freshly staged app. No songs, accounts or hardware needed.
set -euo pipefail
app=${1:?Pass the path to the staged .app}
codesign --verify --strict "$app"
work=$(mktemp -d "${TMPDIR:-/tmp}/uk-check.XXXXXX")
echo "Reports: $work"
mkdir -p "$work/data/settings"
echo '{"port":18979,"autoStart":false}' > "$work/data/settings/songbook.json"
"$(dirname "$0")/../heavy.sh" "$app/Contents/MacOS/ultimate-karaoke" \
  --data-dir "$work/data" --check "$work/results" --check-part smoke --check-seconds 45
cat "$work/results/check.json"
