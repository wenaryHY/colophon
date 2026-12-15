#!/usr/bin/env bash
# Quick benchmark launcher - place in project root
# Usage: ./bench.sh

cd "$(dirname "$0")"

BENCH_DIR="crates/colophon-server/benches"
if [ ! -d "$BENCH_DIR" ]; then
    echo "Error: ${BENCH_DIR} directory not found"
    exit 1
fi

bash "${BENCH_DIR}/run_all.sh"
