"""Serve the browser build of Ember Rift locally and open it.

    python3 play.py                 # http://127.0.0.1:8090/
    python3 play.py --demo          # opens ?demo=1
    python3 play.py --serve-only    # just serve (for headless checks)
"""
import functools
import sys
import webbrowser
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

ROOT = Path(__file__).resolve().parent / "web"
PORT = 8090
if not (ROOT / "pkg" / "ember_rift_bg.wasm").is_file():
    sys.exit("Build the browser package first: ./tools/build_web.sh")


class Handler(SimpleHTTPRequestHandler):
    extensions_map = {**SimpleHTTPRequestHandler.extensions_map, ".wasm": "application/wasm", ".js": "text/javascript", ".glb": "model/gltf-binary"}

    def end_headers(self):
        # Always fetch the newest build while developing.
        self.send_header("Cache-Control", "no-cache")
        super().end_headers()

    def log_message(self, *args):
        pass

    def send_head(self):
        # Serve the precompressed wasm (tools/build_web.sh writes it) when the browser takes gzip.
        path = self.translate_path(self.path.split("?", 1)[0])
        if path.endswith(".wasm") and "gzip" in self.headers.get("Accept-Encoding", "") and Path(path + ".gz").is_file():
            body = Path(path + ".gz")
            f = open(body, "rb")
            self.send_response(200)
            self.send_header("Content-Type", "application/wasm")
            self.send_header("Content-Encoding", "gzip")
            self.send_header("Content-Length", str(body.stat().st_size))
            self.end_headers()
            return f
        return super().send_head()


server = ThreadingHTTPServer(("127.0.0.1", PORT), functools.partial(Handler, directory=str(ROOT)))
url = f"http://127.0.0.1:{PORT}/" + ("?demo=1" if "--demo" in sys.argv else "")
print("Ember Rift is running at", url, flush=True)
if "--serve-only" not in sys.argv:
    webbrowser.open(url)
with server:
    server.serve_forever()
