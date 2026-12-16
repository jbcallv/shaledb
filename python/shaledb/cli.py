from __future__ import annotations

import os
import subprocess
import sys

from . import ShaleError, find_binary


def main() -> int:
    try:
        binary = str(find_binary(download=True))
    except ShaleError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1

    args = [binary, *sys.argv[1:]]
    if sys.platform != "win32":
        os.execv(binary, args)
    return subprocess.call(args)


if __name__ == "__main__":
    raise SystemExit(main())
