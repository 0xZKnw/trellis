"""Minimal stdio JSON-RPC 2.0 MCP server fixture for unit/bridge tests."""

import json
import sys
import time


def send(obj):
    sys.stdout.write(json.dumps(obj, separators=(",", ":")) + "\n")
    sys.stdout.flush()


for raw in sys.stdin:
    line = raw.strip()
    if not line:
        continue
    try:
        req = json.loads(line)
    except json.JSONDecodeError:
        continue
    method = req.get("method", "")
    rid = req.get("id")
    params = req.get("params") or {}

    if method == "initialize":
        send(
            {
                "jsonrpc": "2.0",
                "id": rid,
                "result": {
                    "protocolVersion": "2025-11-25",
                    "capabilities": {"tools": {}},
                    "serverInfo": {"name": "mock-mcp", "version": "1.0.0"},
                },
            }
        )
    elif method == "notifications/initialized":
        continue
    elif method == "tools/list":
        cursor = params.get("cursor")
        if not cursor:
            send(
                {
                    "jsonrpc": "2.0",
                    "id": rid,
                    "result": {
                        "tools": [
                            {
                                "name": "echo",
                                "description": "Echo back input text.",
                                "inputSchema": {
                                    "type": "object",
                                    "properties": {"text": {"type": "string"}},
                                    "required": ["text"],
                                },
                            },
                            {
                                "name": "add",
                                "description": "Add two integers a and b.",
                                "inputSchema": {
                                    "type": "object",
                                    "properties": {
                                        "a": {"type": "integer"},
                                        "b": {"type": "integer"},
                                    },
                                    "required": ["a", "b"],
                                },
                            },
                        ],
                        "nextCursor": "page2",
                    },
                }
            )
        else:
            send(
                {
                    "jsonrpc": "2.0",
                    "id": rid,
                    "result": {
                        "tools": [
                            {
                                "name": "sleep",
                                "description": "Sleep for seconds (timeout test).",
                                "inputSchema": {
                                    "type": "object",
                                    "properties": {"seconds": {"type": "number"}},
                                    "required": ["seconds"],
                                },
                            }
                        ]
                    },
                }
            )
    elif method == "tools/call":
        name = params.get("name", "")
        args = params.get("arguments") or {}
        if name == "echo":
            if args.get("text") == "peer-callback":
                send({"jsonrpc": "2.0", "method": "notifications/tools/list_changed"})
                for peer_id in ("peer-01", "07", -5, 99):
                    send({"jsonrpc": "2.0", "method": "roots/list", "id": peer_id})
                    reply = json.loads(sys.stdin.readline())
                    if (
                        reply.get("id") != peer_id
                        or type(reply["id"]) is not type(peer_id)
                        or reply.get("error", {}).get("code") != -32601
                    ):
                        raise ValueError("unmatched response to server request")
            send(
                {
                    "jsonrpc": "2.0",
                    "id": rid,
                    "result": {
                        "content": [{"type": "text", "text": str(args.get("text", ""))}]
                    },
                }
            )
        elif name == "add":
            total = int(args.get("a", 0)) + int(args.get("b", 0))
            send(
                {
                    "jsonrpc": "2.0",
                    "id": rid,
                    "result": {"content": [{"type": "text", "text": str(total)}]},
                }
            )
        elif name == "sleep":
            time.sleep(float(args.get("seconds", 2.0)))
            send(
                {
                    "jsonrpc": "2.0",
                    "id": rid,
                    "result": {"content": [{"type": "text", "text": "woke"}]},
                }
            )
        else:
            send(
                {
                    "jsonrpc": "2.0",
                    "id": rid,
                    "error": {"code": -32601, "message": f"Unknown tool: {name}"},
                }
            )
    elif rid is not None:
        send(
            {
                "jsonrpc": "2.0",
                "id": rid,
                "error": {"code": -32601, "message": f"Method not found: {method}"},
            }
        )
