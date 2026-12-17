from __future__ import annotations

import json
import os
import platform
import shutil
import stat
import subprocess
import tarfile
import tempfile
import urllib.request
import zipfile
from pathlib import Path
from typing import Any, Mapping, Sequence

__version__ = "0.1.3"
REPO = "jbcallv/shaledb"


class ShaleError(RuntimeError):
    """Raised when the shale CLI returns an error or cannot be located."""


def release_asset_name(system: str | None = None, machine: str | None = None) -> str:
    sys_name = (system or platform.system()).lower()
    arch = (machine or platform.machine()).lower()
    if arch in {"x86_64", "amd64"}:
        arch_tag = "x86_64"
    elif arch in {"arm64", "aarch64"}:
        arch_tag = "aarch64" if sys_name == "linux" else "arm64"
    else:
        raise ShaleError(f"unsupported CPU architecture: {arch}")

    if sys_name == "linux":
        return f"shaledb-linux-{arch_tag}.tar.gz"
    if sys_name == "darwin":
        return f"shaledb-darwin-{arch_tag}.tar.gz"
    if sys_name == "windows":
        return f"shaledb-windows-{arch_tag}.zip"
    raise ShaleError(f"unsupported OS: {sys_name}")


def _cache_bin_path() -> Path:
    root = Path(os.environ.get("XDG_CACHE_HOME", Path.home() / ".cache")) / "shaledb" / "bin"
    name = "shale.exe" if platform.system().lower() == "windows" else "shale"
    return root / name


def _download_binary(dest: Path) -> Path:
    asset = release_asset_name()
    url = os.environ.get("SHALE_RELEASE_URL") or (
        f"https://github.com/{REPO}/releases/latest/download/{asset}"
    )
    dest.parent.mkdir(parents=True, exist_ok=True)

    with tempfile.TemporaryDirectory() as tmp:
        archive = Path(tmp) / asset
        try:
            with urllib.request.urlopen(url, timeout=60) as resp, archive.open("wb") as fh:
                shutil.copyfileobj(resp, fh)
        except Exception as exc:
            raise ShaleError(f"failed to download {url}: {exc}") from exc

        if asset.endswith(".zip"):
            with zipfile.ZipFile(archive) as zf:
                zf.extract(dest.name, tmp)
        else:
            with tarfile.open(archive, "r:gz") as tf:
                member = tf.getmember(dest.name)
                tf.extract(member, tmp)

        extracted = Path(tmp) / dest.name
        shutil.move(str(extracted), str(dest))

    if platform.system().lower() != "windows":
        dest.chmod(dest.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
    return dest


def find_binary(download: bool = True) -> Path:
    env_bin = os.environ.get("SHALE_BIN")
    if env_bin:
        p = Path(env_bin)
        if p.is_file():
            return p
        raise ShaleError(f"SHALE_BIN points to missing file: {env_bin}")

    on_path = shutil.which("shale")
    if on_path:
        return Path(on_path)

    cached = _cache_bin_path()
    if cached.is_file():
        return cached
    if not download:
        raise ShaleError("shale binary not found on PATH; set SHALE_BIN or allow download=True")
    return _download_binary(cached)


def run_shale(
    args: Sequence[str],
    *,
    cache_dir: str | Path | None = None,
    env: Mapping[str, str] | None = None,
    download: bool = True,
) -> subprocess.CompletedProcess[str]:
    binary = find_binary(download=download)
    cmd: list[str] = [str(binary)]
    if cache_dir is not None:
        cmd.extend(["--cache-dir", str(cache_dir)])
    cmd.extend(args)

    proc_env = os.environ.copy()
    if env:
        proc_env.update(env)

    res = subprocess.run(cmd, text=True, capture_output=True, env=proc_env)
    if res.returncode != 0:
        msg = res.stderr.strip() or res.stdout.strip() or f"exit code {res.returncode}"
        raise ShaleError(msg)
    return res


def query(
    shql: str,
    *,
    cache_dir: str | Path | None = None,
    env: Mapping[str, str] | None = None,
    download: bool = True,
) -> Any:
    res = run_shale(["query", shql, "--format", "json"], cache_dir=cache_dir, env=env, download=download)
    out = res.stdout.strip()
    return json.loads(out) if out else []


def schemas(
    pattern: str,
    *,
    cache_dir: str | Path | None = None,
    env: Mapping[str, str] | None = None,
    download: bool = True,
) -> Any:
    res = run_shale(["schemas", pattern, "--format", "json"], cache_dir=cache_dir, env=env, download=download)
    out = res.stdout.strip()
    return json.loads(out) if out else []


def inspect(
    pattern: str,
    *,
    cache_dir: str | Path | None = None,
    env: Mapping[str, str] | None = None,
    download: bool = True,
) -> str:
    return run_shale(["inspect", pattern], cache_dir=cache_dir, env=env, download=download).stdout


def verify(
    pattern: str,
    schema: str,
    *,
    cache_dir: str | Path | None = None,
    env: Mapping[str, str] | None = None,
    download: bool = True,
) -> str:
    return run_shale(["verify", pattern, "--schema", schema], cache_dir=cache_dir, env=env, download=download).stdout


__all__ = [
    "ShaleError",
    "__version__",
    "find_binary",
    "inspect",
    "query",
    "release_asset_name",
    "run_shale",
    "schemas",
    "verify",
]
