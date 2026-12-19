#!/bin/bash
# A fresh data folder and private sound server for each real desktop session.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$2"
run=$(mktemp -d "$2/run.XXXXXXXX")
"$here/sofa-check.sh" "$1" "$run/browsers"
for language in en pl; do
  "$here/sofa-check.sh" "$1" "$run/evening-$language" evening "$language"
done
