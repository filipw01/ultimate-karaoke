#!/usr/bin/env python3
"""One line per window from report files. usage: sum.py report.json…"""
import json, sys
for f in sys.argv[1:]:
    try: d = json.load(open(f))
    except Exception as e: print(f, e); continue
    v, c = d["video"] or {}, d["cpu_percent_of_one_core"]
    g = lambda p: round(sum(x for k, x in c.items() if k.startswith(p)), 1)
    print(f"{f}: {d['layer']} {d['session']} {v.get('size')}@{v.get('fps')} {v.get('hwdec')} published {v.get('published')} ({v.get('published_fps')}/s) drops dec {v.get('decoder_drops')} vo {v.get('vo_drops')} gaps {v.get('publish_gap_ms')} | CPU app {g('app')} webkit {g('WebKit')} compositor {g('kwin')} | GPU {d['gpu_busy_percent_mean']}")
    for k in sorted(d["page"], reverse=True):
        n, p = d["native"][k], d["page"][k]
        l, i, cf = n["latency_ms"] or {}, n["interval_ms"] or {}, p["canvas_frame_ms"] or {}
        print(f"   {k:9} shown {n['shown'] or p['page_frames_drawn']} discarded {n['discarded']} skipped {n['skipped_between_shown']} latency {l.get('p50')}/{l.get('p99')} interval {i.get('p50')}/{i.get('p99')}/{i.get('max')} | canvas {p['canvas_px']} {p['canvas_fps']} fps, frame p50 {cf.get('p50')} p95 {cf.get('p95')} p99 {cf.get('p99')} max {cf.get('max')} >25ms {cf.get('over_25ms')}/{cf.get('n')}, script p50 {(p['canvas_draw_ms'] or {}).get('p50')} p99 {(p['canvas_draw_ms'] or {}).get('p99')} | painted {n.get('page_painted_fps')} fps >25ms {n.get('page_painted_over_25ms')} | clicks {p['button_clicks']} {p['clicks_on_video']}")
