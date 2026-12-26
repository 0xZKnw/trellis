"""Test the bundled HTTP service on loopback. --metal MODEL [DRAFT] opts into real inference."""

import fcntl
import json
import os
import secrets
import select
import socket
import subprocess
import sys
import tempfile
import unittest
from http.client import HTTPConnection
from pathlib import Path
from runpy import run_path

SERVER = Path(__file__).resolve().parents[3] / "desktop/dist/Trellis Desktop.app/Contents/MacOS/trellis-server"
REAL = None


def default_gpu_lock_path() -> Path:
    helper = Path(__file__).resolve().parents[2] / "build/gpu_lock.py"
    return Path(run_path(str(helper))["default_lock_path"]())


FIXTURE = r'''
import json
import os
import sys
from pathlib import Path

assert "TRELLIS_BLOOD_SERVER_TOKEN" not in os.environ
assert os.getenv("TRELLIS_BLOOD_DFLASH2") == "/fixtures/draft"
assert sys.argv[1:] == ["bridge", "/fixtures/local", "--context-length", "2048"]
print('{"type":"loading"}', flush=True)
print('{"type":"ready","bridge_protocol":1,"backend":"metal","mlx_enabled":false,"json_schema_supported":true,"reasoning_effort_supported":false}', flush=True)
for line in sys.stdin:
    request = json.loads(line)
    assert request["type"] == "generate"
    rid = request["request_id"]
    if request["messages"][-1]["content"] == "incomplete":
        print(json.dumps(dict(type="delta", request_id=rid, phase="answer", text='{"partial":')), flush=True)
        print(json.dumps(dict(type="complete", request_id=rid, assistant_context='{"partial":',
                              stop_reason="length", stats=dict(prompt_tokens=5, generated_tokens=2))), flush=True)
        continue
    assert request["messages"][-1] == {"role": "user", "content": "Bonjour !"}
    print(json.dumps(dict(type="generation_status", request_id=rid, phase="prefill",
                          completed=128, total=256, tool_name="do-not-forward")), flush=True)
    for word in ["Réponse", " locale"]:
        print(json.dumps(dict(type="delta", request_id=rid, phase="answer", text=word)), flush=True)
    print(json.dumps(dict(type="complete", request_id=rid, assistant_context="Réponse locale",
                          stop_reason="stop", stats=dict(prompt_tokens=5, generated_tokens=2))), flush=True)
Path(__file__).with_suffix(".done").touch()
'''


