#!/bin/bash
set -eu
[ -n "${UK_OWN_SOUND:-}" ] || exit 1
case "$SOFA_MIC" in
  1) target=uk_check ;;
  2|3|4) target=uk_check$SOFA_MIC ;;
  *) exit 1 ;;
esac
echo "Generated voice on microphone $SOFA_MIC"
exec paplay --device="$target" "$1"
