"""CPU integration test for serve's stdin, shutdown and process ownership."""

import argparse
import os
import select
import shutil
import signal
import socket
import subprocess
import tempfile
import time
from http.client import HTTPConnection
from pathlib import Path

# Replace only the model engine, after the real CLI has resolved all options.
# The POSIX exec preserves the original process ID and file descriptors.
PROXY = """#!/bin/sh
set -eu
[ "$1" = serve ] && [ "$2" = --engine ]
shift 3
exec "$SERVER" serve --engine "$HOME/engine" "$@"
"""

ENGINE = """#!/bin/sh
set -eu
test -z "${TRELLIS_BLOOD_SERVER_TOKEN:-}"
echo "$$" > "$HOME/pid.tmp"
mv "$HOME/pid.tmp" "$HOME/pid"
if [ ! -f "$HOME/loading" ]; then
    echo '{"type":"ready","bridge_protocol":1}'
fi
while read -r line; do :; done
"""


def check_serve(root: Path, binary: Path, server: Path, loading: bool) -> None:
    env = dict(
        os.environ,
        HOME=str(root),
        SERVER=str(server),
        TRELLIS_BLOOD_SERVER_TOKEN="must-not-leak",
    )
    pidfile = root / "pid"
    pidfile.unlink(missing_ok=True)
    (root / "loading").unlink(missing_ok=True)
    if loading:
        (root / "loading").touch()
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    args = [
        str(binary),
        "serve",
        f"--port={port}",
        str(root / "fake model"),
        "--api-key-stdin",
    ]
    with subprocess.Popen(
        args,
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        env=env,
        text=True,
        start_new_session=True,
    ) as proc:
        assert proc.stdin is not None and proc.stdout is not None
        child = None
        try:
            proc.stdin.write("session-key\n")
            proc.stdin.close()
            deadline = time.monotonic() + 10
            while (
                not pidfile.exists()
                and proc.poll() is None
                and time.monotonic() < deadline
            ):
                time.sleep(0.02)
            assert proc.poll() is None and pidfile.exists(), "engine did not start"
            child = int(pidfile.read_text())
            parent = subprocess.check_output(["ps", "-o", "ppid=", "-p", str(child)])
            assert int(parent) == proc.pid, "CLI left an intermediate process"
            if not loading:
                assert select.select([proc.stdout], [], [], 5)[0]
                assert proc.stdout.readline().strip() == '{"type":"ready"}'
                for key, status in [("session-key", 200), ("must-not-leak", 401)]:
                    conn = HTTPConnection("127.0.0.1", port, timeout=3)
                    try:
                        conn.request(
                            "GET",
                            "/v1/models",
                            headers={"Authorization": f"Bearer {key}"},
                        )
                        assert conn.getresponse().status == status
                    finally:
                        conn.close()
            proc.send_signal(signal.SIGTERM)
            assert proc.wait(timeout=5) == 0
            try:
                os.kill(child, 0)
            except ProcessLookupError:
                child = None
            assert child is None, "orphan bridge"
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait()
            if child is not None:
                try:
                    os.kill(child, signal.SIGKILL)
                except ProcessLookupError:
                    pass
    print(
        f"{binary.name} preserved PID and stdin, SIGTERM during {'startup' if loading else 'service'} passed"
    )


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("engine", type=Path)
    parser.add_argument("server", type=Path)
    parser.add_argument("desktop", type=Path, nargs="?")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="trellis-serve-") as work:
        root = Path(work)
        for name, script in [("trellis-server", PROXY), ("engine", ENGINE)]:
            (root / name).write_text(script)
            (root / name).chmod(0o700)
        for name, source in [("lfm3_blood", args.engine), ("trellis", args.desktop)]:
            if source is not None:
                shutil.copy2(source, root / name)
                for loading in (False, True):
                    check_serve(root, root / name, args.server.resolve(), loading)


if __name__ == "__main__":
    main()