class LocalAPI(unittest.TestCase):
    def request(self, route, body=None, *, auth=True, status=200):
        conn = HTTPConnection("127.0.0.1", self.port, timeout=140 if REAL else 5)
        try:
            headers = {"Connection": "close", "Content-Type": "application/json"}
            if auth:
                headers["Authorization"] = f"Bearer {self.token}"
            conn.request("GET" if body is None else "POST", "/v1/" + route,
                         None if body is None else json.dumps(body), headers)
            response = conn.getresponse()
            payload = response.read().decode()
            self.assertNotIn(self.token, payload)
            self.assertEqual(response.status, status if auth else 401, payload)
            return payload
        finally:
            conn.close()

    def check_schema_failures(self, body):
        body = {**body, "messages": [{"role": "user", "content": "incomplete"}]}
        route = "chat/completions"
        fmt = {"type": "json_schema"}
        self.request(route, {**body, "response_format": fmt}, status=400)
        fmt["json_schema"] = {"name": "example", "schema": {"$ref": "#/absent"}}
        self.request(route, {**body, "response_format": fmt}, status=400)
        fmt["json_schema"]["schema"] = {"type": "object"}
        body["response_format"] = fmt
        error = json.loads(self.request(route, body, status=502))
        self.assertIn("error", error)
        stream = self.request(route, {**body, "stream": True})
        events = [json.loads(line[6:]) for line in stream.splitlines()
                  if line.startswith("data: {")]
        self.assertTrue(any("error" in event for event in events), events)
        for event in events:
            for choice in event.get("choices", []):
                self.assertFalse(choice.get("delta", {}).get("content"), stream)

    def check_ordinary_answers(self, body):
        # The fixture explicitly has no reasoning support.
        for route, opts in (
            ("chat/completions", {"reasoning_effort": "high"}),
            ("messages", {"thinking": {"type": "adaptive", "display": "omitted"}}),
        ):
            request = {**body, **opts}
            raw = self.request(route, request)
            answer = json.loads(raw)
            wire = self.request(route, {**request, "stream": True})
            self.assertIn("Réponse", wire)
            self.assertIn(" locale", wire)
            if route == "messages":
                self.assertNotIn("thinking_delta", wire)
                self.assertEqual(answer["content"][0]["type"], "text")
                self.assertEqual(answer["content"][0]["text"], "Réponse locale")
            else:
                self.assertNotIn("reasoning_content", wire)
                self.assertEqual(answer["choices"][0]["message"]["content"], "Réponse locale")

    def test_auth_generation_stream_and_shutdown(self):
        if REAL:
            lock = default_gpu_lock_path().open("a")
            self.addCleanup(lock.close)
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        self.token = secrets.token_hex(32)
        with tempfile.TemporaryDirectory() as temp:
            if REAL:
                child = SERVER.with_name("lfm3_blood")
                model, draft = REAL
                env = {k: os.environ[k] for k in ("PATH", "USER") if k in os.environ}
                models = Path(temp) / "Models"
                models.mkdir()
                env.update(HOME=temp, TMPDIR=temp, MLXL3_MODELS_DIR=str(models))
            else:
                child = Path(temp) / "engine fixture.py"
                child.write_text(f"#!{sys.executable}\n" + FIXTURE)
                child.chmod(0o700)
                model, draft = Path("/fixtures/local"), Path("/fixtures/draft")
                env = {"PATH": os.defpath}
            with socket.socket() as probe:
                probe.bind(("127.0.0.1", 0))
                self.port = probe.getsockname()[1]
            args = [SERVER, "--engine", child, "--model", model,
                    "--context-length", "2048", "--port", str(self.port)]
            env["TRELLIS_BLOOD_SERVER_TOKEN"] = self.token
            if draft is not None:
                env["TRELLIS_BLOOD_DFLASH2"] = str(draft)
            with subprocess.Popen(args, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as proc:
                try:
                    self.assertTrue(select.select([proc.stdout], [], [], 65 if REAL else 5)[0], "no startup event")
                    line = proc.stdout.readline()
                    if not line:
                        self.fail(f"startup failed: {proc.communicate(timeout=3)[1]!r}")
                    self.assertEqual(line, b'{"type":"ready"}\n')
                    self.request("models", auth=False)
                    models = json.loads(self.request("models"))
                    self.assertEqual([m["id"] for m in models["data"]], [model.name])
                    prompt = "Quelle est la capitale du Portugal ?" if REAL else "Bonjour !"
                    body = {"model": model.name, "messages": [{"role": "user", "content": prompt}],
                            "temperature": 0.0, "max_tokens": 32}
                    reply = json.loads(self.request("chat/completions", body))
                    answer = reply["choices"][0]["message"]["content"]
                    if REAL:
                        self.assertIn("Lisbonne", answer)
                        self.assertGreater(reply["usage"]["completion_tokens"], 0)
                    else:
                        self.assertEqual(answer, "Réponse locale")
                        self.assertEqual(reply["usage"]["total_tokens"], 7)
                    wire = self.request("chat/completions", {**body, "stream": True})
                    events = [line[6:] for line in wire.splitlines() if line.startswith("data: ")]
                    self.assertEqual(events.pop(), "[DONE]")
                    words = [json.loads(e)["choices"][0]["delta"].get("content", "") for e in events]
                    self.assertEqual("".join(words), answer)
                    if not REAL:
                        self.assertEqual(wire.count(": working\n\n"), 1)
                        stream = self.request("messages", {**body, "stream": True})
                        self.assertEqual(stream.count('event: ping\ndata: {"type":"ping"}\n\n'), 1)
                        self.assertEqual(stream.count("event: message_stop"), 1)
                        for payload in (wire, stream):
                            self.assertNotIn("do-not-forward", payload)
                            self.assertNotIn("generation_status", payload)
                        self.check_ordinary_answers(body)
                        self.check_schema_failures(body)
                        # The next turn must still use the same live server.
                        recovered = json.loads(self.request("chat/completions", body))
                        self.assertEqual(recovered["choices"][0]["message"]["content"], answer)
                finally:
                    proc.terminate()
                    try:
                        _, errors = proc.communicate(timeout=5)
                    except subprocess.TimeoutExpired:
                        proc.kill()
                        proc.communicate()
                        raise
                self.assertEqual(proc.returncode, 0, errors)
                if not REAL:
                    self.assertTrue(child.with_suffix(".done").exists(), "engine did not receive EOF")


if __name__ == "__main__":
    if sys.argv[1:2] == ["--metal"]:
        if len(sys.argv) not in (3, 4):
            sys.exit("usage: check_local_api.py --metal MODEL [DRAFT]")
        REAL = (Path(sys.argv[2]).resolve(strict=True),
                Path(sys.argv[3]).resolve(strict=True) if len(sys.argv) == 4 else None)
        del sys.argv[1:]
    unittest.main()
