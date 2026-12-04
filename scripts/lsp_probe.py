"""Shared stdio transport for the rust-analyzer probes."""
import json
from pathlib import Path
from queue import Empty, Queue
import subprocess
from threading import Thread
import time

ROOT = Path(__file__).resolve().parents[1]


def position(content, offset):
    before = content[:offset]
    return {
        "line": before.count("\n"),
        "character": len(before.rsplit("\n", 1)[-1].encode("utf-16-le")) // 2,
    }


def completion_labels(result):
    items = result.get("items", []) if isinstance(result, dict) else result or []
    return sorted({item["label"] for item in items})


class Analyzer:
    def __init__(self, ready_symbol="Ui"):
        self.ready_symbol = ready_symbol

    def __enter__(self):
        self.process = subprocess.Popen(
            ["rust-analyzer"], cwd=ROOT, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
        )
        self.messages = Queue()
        self.serial = 0
        Thread(target=self._read, daemon=True).start()
        try:
            self.request("initialize", {
                "processId": None,
                "rootUri": ROOT.as_uri(),
                "capabilities": {"textDocument": {"completion": {"completionItem": {"snippetSupport": True}}}},
                "initializationOptions": {"checkOnSave": False, "procMacro": {"enable": True}},
                "workspaceFolders": [{"uri": ROOT.as_uri(), "name": ROOT.name}],
            })
            self.notify("initialized")
            deadline = time.monotonic() + 90
            while time.monotonic() < deadline:
                if self.request("workspace/symbol", {"query": self.ready_symbol}):
                    break
                time.sleep(0.5)
        except BaseException:
            self.process.terminate()
            self.process.wait(timeout=5)
            raise
        return self

    def __exit__(self, error_type, *_):
        try:
            if error_type is None:
                self.request("shutdown")
                self.notify("exit")
        finally:
            if self.process.poll() is None:
                self.process.terminate()
            self.process.wait(timeout=5)

    def _read(self):
        while line := self.process.stdout.readline():
            headers = {}
            while line and line != b"\r\n":
                name, value = line.decode().split(":", 1)
                headers[name.lower()] = value.strip()
                line = self.process.stdout.readline()
            if not line:
                break
            self.messages.put(json.loads(self.process.stdout.read(int(headers["content-length"]))))
        self.messages.put(None)

    def _send(self, **fields):
        payload = json.dumps({"jsonrpc": "2.0", **fields}).encode()
        self.process.stdin.write(f"Content-Length: {len(payload)}\r\n\r\n".encode() + payload)
        self.process.stdin.flush()

    def notify(self, method, params=None):
        self._send(method=method, params=params)

    def request(self, method, params=None):
        self.serial += 1
        ident = self.serial
        self._send(method=method, params=params, id=ident)
        deadline = time.monotonic() + 60
        while time.monotonic() < deadline:
            try:
                message = self.messages.get(timeout=max(0, deadline - time.monotonic()))
            except Empty:
                break
            if message is None:
                raise RuntimeError("rust-analyzer closed its output")
            if "method" in message and "id" in message:
                self._send(id=message["id"], result=None)
            elif message.get("id") == ident and "method" not in message:
                if "error" in message:
                    raise RuntimeError(message["error"])
                return message.get("result")
        raise TimeoutError(method)
