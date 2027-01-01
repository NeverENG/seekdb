#!/usr/bin/env bash
# Run from a clean seekdb checkout with the repository's pinned Rust toolchain.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
cargo build --locked --release -p server --bin seekdb
target=${CARGO_TARGET_DIR:-target}/release/build
args=()
for dir in "$target"/*/*/out; do
  args+=(-L "dependency=$dir" -L "native=$dir")
done
for name in values sql_types sql_function tikv_jemallocator; do
  libs=("$target"/*/*/out/lib"$name"-*.rlib)
  if [[ ${#libs[@]} != 1 || ! -f ${libs[0]} ]]; then
    echo "Expected one $name rlib in a clean build directory" >&2
    exit 1
  fi
  args+=(--extern "$name=${libs[0]}")
done
out=$(mktemp -d)
trap 'rm -f "$out/probe"; rmdir "$out"' EXIT
rustc --edition=2021 -C opt-level=3 -C panic=abort "$here/alloc.rs" "${args[@]}" -o "$out/probe"
"$out/probe"
