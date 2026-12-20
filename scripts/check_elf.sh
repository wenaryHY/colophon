#!/usr/bin/env bash
# Verify the exact ELF being packaged on a native Linux runner.
set -euo pipefail
export LC_ALL=C
binary=$(realpath "${1:?expected a Linux executable}")
dynamic=$(readelf -dW "$binary")
program=$(readelf -lW "$binary")
versions=$(readelf --version-info -W "$binary")
# Fully static non-PIE files have no dynamic symbol table.
if ! symbols=$(objdump -T "$binary" 2>&1); then
  grep -q 'not a dynamic object' <<<"$symbols" || { echo "$symbols" >&2; exit 1; }
fi
printf '%s\n' "$dynamic"
if grep -Eq 'NEEDED|lib(ssl|crypto)\.so' <<<"$dynamic" || grep -qw INTERP <<<"$program"; then
  echo 'Expected a static musl executable without shared libraries or an interpreter' >&2
  exit 1
fi
if grep -q 'GLIBC_' <<<"$versions$symbols"; then
  echo 'Unexpected glibc symbol requirement in static musl build' >&2
  exit 1
fi
