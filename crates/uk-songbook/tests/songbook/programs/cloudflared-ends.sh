#!/bin/sh
# Ends without a link, as it does without internet.
echo "$$ $*" >> "$(dirname "$0")/calls"
echo 'ERR failed to request quick Tunnel: Post "https://api.trycloudflare.com/tunnel": dial tcp' >&2
exit 1
