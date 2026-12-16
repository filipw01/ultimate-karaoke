"""A stand-in for the engine in the tests: /api/health, --port, --data-dir. Standard library only.

FAKE_DELAY: seconds before it listens. FAKE_STUBBORN=1: ignores SIGTERM and starts a helper process.
FAKE_CRASH=1: fails at the start. FAKE_SPIN=<core>: keeps that processor core busy. A count of starts is kept in <data-dir>/starts."""
import argparse, json, os, signal, subprocess, sys, time
from http.server import BaseHTTPRequestHandler, HTTPServer

parser = argparse.ArgumentParser()
parser.add_argument("--port", type=int)
parser.add_argument("--data-dir")
options = parser.parse_args()

with open(os.path.join(options.data_dir, "starts"), "a") as f:
    f.write("x")
print("fake engine → starting")
if os.environ.get("FAKE_CRASH"):
    sys.exit("the model folder is missing")
if os.environ.get("FAKE_STUBBORN"):
    signal.signal(signal.SIGTERM, signal.SIG_IGN)
    helper = subprocess.Popen(["sleep", "300"])
    with open(os.path.join(options.data_dir, "helper"), "w") as f:
        f.write(str(helper.pid))
if core := os.environ.get("FAKE_SPIN"):
    import threading
    os.sched_setaffinity(0, {int(core)})
    def spin():
        while True:
            pass
    threading.Thread(target=spin, daemon=True).start()
time.sleep(float(os.environ.get("FAKE_DELAY", "0")))


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        body = json.dumps({"status": "ok", "version": os.environ.get("ULTRASTAR_APP_VERSION", "dev")}).encode()
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass


HTTPServer(("127.0.0.1", options.port), Handler).serve_forever()
