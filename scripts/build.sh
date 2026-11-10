#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
host=$(rustc -vV | sed -n 's/^host: //p')
target=${TARGET:-$host}
builder=${CARGO:-cargo}
"$builder" build --release --locked --target "$target"
out=build/$target
rm -rf "$out"
mkdir -p "$out"
cp include/nanocode.h "$out/"
for file in libnanocode.a nanocode.lib libnanocode.dylib libnanocode.so nanocode.dll nanocode.dll.lib libnanocode.dll.a; do
  if [[ -f "target/$target/release/$file" ]]; then cp "target/$target/release/$file" "$out/"; fi
done
"$builder" rustc --release --locked --target "$target" --lib --crate-type staticlib -- --print native-static-libs 2>&1 | sed -n 's/^note: native-static-libs: //p' | tail -1 > "$out/link.txt"
ls -l "$out"
echo "link with: $(cat "$out/link.txt")"
