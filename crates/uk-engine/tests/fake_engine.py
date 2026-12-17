"""A stand-in for the engine in the tests: /api/health, --port, --data-dir. Standard library only.

FAKE_DELAY: seconds before it listens. FAKE_STUBBORN=1: ignores SIGTERM and starts a helper process.
FAKE_CRASH=1: fails at the start. FAKE_OLD=1: health without pid and data_dir. FAKE_SPIN=<core>: keeps that
processor core busy. A count of starts is kept in <data-dir>/starts; <data-dir>/pids has what to end when a test failed.
It ends by itself after two minutes, whatever happens to the tests."""
import argparse, json, os, signal, subprocess, sys, threading, time
from http.server import BaseHTTPRequestHandler, HTTPServer

parser = argparse.ArgumentParser()
parser.add_argument("--port", type=int)
parser.add_argument("--data-dir")
options = parser.parse_args()

with open(os.path.join(options.data_dir, "starts"), "a") as f:
    f.write("x")


def note(pid):
    with open(os.path.join(options.data_dir, "pids"), "a") as f:
        f.write(f"{pid}\n")


note(os.getpid())
end = threading.Timer(120, os._exit, [3])
end.daemon = True
end.start()
print("fake engine → starting")
if os.environ.get("FAKE_CRASH"):
    sys.exit("the model folder is missing")
if os.environ.get("FAKE_STUBBORN"):
    signal.signal(signal.SIGTERM, signal.SIG_IGN)
    # With the folder among its words, so that the tests know it as theirs
    helper = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(120)", options.data_dir])
    note(helper.pid)
    with open(os.path.join(options.data_dir, "helper"), "w") as f:
        f.write(str(helper.pid))
if core := os.environ.get("FAKE_SPIN"):
    os.sched_setaffinity(0, {int(core)})
    def spin():
        while True:
            pass
    threading.Thread(target=spin, daemon=True).start()
time.sleep(float(os.environ.get("FAKE_DELAY", "0")))

health = {"status": "ok", "version": os.environ.get("ULTRASTAR_APP_VERSION", "dev")}
if not os.environ.get("FAKE_OLD"):
    health |= {"pid": os.getpid(), "data_dir": os.path.abspath(options.data_dir), "models": {"demucs": True}}


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        body = json.dumps(health).encode()
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass


HTTPServer(("127.0.0.1", options.port), Handler).serve_forever()
