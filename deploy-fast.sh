#!/usr/bin/env bash
# Upgrade an existing systemd installation from native Linux or WSL.
set -euo pipefail
cd "$(dirname "$0")"
if [[ -f .env.deploy ]]; then source .env.deploy; fi

host=${DEPLOY_SERVER_IP:?Set DEPLOY_SERVER_IP in .env.deploy}
user=${DEPLOY_SERVER_USER:-root}
root=${DEPLOY_SERVER_PATH:-/opt/colophon}
db=${DEPLOY_DATABASE_PATH:-/var/lib/colophon/colophon.db}
backup=${DEPLOY_BACKUP_DIR:-/var/backups/colophon}
health=${DEPLOY_HEALTH_CHECK_URL:-http://127.0.0.1:2000/api/v1/health}
service=${DEPLOY_SERVICE:-colophon}
opts=(-i "${DEPLOY_SSH_KEY_PATH:-$HOME/.ssh/id_ed25519}" -o ConnectTimeout=10)
remote="$user@$host"
[[ "$remote" != -* ]] || exit 2
# One shell-safe argument transports paths and URLs without remote shell expansion.
settings=$(printf '%s\0' "$root" "$db" "$backup" "$health" "$service" | base64 -w0)
arch=$(uname -m)
case "$arch" in
  x86_64|aarch64) ;;
  *) echo "Unsupported Linux architecture: $arch" >&2; exit 1 ;;
esac
[[ "$(ssh "${opts[@]}" "$remote" uname -m)" == "$arch" ]] || {
  echo "The build machine and server architectures must match" >&2; exit 1
}
target="$arch-unknown-linux-musl"
rustup target add "$target"
npm ci --prefix src/admin/ui
npm run build --prefix src/admin/ui
export "CC_${target//-/_}=musl-gcc"
export "CARGO_TARGET_${arch^^}_UNKNOWN_LINUX_MUSL_LINKER=musl-gcc"
SQLX_OFFLINE=true cargo build --locked --release --target "$target" -p colophon-server --bin colophon
binary="${CARGO_TARGET_DIR:-target}/$target/release/colophon"
bash scripts/check_elf.sh "$binary"
"$binary" --version

# Only send the new binary and generated admin bundle. Keep site-specific overrides.
stage=$(ssh "${opts[@]}" "$remote" 'mktemp -d /tmp/colophon.XXXXXXXXXX')
[[ "$stage" =~ ^/tmp/colophon\.[a-zA-Z0-9]{10}$ ]] || exit 1
trap 'ssh "${opts[@]}" "$remote" "rm -rf -- $stage" || true' EXIT
scp "${opts[@]}" "$binary" "$remote:$stage/colophon"
scp "${opts[@]}" -r src/admin/dist "$remote:$stage/dist"
ssh "${opts[@]}" "$remote" "python3 - $stage $settings" < scripts/activate.py
