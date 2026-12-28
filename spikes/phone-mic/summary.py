"""One line for every phone of the lab's reports."""
import re
import sys

for path in sys.argv[1:]:
    text = open(path).read()
    parts = re.split(r"\n(?=phone\d+: )", text)
    print("\n" + parts[0].split("\n")[0])
    print("%-7s%6s%6s%8s%8s%8s%9s%8s%9s%9s%8s%8s%8s%7s" % ("", "late", "steps", "off50", "off99", "worst", "<20ms %", "drift", "silent %", "unknown%", "note %", "cents50", "cents99", "holes"))
    for part in parts[1:]:
        def get(pattern):
            found = re.search(pattern, part)
            return found[1] if found else "?"
        print("%-7s%6s%6s%8s%8s%8s%9s%8s%9s%9s%8s%8s%8s%7d" % (
            get(r"^(phone\d+)"), get(r"late_blocks: (\d+)"), get(r"steps: (\d+)"), get(r"off 50 % ([\d.]+)"),
            get(r"99 % ([\d.]+) ms, worst"), get(r"worst ([\d.]+)"), get(r"within 20 ms ([\d.]+)"),
            get(r"over the song (-?[\d.]+)"), get(r"silent ([\d.]+)"), get(r"recognised ([\d.]+)"), get(r"same \(([\d.]+)"),
            get(r"apart 50 % ([\d.]+)"), get(r"apart 50 % [\d.]+, 99 % ([\d.]+)"), part.count("no sound for a moment")))
    print(" ".join(re.findall(r"net \+ phones: [\d.]+|mic analysis +[\d.]+|Memory.*|longest_gap_ms: [\d.]+", text)) or text[-300:])
