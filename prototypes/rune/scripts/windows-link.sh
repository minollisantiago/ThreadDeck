#!/usr/bin/env bash
set -euo pipefail
compiler="${THREADDECK_LLVM_MINGW:?Set by build-windows.sh}/bin/x86_64-w64-mingw32-gcc"
builtins="$("$compiler" -print-libgcc-file-name)"
args=()
for argument in "$@"; do
  # rustc's GNU target names GCC runtimes; LLVM-MinGW supplies their LLVM equivalents.
  case "$argument" in
    -lgcc_eh) args+=(-lunwind) ;;
    -lgcc) args+=("$builtins") ;;
    *) args+=("$argument") ;;
  esac
done
exec "$compiler" "${args[@]}"
