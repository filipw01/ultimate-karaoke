#!/usr/bin/env bash
# Every GNOME measurement (under the shared lock).
cd "$(dirname "$(readlink -f "$0")")/.."; W="--windows 3 --fullscreen-displays"; V=/media/test_720p30.mp4
q() { grep "^shot\|^click\|Error\|shown\|exit\|^out\|cale"; }
CLICKS="961,559 1449,776 2683,671 3763,1040 4695,671 5686,1040" gnome/run.sh gn-click --layer subsurface $W --seconds 18 --media $V 2>&1 | q
CLICKS="resize:1 maximize:1.2 fullscreen:1.2 hide:0.5 show:1" gnome/run.sh gn-resize --layer subsurface $W --resize --seconds 24 --media $V 2>&1 | q
gnome/run.sh gn-60 --layer subsurface $W --seconds 20 --canvas game --media /media/test_1080p60.mp4 2>&1 | q
gnome/run.sh gn-gl --layer gl $W --seconds 12 --media $V 2>&1 | q
gnome/run.sh gn-cairo --layer cairo $W --seconds 12 --media $V 2>&1 | q
X11=1 gnome/run.sh gn-x11-cairo --layer cairo $W --seconds 12 --media $V 2>&1 | q
X11=1 gnome/run.sh gn-x11-gl --layer gl $W --seconds 12 --media $V 2>&1 | q
MONITORS=1 SCALE=1.5 gnome/run.sh gn-scale --layer subsurface --labels main --seconds 12 --media $V 2>&1 | q
