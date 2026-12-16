"""Presses sent against events that arrived, per result file of the keys page."""
import json, sys
for path in sys.argv[1:]:
    d = json.load(open(path))
    ev = d["events"]
    space = [e for e in ev if e["code"] == "Space"]
    n = lambda t, rep=None: sum(1 for e in space if e["type"] == t and (rep is None or e["repeat"] == rep))
    gtk = sum(1 for e in ev if e["type"] == "gtk-press" and e["key"] == "space")
    print(f'{path.split("/")[-1]:26} {d["environment"]["display"]:20} keydown {n("keydown", False):3} repeat {n("keydown", True):3} '
          f'keyup {n("keyup"):3} GTK presses {gtk:3} clicks {d["counts"]["buttonClicks"]:2} text {d["text"]!r}')
