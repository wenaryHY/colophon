"""Smoke-test an image across container replacement, with an isolated database volume."""
import json
import secrets
import subprocess
import sys
import time
import urllib.request


def docker(*args):
    return subprocess.check_output(["docker", *args], text=True).strip()


def test_image(image):
    secret = secrets.token_hex(32)
    volume = docker("volume", "create")
    http = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    try:
        for first in [True, False]:
            container = docker(
                "run", "-d", "-p", "127.0.0.1::2000",
                "-e", f"COLOPHON__AUTH__SECRET={secret}",
                "-v", f"{volume}:/app/data", image,
            )
            try:
                port = docker("port", container, "2000/tcp").split(":")[-1]
                origin = f"http://127.0.0.1:{port}"

                def fetch(path, payload=None):
                    req = urllib.request.Request(origin + path)
                    if payload is not None:
                        req.add_header("Content-Type", "application/json")
                        req.add_header("Origin", origin)
                        req.data = json.dumps(payload).encode()
                    with http.open(req, timeout=5) as response:
                        return response.read()

                for attempt in range(60):
                    try:
                        assert json.loads(fetch("/api/v1/health"))["db"] == "ok"
                        break
                    except OSError:
                        if attempt == 59 or docker("inspect", "-f", "{{.State.Running}}", container) != "true":
                            raise
                        time.sleep(1)
                assert docker("exec", container, "id", "-u") != "0"
                assert b"<html" in fetch("/admin").lower()
                status = json.loads(fetch("/api/v1/setup/status"))["data"]
                assert status["installed"] == (not first)
                if first:
                    fetch("/api/v1/setup/initialize", {
                        "site_title": "Container persistence test",
                        "site_description": "Smoke test", "site_url": origin,
                        "admin_url": origin + "/admin", "allow_register": False,
                        "username": "docker-test", "email": "docker@example.com",
                        "password": secrets.token_hex(16), "display_name": "Test",
                    })
                assert b"Container persistence test" in fetch("/")
                print("First start OK" if first else "Recreated container retained the site")
                docker("stop", container)
            except Exception:
                subprocess.run(["docker", "logs", "--tail", "30", container], check=False)
                raise
            finally:
                docker("rm", "-fv", container)
    finally:
        docker("volume", "rm", volume)


if __name__ == "__main__":
    test_image(sys.argv[1])
