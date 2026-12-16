"""One line per measured pass. Usage: tools/summarize.py <result folder>..."""
import glob, json, sys

def frames(name, f):
    busy = {k: v for k, v in f["busyMsPerSecond"].items() if v}
    gpu = {k.split(" gpu ")[1]: 0 for k in busy if " gpu " in k}
    for k, v in busy.items():
        if " gpu " in k: gpu[k.split(" gpu ")[1]] += v
    cpu = sum(v for k, v in busy.items() if k.endswith(" cpu"))
    p = f["painted"]
    print(f'  {name:26} page {f["fps"]:5.1f} fps p50 {f["frame"]["p50"]:5.1f} p99 {f["frame"]["p99"]:5.1f} max {f["frame"]["max"]:5.0f} '
          f'>25ms {f["over25ms"]:3}/{f["frame"]["n"]} | painted {p["fps"]:5.1f} p99 {p["interval"]["p99"]:5.1f} max {p["interval"]["max"]:5.0f} >25ms {p["over25ms"]:3} '
          f'| script {f["script"]["mean"]:5.2f} p99 {f["script"]["p99"]:4.1f} | cpu {cpu:4.0f} ms/s gpu {gpu}')

for folder in sys.argv[1:]:
    for path in sorted(glob.glob(folder + "/*.json")):
        d = json.load(open(path))
        e = d["environment"]
        print(f'{path}  {e["display"]} {e["refreshHz"]} Hz, ratio {e["devicePixelRatio"]}, {e["inner"]}')
        for key in ("idle", "slow", "fast", "everyRowNew", "frames"):
            if key in d: frames(key, d[key])
        if "typingUpdate" in d:
            print("  typing", d["typingUpdate"], " sorting first", {k: v["firstMs"] for k, v in d["sorting"].items()}, " blank", d["blankFrames"])
        if "drawAndWaitMs" in d: print("  draw and wait", d["drawAndWaitMs"], "messages", d["messages"])
        if "passes" in d:
            print("  round trip", d["offset"]["roundTrip"], "drift", d["driftMs"])
            for k, v in d["baseline"].items(): frames("baseline " + k, v)
            for p in d["passes"]:
                frames(p["title"], p["frames"])
                print(f'      latency {p["latencyMs"]}\n      jitter {p["jitterMs"]} order {p["inOrder"]} got {p["received"]}/{p["sent"]["count"]} send us {p["sent"]["sendUsMean"]:.0f} p99 {p["sent"]["sendUsP99"]:.0f}')
            print("  flood", d["flood"])
