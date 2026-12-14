"""Smoke-test and package a single Colophon executable."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import socket
import ssl
import subprocess
import tarfile
import tempfile
import time
from urllib.error import URLError
from urllib.request import HTTPCookieProcessor, HTTPSHandler, ProxyHandler, Request, build_opener
from zipfile import ZIP_DEFLATED, ZipFile


def manual_https(directory: Path, env: dict[str, str], port: int) -> HTTPSHandler:
    """Use an ephemeral, locally trusted certificate. No external CA or host changes."""
    cert = directory / "test.crt"
    key = directory / "test.key"
    config = directory / "openssl.cnf"
    config.write_text(
        "[req]\ndistinguished_name=dn\nprompt=no\nx509_extensions=ext\n"
        "[dn]\nCN=localhost\n[ext]\nsubjectAltName=IP:127.0.0.1\n"
        "basicConstraints=critical,CA:FALSE\nsubjectKeyIdentifier=hash\n",
        encoding="ascii",
    )
    subprocess.run(
        ["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1",
         "-config", str(config), "-keyout", str(key), "-out", str(cert)],
        check=True, capture_output=True,
    )
    env.update(
        COLOPHON__TLS__MODE="manual",
        COLOPHON__TLS__HTTPS_PORT=str(port),
        COLOPHON__TLS__HTTP_PORT="0",
        COLOPHON__TLS__CERT_PATH=str(cert),
        COLOPHON__TLS__KEY_PATH=str(key),
    )
    return HTTPSHandler(context=ssl.create_default_context(cafile=str(cert)))


def smoke_test(binary: Path, *, https: bool = False) -> None:
    with tempfile.TemporaryDirectory(prefix="colophon-smoke-") as folder:
        directory = Path(folder)
        executable = directory / binary.name
        shutil.copy2(binary, executable)
        if https:
            # Exercise Extism in the shipped executable, including the Wasmtime JIT.
            plugin = Path(__file__).resolve().parents[1] / "plugins" / "hello-world-a3f9b2c1"
            dest = directory / "plugins" / plugin.name
            dest.mkdir(parents=True)
            for filename in ("plugin.toml", "plugin.wasm"):
                shutil.copy2(plugin / filename, dest / filename)
        with socket.socket() as listener:
            listener.bind(("127.0.0.1", 0))
            port = listener.getsockname()[1]
        scheme = "https" if https else "http"
        origin = f"{scheme}://127.0.0.1:{port}"
        env = {key: value for key, value in os.environ.items() if not key.startswith("COLOPHON__")}
        env.update(COLOPHON__SERVER__HOST="127.0.0.1", COLOPHON__SERVER__PORT=str(port))
        handlers = [manual_https(directory, env, port)] if https else []
        opener = build_opener(ProxyHandler({}), HTTPCookieProcessor(), *handlers)

        def fetch(path: str, data: dict | None = None) -> bytes:
            request = Request(
                origin + path,
                data=json.dumps(data).encode() if data is not None else None,
                headers={"Content-Type": "application/json"} if data is not None else {},
            )
            with opener.open(request, timeout=10) as response:
                return response.read()

        log_path = directory / "server.log"
        with log_path.open("wb") as log:
            process = subprocess.Popen(
                [str(executable)], cwd=directory, env=env, stdout=log, stderr=subprocess.STDOUT,
            )
            try:
                deadline = time.monotonic() + 60
                while True:
                    try:
                        fetch("/api/v1/health")
                        break
                    except (OSError, URLError):
                        if process.poll() is not None or time.monotonic() >= deadline:
                            raise RuntimeError("Standalone server failed to start") from None
                        time.sleep(0.25)

                entry = fetch("/admin").decode()
                module = re.search(r'src="(/admin/assets/[^"]+\.js)"', entry)
                if not module or not fetch(module[1]):
                    raise RuntimeError("Embedded admin JavaScript is missing")
                fetch("/api/v1/setup/initialize", {
                    "site_title": "Colophon standalone smoke test",
                    "site_description": "Release smoke test",
                    "site_url": origin,
                    "admin_url": f"{origin}/admin",
                    "allow_register": False,
                    "username": "release-test",
                    "email": "release-test@example.com",
                    "password": "release-test-only-password",
                    "display_name": "Release test",
                })
                if b"Colophon standalone smoke test" not in fetch("/"):
                    raise RuntimeError("The embedded default theme did not render")
                if https:
                    fetch("/api/v1/auth/login", {
                        "login": "release-test", "password": "release-test-only-password",
                    })
                    for step, enabled in enumerate((True, False, True)):
                        if step:
                            fetch(f"/api/v1/admin/plugins/{plugin.name}/toggle", {})
                        title = f"Plugin check {step}"
                        post = json.loads(fetch("/api/v1/admin/posts", {
                            "title": title, "content_md": "Release verification",
                        }))["data"]
                        expected = title + (" [Wasm Validated]" if enabled else "")
                        if post["title"] != expected:
                            raise RuntimeError("Wasm filter failed or ran multiple times")
            except Exception:
                print(log_path.read_text(encoding="utf-8", errors="replace"))
                raise
            finally:
                if process.poll() is None:
                    process.terminate()
                    try:
                        process.wait(timeout=5)
                    except subprocess.TimeoutExpired:
                        process.kill()
                        process.wait()


def package(binary: Path, label: str, platform: str, arch: str, output: Path) -> Path:
    version = re.sub(r"[^a-zA-Z0-9._-]", "-", label)
    name = f"colophon-{version}-{platform}-{arch}"
    output.mkdir(parents=True, exist_ok=True)
    if platform == "windows":
        artifact = output / f"{name}.zip"
        with ZipFile(artifact, "w", compression=ZIP_DEFLATED) as archive:
            archive.write(binary, f"{name}/colophon.exe")
    else:
        artifact = output / f"{name}.tar.gz"
        with tarfile.open(artifact, "w:gz") as archive:
            archive.add(binary, arcname=f"{name}/colophon", recursive=False)
    with artifact.open("rb") as file:
        digest = hashlib.file_digest(file, "sha256").hexdigest()
    artifact.with_name(f"{artifact.name}.sha256").write_text(
        f"{digest}  {artifact.name}\n", encoding="utf-8",
    )
    return artifact


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("label")
    parser.add_argument("platform", choices=["linux", "macos", "windows"])
    parser.add_argument("arch", choices=["x86_64", "aarch64"])
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    reported = subprocess.check_output([str(binary), "--version"], text=True, timeout=10).strip()
    version = reported.split()[-1]
    print(f"Testing {reported}")
    if os.environ.get("GITHUB_REF_TYPE") == "tag" and args.label != f"v{version}":
        raise RuntimeError(f"Tag {args.label} does not match {reported}")
    smoke_test(binary)
    smoke_test(binary, https=True)
    print(package(args.binary, args.label, args.platform, args.arch, args.output))


if __name__ == "__main__":
    main()
