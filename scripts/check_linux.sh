#!/usr/bin/env bash
# Verify the exact ELF being packaged on a native Linux runner.
set -euo pipefail
export LC_ALL=C
binary=$(realpath "${1:?expected a Linux executable}")
bash "$(dirname "$0")/check_elf.sh" "$binary"

for image in debian:12-slim ubuntu:22.04 quay.io/rockylinux/rockylinux:9; do
  echo "Testing $image"
  docker run --rm --network none --read-only --tmpfs /work:rw,mode=1777 \
    --user 10001:10001 --workdir /work --env HOME=/work \
    --mount "type=bind,source=$binary,target=/colophon,readonly" \
    "$image" /bin/bash -euc '
      test -z "$(ls -A)"
      /colophon --version
      COLOPHON__SERVER__HOST=127.0.0.1 /colophon &
      pid=$!
      trap "kill $pid 2>/dev/null || true" EXIT
      for attempt in {1..60}; do
        kill -0 "$pid"
        if { exec 3<>/dev/tcp/127.0.0.1/2000; } 2>/dev/null; then
          printf "GET /api/v1/health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n" >&3
          IFS= read -r status <&3
          echo "$status"
          [[ "$status" == "HTTP/1.1 200 "* ]] || exit 1
          exit 0
        fi
        sleep 1
      done
      exit 1
    '
done
