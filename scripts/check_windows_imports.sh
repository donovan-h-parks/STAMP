#!/usr/bin/env bash
# Fail if a Windows executable needs the Microsoft C runtime installed: if it
# imports VCRUNTIME140.dll, MSVCP140.dll, ucrtbase.dll or one of the
# api-ms-win-crt-*.dll forwarders. STAMP's executables link the C runtime
# statically (.cargo/config.toml), so that they start on a PC without the
# Visual C++ redistributable; this checks that they still do.
#
#   scripts/check_windows_imports.sh target/release/stamp.exe target/release/stamp-cli.exe
#
# Reads the import table with llvm-objdump (on the PATH, as on GitHub's
# Windows runners and most Linux machines with LLVM, or from rustup's
# llvm-tools component), or else with Visual Studio's dumpbin, found with
# vswhere. The CI and release workflows run it on Windows; it works on Linux
# too, for executables cross-compiled with cargo-xwin.
set -euo pipefail

if [ "$#" -eq 0 ]; then
  echo "usage: $0 program.exe..." >&2
  exit 2
fi

# Prints the names of the DLLs a program imports, one a line.
if command -v llvm-objdump >/dev/null 2>&1; then
  imports() { llvm-objdump -p "$1" | tr -d '\r' | sed -n 's/^[[:space:]]*DLL Name: *//p'; }
elif objdump="$(find "$(rustc --print sysroot 2>/dev/null)/lib/rustlib" \
  -name 'llvm-objdump*' -type f 2>/dev/null | head -n 1)" && [ -n "$objdump" ]; then
  imports() { "$objdump" -p "$1" | tr -d '\r' | sed -n 's/^[[:space:]]*DLL Name: *//p'; }
else
  vswhere="/c/Program Files (x86)/Microsoft Visual Studio/Installer/vswhere.exe"
  dumpbin=""
  if [ -f "$vswhere" ]; then
    dumpbin="$("$vswhere" -latest -products '*' -find 'VC/Tools/MSVC/**/bin/Hostx64/x64/dumpbin.exe' |
      tr -d '\r' | head -n 1)"
  fi
  if [ -z "$dumpbin" ]; then
    echo "::error::Neither llvm-objdump nor dumpbin was found to read the imports of $*"
    exit 1
  fi
  # Options with "-", not "/", which Git Bash would take for a path.
  imports() { "$dumpbin" -NOLOGO -DEPENDENTS "$1" | tr -d '\r' | sed -n 's/^[[:space:]]*\([^[:space:]]*\.[dD][lL][lL]\)$/\1/p'; }
fi

status=0
for exe in "$@"; do
  if [ ! -f "$exe" ]; then
    echo "::error::$exe does not exist"
    status=1
    continue
  fi
  dlls="$(imports "$exe")"
  # Every Windows program imports KERNEL32.dll; without it the import table
  # was not read, and an empty list would pass for a good one.
  if ! grep -qix 'kernel32\.dll' <<<"$dlls"; then
    echo "::error::Could not read the imports of $exe (KERNEL32.dll not among them):"
    echo "$dlls"
    status=1
    continue
  fi
  runtime="$(grep -iE '^(vcruntime|msvcp|msvcr|ucrtbase|api-ms-win-crt-)' <<<"$dlls" || true)"
  if [ -n "$runtime" ]; then
    echo "::error::$exe needs the Microsoft C runtime installed: it imports ${runtime//$'\n'/ }. Is target-feature=+crt-static in .cargo/config.toml still applied (RUSTFLAGS set in the environment replaces it)?"
    status=1
  else
    echo "$exe imports no C-runtime DLL: ${dlls//$'\n'/ }"
  fi
done
exit "$status"
