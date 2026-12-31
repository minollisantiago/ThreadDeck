#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"

version=20261202
name="llvm-mingw-${version}-ucrt-ubuntu-22.04-x86_64"
cache="${XDG_CACHE_HOME:-$HOME/.cache}/threaddeck-rune"
toolchain="$cache/$name"
if [[ ! -x "$toolchain/bin/x86_64-w64-mingw32-gcc" ]]; then
  mkdir -p "$cache"
  archive="$cache/$name.tar.xz"
  curl --fail --location --proto '=https' --tlsv1.2 \
    "https://github.com/mstorsjo/llvm-mingw/releases/download/$version/$name.tar.xz" -o "$archive"
  echo "a6e2251b0e80035795726afe6b8f5be7c095826ff28434188ce18c4b82f0802b  $archive" | sha256sum --check
  tar -xJf "$archive" -C "$cache"
fi
export PATH="$toolchain/bin:$PATH"
export THREADDECK_LLVM_MINGW="$toolchain"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="$PWD/scripts/windows-link.sh"
export CC_x86_64_pc_windows_gnu=x86_64-w64-mingw32-gcc
export AR_x86_64_pc_windows_gnu=x86_64-w64-mingw32-ar
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS="-C dlltool=$toolchain/bin/x86_64-w64-mingw32-dlltool"
cargo="${CARGO_HOME:-$HOME/.cargo}/bin/cargo"
"$cargo" build --locked --target x86_64-pc-windows-gnu --profile preview
# GNU WebView2 uses Microsoft's loader DLL. Bundle it beside the standalone
# companion; the Rune app does not import it and still starts without WebView2.
"$cargo" metadata --locked --format-version 1 --filter-platform x86_64-pc-windows-gnu | node --input-type=module -e '
import { readFileSync, copyFileSync } from "node:fs"
import { dirname, join } from "node:path"
const metadata = JSON.parse(readFileSync(0, "utf8"))
const packages = metadata.packages.filter(p => p.name === "webview2-com-sys")
if (packages.length !== 1) throw Error("Expected one locked WebView2 loader")
const loader = join(dirname(packages[0].manifest_path), "x64/WebView2Loader.dll")
copyFileSync(loader, join(metadata.target_directory, "x86_64-pc-windows-gnu/preview/WebView2Loader.dll"))
'
