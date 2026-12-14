#!/usr/bin/env bash
# Does each Linux executable and library a release ships start on the oldest
# glibc Meadow supports?
#
#   scripts/glibc-floor.sh FILE...
#
# Each FILE is an ELF file, or a `.tar.gz`, of which every ELF file in it is
# looked at: what people download is what is checked. Fails if any needs a
# version of glibc newer than the floor, naming the symbols that do.
#
# The dynamic loader refuses to start a program that asks for a version the
# machine's glibc does not define, even where the program would have managed
# without the function: one linked on a new system stops working on older ones
# with nothing in its source having changed. (Where the linker marked the
# version weak, as Rust's own does, the program starts, under a warning from
# the loader every time. That fails here too.) So the Linux builds are made in
# a container whose glibc is the floor, and this is what notices if one is not.
#
# `GLIBC_FLOOR` is the floor, for asking about another. Raising the one here
# is dropping systems people use: README.md names it and them.
set -euo pipefail

floor=${GLIBC_FLOOR:-2.35}
[ $# -gt 0 ] || { echo "usage: scripts/glibc-floor.sh FILE..." >&2; exit 2; }
command -v readelf > /dev/null || { echo "readelf is needed: install binutils" >&2; exit 2; }
export LC_ALL=C

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
failed=0

is_elf() { [ "$(head -c 4 "$1" | od -An -tx1 | tr -d ' \n')" = 7f454c46 ]; }

# Is glibc version `$1`, as `GLIBC_2.39` is written, one the floor defines? A
# name with no number in it (`GLIBC_ABI_DT_RELR`) is a way of linking that
# only later versions read, and counts as newer.
old_enough() {
  local v=${1#GLIBC_}
  [[ $v =~ ^[0-9]+(\.[0-9]+)*$ ]] || return 1
  [ "$(printf '%s\n%s\n' "$v" "$floor" | sort -V | tail -n 1)" = "$floor" ]
}

# The ELF file `$1`, called `$2` in what is said.
check() {
  local needs symbols version newest="no glibc" bad=0
  # A file cut short is an error readelf writes and exits 0 after.
  if readelf -W --version-info --dyn-syms "$1" 2>&1 > /dev/null | grep 'Error:' >&2; then
    echo "$2 cannot be read" >&2
    failed=1
    return
  fi
  # The versions the loader looks for before it starts the file.
  needs=$(readelf -W --version-info "$1" | awk '
    /^Version needs section/ { on = 1; next }
    /^Version / { on = 0 }
    on { for (i = 1; i < NF; i++) if ($i == "Name:" && $(i + 1) ~ /^GLIBC_/) print $(i + 1) }
  ' | sort -Vu)
  symbols=$(readelf -W --dyn-syms "$1")
  for version in $needs; do
    if old_enough "$version"; then
      newest=$version
      continue
    fi
    bad=1
    echo "$2 needs $version, newer than glibc $floor, for:" >&2
    awk -v v="$version" '
      { for (i = 1; i <= NF; i++) if ((at = index($i, "@")) && substr($i, at + 1) == v) { print "  " substr($i, 1, at - 1); n++ } }
      END { if (!n) print "  (no symbol: it is how the file was linked)" }
    ' <<< "$symbols" | sort -u >&2
  done
  if [ "$bad" = 1 ]; then failed=1; else echo "$2: $newest"; fi
}

for file in "$@"; do
  case "$file" in
    *.tar.gz)
      dir=$(mktemp -d "$work/XXXXXX")
      tar -xzf "$file" -C "$dir"
      found=0
      while IFS= read -r -d '' f; do
        is_elf "$f" || continue
        found=1
        check "$f" "$(basename "$file"): ${f#"$dir"/}"
      done < <(find "$dir" -type f -print0)
      # Nothing looked at is not a pass.
      [ "$found" = 1 ] || { echo "$file holds no ELF file" >&2; failed=1; }
      rm -rf "$dir"
      ;;
    *)
      is_elf "$file" || { echo "$file is not an ELF file" >&2; exit 2; }
      check "$file" "$(basename "$file")"
      ;;
  esac
done

if [ "$failed" = 1 ]; then
  echo "not every file is one for glibc $floor" >&2
  exit 1
fi
echo "none needs a glibc newer than $floor"
