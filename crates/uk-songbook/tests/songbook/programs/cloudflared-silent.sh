#!/bin/sh
echo "$$ $*" >> "$(dirname "$0")/calls"
exec sleep 60
