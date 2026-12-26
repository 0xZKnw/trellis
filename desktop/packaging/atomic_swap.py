#!/usr/bin/env python3
"""Atomically move a fully staged .app bundle to its final destination.

Both paths must be on the same filesystem (the staging directory lives next to
the destination). On macOS, renamex_np(RENAME_SWAP) swaps two directories
atomically when the destination already exists; otherwise rename(2) publishes
the bundle in one step. No partially assembled bundle is ever visible.
"""

from __future__ import annotations

import ctypes
import os
import sys

RENAME_SWAP = 0x00000002


class SwapError(Exception):
    pass


def atomic_publish(src: str, dst: str) -> None:
    if not os.path.isdir(src) or os.path.islink(src):
        raise SwapError(f"staged bundle is not a directory: {src}")
    if os.path.lexists(dst):
        if not os.path.isdir(dst) or os.path.islink(dst):
            raise SwapError(f"destination exists and is not a bundle directory: {dst}")
        libc = ctypes.CDLL("/usr/lib/libSystem.B.dylib", use_errno=True)
        try:
            renamex_np = libc.renamex_np
        except AttributeError as exc:
            raise SwapError(f"renamex_np unavailable: {exc}") from exc
        renamex_np.argtypes = [ctypes.c_char_p, ctypes.c_char_p, ctypes.c_uint]
        renamex_np.restype = ctypes.c_int
        if renamex_np(os.fsencode(src), os.fsencode(dst), RENAME_SWAP) != 0:
            err = ctypes.get_errno()
            raise SwapError(
                f"atomic swap failed: {dst}: {os.strerror(err)} (errno {err})"
            )
        return
    try:
        os.rename(src, dst)
    except OSError as exc:
        raise SwapError(f"atomic publish failed: {dst}: {exc}") from exc


def main(argv: list[str]) -> int:
    if len(argv) != 3:
        print(f"usage: {argv[0]} <staged.app> <output.app>", file=sys.stderr)
        return 2
    try:
        atomic_publish(os.path.abspath(argv[1]), os.path.abspath(argv[2]))
    except SwapError as exc:
        print(f"atomic_swap: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
