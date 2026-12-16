from __future__ import annotations

import os
import stat
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import shaledb


class ShalePythonTests(unittest.TestCase):
    def test_release_asset_mapping(self) -> None:
        self.assertEqual(shaledb.release_asset_name("Linux", "x86_64"), "shaledb-linux-x86_64.tar.gz")
        self.assertEqual(shaledb.release_asset_name("Linux", "aarch64"), "shaledb-linux-aarch64.tar.gz")
        self.assertEqual(shaledb.release_asset_name("Darwin", "arm64"), "shaledb-darwin-arm64.tar.gz")
        self.assertEqual(shaledb.release_asset_name("Darwin", "x86_64"), "shaledb-darwin-x86_64.tar.gz")
        self.assertEqual(shaledb.release_asset_name("Windows", "AMD64"), "shaledb-windows-x86_64.zip")

    def test_shale_bin_override_and_query_json(self) -> None:
        if sys.platform == "win32":
            return
        with tempfile.TemporaryDirectory() as tmp:
            fake = Path(tmp) / "shale"
            fake.write_text(
                "#!/usr/bin/env python3\n"
                "import json, sys\n"
                "if '--schema' in sys.argv:\n"
                "    print('verified ok')\n"
                "elif 'query' in sys.argv:\n"
                "    print(json.dumps([{'vendor': 'Acme', 'total': 42.5}]))\n"
                "else:\n"
                "    print(json.dumps([]))\n",
                encoding="utf-8",
            )
            fake.chmod(fake.stat().st_mode | stat.S_IXUSR)

            old = os.environ.get("SHALE_BIN")
            os.environ["SHALE_BIN"] = str(fake)
            try:
                rows = shaledb.query('FROM source("./a.csv") EXTRACT *')
                self.assertEqual(rows, [{"vendor": "Acme", "total": 42.5}])
                out = shaledb.verify("./a.csv", "vendor: STRING")
                self.assertIn("verified ok", out)
            finally:
                if old is None:
                    os.environ.pop("SHALE_BIN", None)
                else:
                    os.environ["SHALE_BIN"] = old

    def test_missing_shale_bin_raises_clean_error(self) -> None:
        old = os.environ.get("SHALE_BIN")
        os.environ["SHALE_BIN"] = "/nonexistent/path/to/shale"
        try:
            with self.assertRaises(shaledb.ShaleError):
                shaledb.find_binary(download=False)
        finally:
            if old is None:
                os.environ.pop("SHALE_BIN", None)
            else:
                os.environ["SHALE_BIN"] = old


if __name__ == "__main__":
    unittest.main()
