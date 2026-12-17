#!/bin/sh
# Writes its arguments down, then some "sound". With an input called "endless" it does not end by itself.
echo "$$" > "$(dirname "$0")/pid"
for argument in "$@"; do printf '%s\n' "$argument"; done > "$(dirname "$0")/arguments"
printf 'sound'
case "$*" in *endless*) exec sleep 60 ;; esac
