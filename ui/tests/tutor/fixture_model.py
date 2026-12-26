"""Loopback fixture of an OpenAI-compatible model server (never the network).

Serves `POST /v1/chat/completions` as SSE chunks (`chat.completion.chunk`, a usage chunk,
`[DONE]`) and `GET /v1/models`. Replies come from a script queue (`POST /__script`) or, when
the queue is empty, from defaults chosen by the request: a pack draft gets a valid pack, a
`hint` request a hint at the level the request asks for, anything else one tutor question. The request that
names a new topic (`topic_label`, sent by the app itself after the first reply, D-115 and D-118) never takes a
step of the queue: its default answer is refused as a name, so the topic keeps its first question. `{{pack_id}}` in a reply is
replaced by the `pack_id` of the request (first draft or repair). `GET /__requests` returns
what each request carried (system and user text, model, whether the expected key was sent)
so tests can compare it with what an attempt_start event names, byte for byte. The expected key comes from
the environment (`FIXTURE_MODEL_KEY`); it is compared, never printed or stored in a log.

    python ui/tests/tutor/fixture_model.py            # prints: fixture-model listening http://127.0.0.1:<port>
"""

from __future__ import annotations

import http.server
import json
import os
import socketserver
import sys
import threading
import time
from pathlib import Path

HERE = Path(__file__).parent
PACKS = HERE / "fixtures"


HINT_LEVELS = ["attention", "principle", "example", "solution"]


def default_hint(user: str = "") -> str:
    """A hint at the level the request asks for: `hints_shown` is the position on the core's
    help ladder (0 attention ... 3 solution), and a reply at another level is refused."""
    position = 0
    try:
        position = int(json.loads(user).get("hints_shown") or 0)
    except (ValueError, AttributeError, TypeError):
        pass
    level = HINT_LEVELS[min(max(position, 0), len(HINT_LEVELS) - 1)]
    return json.dumps(
        {
            "type": "hint",
            "payload": {"level": level, "text": "Look at how high the point sits above the horizontal axis."},
            "references": [],
        }
    )


def default_question() -> str:
    return json.dumps(
        {"type": "tutor_turn", "payload": {"question": "What does the height of the point tell you?"}, "references": []}
    )


def is_label(user: str) -> bool:
    """The app's own request that names a topic, not something the learner asked for."""
    try:
        return json.loads(user).get("task") == "topic_label"
    except (ValueError, AttributeError):
        return False


def pack_text(name: str) -> str:
    return (PACKS / name).read_text()


class State:
    def __init__(self, key: str | None):
        self.key = key
        self.lock = threading.Lock()
        self.queue: list[dict] = []
        self.requests: list[dict] = []

    def reset(self):
        with self.lock:
            self.queue.clear()
            self.requests.clear()


def make_handler(state: State):
    class Handler(http.server.BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.0"

        def log_message(self, fmt, *args):  # never log headers or bodies
            pass

        def _json(self, code: int, value):
            body = json.dumps(value).encode()
            self.send_response(code)
            self.send_header("content-type", "application/json")
            self.send_header("content-length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def _auth(self) -> tuple[bool, bool]:
            h = self.headers.get("authorization")
            if h is None:
                return False, state.key is None
            return True, state.key is not None and h == f"Bearer {state.key}"

        def do_GET(self):
            if self.path == "/__requests":
                with state.lock:
                    return self._json(200, state.requests)
            if self.path.rstrip("/").endswith("/models"):
                has, ok = self._auth()
                if not ok:
                    return self._json(401, {"error": {"message": "unauthorized"}})
                return self._json(200, {"object": "list", "data": [{"id": "fixture-model", "object": "model"}]})
            self._json(404, {"error": {"message": "not found"}})

        def do_POST(self):
            n = int(self.headers.get("content-length") or 0)
            raw = self.rfile.read(n) if n else b""
            if self.path == "/__script":
                with state.lock:
                    state.queue.extend(json.loads(raw or b"[]"))
                return self._json(200, {"queued": len(state.queue)})
            if self.path == "/__reset":
                state.reset()
                return self._json(200, {})
            if not self.path.rstrip("/").endswith("/chat/completions"):
                return self._json(404, {"error": {"message": "not found"}})
            has, ok = self._auth()
            body = json.loads(raw)
            msgs = body.get("messages", [])
            system = next((m["content"] for m in msgs if m.get("role") == "system"), "")
            user = next((m["content"] for m in msgs if m.get("role") == "user"), "")
            with state.lock:
                state.requests.append(
                    {"model": body.get("model"), "system": system, "user": user, "has_auth": has, "auth_ok": ok}
                )
                step = state.queue.pop(0) if state.queue and not is_label(user) else None
            if not ok:
                return self._json(401, {"error": {"message": "unauthorized"}})
            pack_id = None
            try:
                u = json.loads(user)
                pack_id = (u.get("request") or {}).get("pack_id")
            except (ValueError, AttributeError):
                pass
            if step is None:
                if pack_id:
                    step = {"pack": "valid-pack.json"}
                elif '"level":"attention|principle|example|solution"' in system:
                    step = {"text": default_hint(user)}
                else:
                    step = {"text": default_question()}
            if step.get("status"):
                return self._json(int(step["status"]), {"error": {"message": "scripted failure"}})
            text = pack_text(step["pack"]) if "pack" in step else step["text"]
            if pack_id:
                text = text.replace("{{pack_id}}", pack_id)
            self._stream(text, int(step.get("chunks", 6)), float(step.get("delay_ms", 20)) / 1000.0)

        def _stream(self, text: str, chunks: int, delay: float):
            self.send_response(200)
            self.send_header("content-type", "text/event-stream")
            self.send_header("cache-control", "no-cache")
            self.end_headers()
            size = max(1, -(-len(text) // max(1, chunks)))
            pieces = [text[i : i + size] for i in range(0, len(text), size)] or [""]
            try:
                for p in pieces:
                    ev = {
                        "id": "chatcmpl-fixture",
                        "object": "chat.completion.chunk",
                        "choices": [{"index": 0, "delta": {"content": p}}],
                    }
                    self.wfile.write(f"data: {json.dumps(ev)}\n\n".encode())
                    self.wfile.flush()
                    time.sleep(delay)
                end = {
                    "id": "chatcmpl-fixture",
                    "object": "chat.completion.chunk",
                    "choices": [{"index": 0, "delta": {}, "finish_reason": "stop"}],
                }
                usage = {
                    "id": "chatcmpl-fixture",
                    "object": "chat.completion.chunk",
                    "choices": [],
                    "usage": {"prompt_tokens": 120, "completion_tokens": max(1, len(text) // 4)},
                }
                for ev in (end, usage):
                    self.wfile.write(f"data: {json.dumps(ev)}\n\n".encode())
                self.wfile.write(b"data: [DONE]\n\n")
                self.wfile.flush()
            except (BrokenPipeError, ConnectionResetError):
                pass  # the client cancelled

    return Handler


class Server(socketserver.ThreadingMixIn, http.server.HTTPServer):
    daemon_threads = True


def start(key: str | None = None):
    """Starts the fixture on 127.0.0.1:<free port> in a thread. Returns (server, state, origin)."""
    state = State(key)
    srv = Server(("127.0.0.1", 0), make_handler(state))
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    return srv, state, f"http://127.0.0.1:{srv.server_address[1]}"


if __name__ == "__main__":
    srv, _, origin = start(os.environ.get("FIXTURE_MODEL_KEY") or None)
    print(f"fixture-model listening {origin}", flush=True)
    try:
        threading.Event().wait()
    except KeyboardInterrupt:
        srv.shutdown()
        sys.exit(0)
