#!/usr/bin/env bash
# The constitution's gauges and gates (see DESIGN.md).
#
# Sizes are gauges, never gates: a module's lines (a crate, a program, a
# server function), the OS's total and CLAUDE.md's characters are measured and
# printed against an aim, a figure past it marked OVER, and none fails. They
# say where a module might split to stay easy to hold whole; they never stop
# work. Speed is bytes, gauged the same way (scripts/budget.sh).
#
# The rest are gates, and fail: zero external dependencies, programs linking
# only the OS's pure shared libraries (they reach the rest by WASI preview 1
# and uiwire), server functions importing Node's own modules only,
# determinism, every crate's license, no local path or email address in a
# committable file, no unsafe code, and the weave's floats its own.
set -uo pipefail
cd "$(dirname "$0")/.."

# Aims, not caps: lines a module holds whole, its tests; the OS's total (crates/
# and tools/: what boots, the kernel, the program worker), its tests; CLAUDE.md.
CRATE_AIM=2000
CRATE_TEST_AIM=1000
REPO_AIM=25000
TEST_AIM=12500
CLAUDE_AIM=8000
# What a program may depend on besides programs/: the OS's shared, pure
# libraries (the protocol, the glyph numbers, paths). Dev-dependencies are
# free: tests may drive a real desktop.
PROGRAM_OS_DEPS="uiwire icons vfs"
# Only these crates may touch the browser, so only they may take the
# wasm-bindgen family.
WEB_CRATES="platform os cpu"
WEB_DEPS="wasm-bindgen js-sys web-sys"
# Registry packages Cargo.lock may hold: the web deps' transitive closure,
# listed by name. Anything new here is a reviewed decision, not a drift.
LOCK_ALLOW="bumpalo cfg-if futures-core futures-task futures-util js-sys once_cell pin-project-lite proc-macro2 quote rustversion slab syn unicode-ident wasm-bindgen wasm-bindgen-macro wasm-bindgen-macro-support wasm-bindgen-shared web-sys"
# Crates whose state must replay bit-for-bit: no floats, no hash-ordered or
# randomly seeded collections, no clocks, no randomness.
DETERMINISTIC_CRATES="wm vfs kernel wasi"
DET_TOKENS="HashMap|HashSet|RandomState|DefaultHasher|Instant|SystemTime|UNIX_EPOCH|thread_rng"
fail=0
over=0

# Crates live under crates/ (the OS), programs/ (what runs in it) and tools/
# (build and dev tools). Tools never ship, but they are Rust in this repo:
# every check below that walks crates walks all three.
crate_dirs=()
os_dirs=()
program_dirs=()
for c in crates/*/ tools/*/ programs/*/; do
  if [ ! -d "$c" ]; then continue; fi
  crate_dirs+=("$c")
  case "$c" in
    programs/*) program_dirs+=("$c") ;;
    *) os_dirs+=("$c") ;;
  esac
done

# 1. Lines of Rust per crate and in total, gauged. Product code and test code
#    (files named tests.rs, and tests/ directories) have aims of their own:
#    tests guard the product, so they are counted, not traded against it.
lines() { # lines of the .rs files under $1..., tests ($T=1) or the rest
  if [ "$T" = 1 ]; then
    find "$@" -name '*.rs' \( -name tests.rs -o -path '*/tests/*' \) -print0
  else
    find "$@" -name '*.rs' ! -name tests.rs ! -path '*/tests/*' -print0
  fi | xargs -0 cat 2>/dev/null | wc -l
}
for c in "${crate_dirs[@]}"; do
  n=$(T=0 lines "$c")
  t=$(T=1 lines "$c")
  printf '%-26s %6d LOC + %5d test (aims %d + %d)\n' "$c" "$n" "$t" "$CRATE_AIM" "$CRATE_TEST_AIM"
  if [ "$n" -gt "$CRATE_AIM" ] || [ "$t" -gt "$CRATE_TEST_AIM" ]; then
    echo "OVER: $c is past a module's aim (a gauge: it might split, nothing waits on it)"
    over=$((over + 1))
  fi
done
total=$(T=0 lines "${os_dirs[@]}")
tests=$(T=1 lines "${os_dirs[@]}")
printf '%-26s %6d LOC + %5d test (aims %d + %d)\n' "total: the OS" "$total" "$tests" "$REPO_AIM" "$TEST_AIM"
if [ "$total" -gt "$REPO_AIM" ] || [ "$tests" -gt "$TEST_AIM" ]; then
  echo "OVER: the OS is past its total aim (a gauge)"
  over=$((over + 1))
fi
printf '%-26s %6d LOC + %5d test (no total: each its own module)\n' "total: programs" \
  "$(T=0 lines "${program_dirs[@]}")" "$(T=1 lines "${program_dirs[@]}")"

# Server functions (api/*.mjs) are modules too: each gauged against a crate's
# aim, and Node's own modules only (a gate) (no npm: scripts/deploy.sh ships each file
# alone). Every quoted specifier after `from`, `import` (a statement or
# `import(`) or `require(` must be `node:...`, wherever it falls: the file is
# read as one line, so a statement may span lines and share one. Whole-line
# `//` comments are skipped, so prose there may say "require()".
for f in api/*.mjs; do
  [ -f "$f" ] || continue
  n=$(wc -l < "$f")
  printf '%-26s %6d LOC (aim %d)\n' "$f" "$n" "$CRATE_AIM"
  if [ "$n" -gt "$CRATE_AIM" ]; then
    echo "OVER: $f is past a module's aim (a gauge)"
    over=$((over + 1))
  fi
  specs=$(grep -v '^[[:space:]]*//' "$f" | tr '\r\n' '  ' \
    | grep -oE "(^|[^[:alnum:]_\$.])(from|import|require)[[:space:]]*\(?[[:space:]]*[\"'][^\"']*" \
    | sed -E "s/^.*[\"']//" | grep -v '^node:')
  if [ -n "$specs" ]; then
    echo "FAIL: $f imports something but Node's own modules (node:...):" $specs
    fail=1
  fi
done

# 2. CLAUDE.md stays a map, not a novel: gauged.
if [ -f CLAUDE.md ]; then
  chars=$(LC_ALL=C.UTF-8 wc -m < CLAUDE.md)
  printf '%-26s %6d chars (aim %d)\n' "CLAUDE.md" "$chars" "$CLAUDE_AIM"
  if [ "$chars" -gt "$CLAUDE_AIM" ]; then
    echo "OVER: CLAUDE.md is past its aim (a gauge)"
    over=$((over + 1))
  fi
fi

# 3. Zero external dependencies: every dependency is a workspace member,
#    except the wasm-bindgen family in web crates. Read from cargo's own view
#    of the manifests (not their text), so table-form, renamed, target-only,
#    workspace-inherited, git and out-of-tree path deps are all seen; then
#    from Cargo.lock, the resolved graph.
if ! meta=$(cargo metadata --format-version 1 --no-deps --offline); then
  echo "FAIL: cargo metadata could not read the workspace"
  fail=1
else
  # One line per package ({"name":..,"version":..) and per declared dependency
  # ({"name":..,"source":..), in order; cargo writes those two keys first. If
  # the dependency count disagrees with cargo's, fail rather than pass blind.
  marks=$(printf '%s\n' "$meta" | grep -oE '\{"name":"[^"]*","(version|source)":("[^"]*"|null)')
  members=$(printf '%s\n' "$marks" | awk -F'"' '$6 == "version" { printf "%s@%s ", $4, $8 }')
  if [ "$(printf '%s\n' "$meta" | grep -o '"req":"' | wc -l)" -ne "$(printf '%s\n' "$marks" | grep -c '"source":')" ]; then
    echo "FAIL: could not read every dependency from cargo metadata"
    fail=1
  fi
  for c in "${crate_dirs[@]}"; do
    toml="${c}Cargo.toml"
    [ -f "$toml" ] || continue
    name=$(awk -F'"' '/^name = "/ { print $2; exit }' "$toml")
    case " $members" in
      *" $name@"*) ;;
      *) echo "FAIL: $toml is not a workspace member, so cargo never checks it"; fail=1 ;;
    esac
  done
  declared=$(printf '%s\n' "$marks" | awk -F'"' -v members="$members" -v web="$WEB_CRATES" -v webdeps="$WEB_DEPS" '
    BEGIN {
      n = split(members, a, " "); for (i = 1; i <= n; i++) { sub(/@.*/, "", a[i]); member[a[i]] = 1 }
      n = split(web, a, " "); for (i = 1; i <= n; i++) webc["compusophy-" a[i]] = 1
      n = split(webdeps, a, " "); for (i = 1; i <= n; i++) webd[a[i]] = 1
    }
    $6 == "version" { pkg = $4; next }
    $6 == "source" {
      if ($7 == ":null" && ($4 in member)) next
      if ((pkg in webc) && ($4 in webd)) next
      printf "FAIL: %s depends on external crate \047%s\047 (%s)\n", pkg, $4, ($7 == ":null" ? "a path outside the workspace" : $8)
    }')
  if [ -n "$declared" ]; then
    echo "$declared"
    fail=1
  fi
  # A program's dependencies, for any target, renamed or not (dev-dependencies
  # are free: tests may drive a real desktop): programs/ crates and
  # PROGRAM_OS_DEPS only. Each dependency's kind follows its "req"; if fewer
  # kinds than dependencies read, fail rather than pass blind.
  programs=""
  for c in "${program_dirs[@]}"; do
    programs+="$(awk -F'"' '/^name = "/ { print $2; exit }' "${c}Cargo.toml") "
  done
  kinds=$(printf '%s\n' "$meta" \
    | grep -oE '\{"name":"[^"]*","version":"|\{"name":"[^"]*","source":("[^"]*"|null),"req":"[^"]*","kind":(null|"[^"]*")')
  if [ "$(printf '%s\n' "$kinds" | grep -c '"kind":')" -ne "$(printf '%s\n' "$marks" | grep -c '"source":')" ]; then
    echo "FAIL: could not read every dependency's kind from cargo metadata"
    fail=1
  fi
  crossed=$(printf '%s\n' "$kinds" | awk -F'"' -v programs="$programs" -v os="$PROGRAM_OS_DEPS" '
    BEGIN {
      n = split(programs, a, " "); for (i = 1; i <= n; i++) { prog[a[i]] = 1; ok[a[i]] = 1 }
      n = split(os, a, " "); for (i = 1; i <= n; i++) ok["compusophy-" a[i]] = 1
    }
    $6 == "version" { pkg = $4; next }
    (pkg in prog) && !($4 in ok) && $0 !~ /"kind":"dev"$/ {
      printf "FAIL: the program %s depends on \047%s\047 (a program may take only programs/ crates and: %s)\n", pkg, $4, os
    }')
  if [ -n "$crossed" ]; then
    echo "$crossed"
    fail=1
  fi
  if [ ! -f Cargo.lock ]; then
    echo "FAIL: no Cargo.lock to check the resolved graph against"
    fail=1
  else
    resolved=$(awk -F'"' -v members="$members" -v allow="$LOCK_ALLOW" '
      BEGIN {
        n = split(members, a, " "); for (i = 1; i <= n; i++) member[a[i]] = 1
        n = split(allow, a, " "); for (i = 1; i <= n; i++) ok[a[i]] = 1
      }
      function check() {
        if (name != "" && src != "" && !(name in ok))
          printf "FAIL: Cargo.lock resolves %s %s from %s\n", name, ver, src
        else if (name != "" && src == "" && !((name "@" ver) in member))
          printf "FAIL: Cargo.lock has %s %s, which is not a workspace member\n", name, ver
        name = ""; ver = ""; src = ""
      }
      /^\[\[package\]\]/ { check(); next }
      /^name = "/ { name = $2 }
      /^version = "/ { ver = $2 }
      /^source = "/ { src = $2 }
      END { check() }
    ' Cargo.lock)
    if [ -n "$resolved" ]; then
      echo "$resolved"
      fail=1
    fi
  fi
fi

# 4. Determinism: in deterministic crates, no floats (types, literals, and
#    *_f32/*_f64 APIs), no hash-ordered or randomly seeded collections, no
#    clocks. Scanned: every code line, plus doc-comment lines inside Rust code
#    fences (doctests compile and run as tests). Plain comments and non-Rust
#    fences (```text) are skipped so docs can explain the rule; strings and
#    trailing comments are not, so write a number like "1.5" another way.
for c in $DETERMINISTIC_CRATES; do
  [ -d "crates/$c" ] || continue
  hits=$(find "crates/$c" -name '*.rs' -print0 | sort -z | xargs -0 awk -v tokens="$DET_TOKENS" '
    function rusty(info,   n, i, w) {
      n = split(info, w, /[ \t,]+/)
      for (i = 1; i <= n; i++)
        if (w[i] != "" && w[i] !~ /^(rust|ignore(-.*)?|should_panic|no_run|compile_fail|test_harness|standalone_crate|edition[0-9]+)$/)
          return 0
      return 1
    }
    FNR == 1 { fence = 0 }
    {
      line = $0; sub(/\r$/, "", line)
      if (line ~ /^[ \t]*\/\/(\/[^\/]|\/$|!)/) {
        body = line; sub(/^[ \t]*\/\/[\/!][ \t]*/, "", body)
        if (body ~ /^(```|~~~)/) {
          if (fence) fence = 0
          else { info = body; sub(/^(```|~~~)[ \t]*/, "", info); fence = 1; rust = rusty(info) }
          next
        }
        if (!fence || !rust) next
        text = body
      } else {
        fence = 0
        if (line ~ /^[ \t]*\/\//) next
        text = line
      }
      t = " " text " "
      if (t ~ ("[^A-Za-z0-9_](" tokens ")[^A-Za-z0-9_]") ||
          t ~ /[^A-Za-z]f(32|64)[^A-Za-z0-9_]/ ||
          t ~ /[^.A-Za-z0-9_][0-9][0-9_]*(\.[0-9]|\.[^.A-Za-z0-9_]|[eE][+-]?[0-9])/)
        print FILENAME ":" FNR ": " line
    }')
  if [ -n "$hits" ]; then
    echo "FAIL: nondeterministic token in crates/$c:"
    echo "$hits"
    fail=1
  fi
done

# 5. Every crate carries the license text: cargo packages only the crate
#    dir, and Apache-2.0 wants the text with every copy.
for c in "${crate_dirs[@]}"; do
  if ! cmp -s LICENSE "${c}LICENSE"; then
    echo "FAIL: ${c}LICENSE is missing or differs from the root LICENSE"
    fail=1
  fi
done

# 6. Privacy: no absolute home-directory paths (they leak the machine's
#    account name) and no email addresses in any file git would commit.
if git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
  leaks=$(git ls-files --cached --others --exclude-standard -z \
    | xargs -0 grep -n -I -E '[A-Za-z]:[/\\]+Users[/\\]|/home/[A-Za-z]|/Users/[A-Za-z]|[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+\.[A-Za-z0-9.-]*[A-Za-z]{2,}' 2>/dev/null)
  if [ -n "$leaks" ]; then
    echo "FAIL: local path or email address in a committable file:"
    echo "$leaks" | cut -c1-160
    fail=1
  fi
fi

# 7. No unsafe code: every crate root forbids it: src/lib.rs, src/main.rs,
#    and the crates cargo makes beside them (src/bin/*.rs, build.rs, each
#    integration test, tests/*.rs).
for c in "${crate_dirs[@]}"; do
  roots=$(find "${c}src" -maxdepth 1 \( -name lib.rs -o -name main.rs \) 2>/dev/null)
  if [ -z "$roots" ]; then
    echo "FAIL: ${c} has no src/lib.rs nor src/main.rs to forbid unsafe code in"
    fail=1
  fi
  more=$(find "${c}src/bin" "${c}tests" -maxdepth 1 -name '*.rs' 2>/dev/null)
  if [ -f "${c}build.rs" ]; then more="$more ${c}build.rs"; fi
  for f in $roots $more; do
    if ! grep -q '^#!\[forbid(unsafe_code)\]' "$f"; then
      echo "FAIL: $f does not #![forbid(unsafe_code)]"
      fail=1
    fi
  done
done

# 8. The weave's floats are its own (programs/weave): a node's figure is set beside other
#    devices', so the same rows and bytes must give the same bits on every device. No std
#    float function whose last bits the platform's library decides: every one std has (the
#    logarithms, exponentials and powers, the cube root and hypotenuse, the trigonometric
#    and hyperbolic functions and their inverses), whether called as a method, by `f64::` or
#    by `<f64>::` (the weave has its own logarithm and exponential, fx). No fused multiply-
#    add or other platform intrinsic, no shared mutable state, no hash-ordered collection,
#    no clock, and no dependency at all. A square root, a floor, a maximum and the like are
#    rounded by IEEE alone, and allowed. Whole-line `//` comments and the tests (tests.rs)
#    are not scanned. The gate is first tried on a line of each kind it refuses, every one
#    of which it must refuse, and on lines the weave writes, none of which it may. The recall
#    (programs/recall) gives the weave a row, so the same holds for it: its floats are the
#    weave's, and the weave is the one crate it takes. And for the loom's mix
#    (programs/loom/src/mix.rs), by which a node keeps or refuses a card: what two devices
#    keep of the same cards must not turn on a library's last bit.
if [ -d programs/weave/src ]; then
  floats='ln|log|log2|log10|ln_1p|exp|exp2|exp_m1|powf|powi|cbrt|hypot|sin|cos|tan|sin_cos'
  floats="$floats|asin|acos|atan|atan2|sinh|cosh|tanh|asinh|acosh|atanh|gamma|ln_gamma|erf|erfc"
  refused='/\.('"$floats"')[ \t]*\(/ || /(f32|f64)[ \t]*>?[ \t]*::[ \t]*('"$floats"')([^A-Za-z0-9_]|$)/ || /mul_add|algebraic_|arch::|target_feature|static mut|thread_local!|OnceLock|LazyLock|Atomic|HashMap|HashSet|Instant|SystemTime/'
  comment='/^[ \t]*\/\// { next }'
  must=('x.ln()' 'x.log(2.0)' 'x.log2()' 'x.log10()' 'x.ln_1p()' 'x.exp()' 'x.exp2()'
    'x.exp_m1()' 'x.powf(y)' 'x.powi(2)' 'x.cbrt()' 'x.hypot(y)' 'x.sin()' 'x.cos()' 'x.tan()'
    'let (s, c) = x.sin_cos();' 'x.asin()' 'x.acos()' 'x.atan()' 'y.atan2(x)' 'x.sinh()'
    'x.cosh()' 'x.tanh()' 'x.asinh()' 'x.acosh()' 'x.atanh()' 'f64::exp(x)' 'f32::ln(x)'
    '<f64>::exp(x)' '< f32 >::ln(x)' 'xs.map(f64::log2)' 'let root = <f64>::cbrt;'
    'x.mul_add(y, z)' 'core::arch::wasm32::f64x2_relaxed_madd(a, b, c)'
    'static mut N: u8 = 0;' 'thread_local! {}' 'OnceLock::new()' 'LazyLock::new(f)'
    'AtomicU64::new(0)' 'HashMap::new()' 'HashSet::new()' 'Instant::now()'
    'SystemTime::now()')
  may=('x.sqrt()' 'x.floor()' 'x.max(y).clamp(-1.0, 8.0)' 'x.is_finite()' 'x.to_bits()'
    'f64::from_bits(0x3fe6_2e42_fee0_0000)' 'f64::from(*p)' 'fx::ln(f64::from(*p) + f)'
    'q = fx::exp(s - top);' 'logits.len()' '// x.ln(), in a comment')
  missed=$(printf '%s\n' "${must[@]}" | awk "$comment"' !('"$refused"') { print }')
  wrong=$(printf '%s\n' "${may[@]}" | awk "$comment $refused"' { print }')
  if [ -n "$missed$wrong" ]; then
    echo "FAIL: the weave's float gate lets by, or refuses, what it must not:"
    printf '%s\n' "$missed" "$wrong" | grep .
    fail=1
  fi
  hits=$(find programs/weave/src programs/recall/src programs/loom/src/mix.rs -name '*.rs' ! -name tests.rs -print0 | sort -z |
    xargs -0 awk "$comment $refused"' { print FILENAME ":" FNR ": " $0 }')
  if [ -n "$hits" ]; then
    echo "FAIL: the weave's floats are its own (programs/weave, programs/recall, the loom's mix):"
    echo "$hits"
    fail=1
  fi
  deps=$(grep -nE '^[[:space:]]*(\[([^]]*\.)?(dev-|build-)?dependencies(\.[^]]*)?\]|(dev-|build-)?dependencies\.)' programs/weave/Cargo.toml)
  if [ -n "$deps" ]; then
    echo "FAIL: programs/weave takes no dependency:"
    echo "$deps"
    fail=1
  fi
  deps=$(awk '/^[[:space:]]*\[/ { s = ($0 ~ /dependencies/); next } s && !/^[[:space:]]*(#|$)/' \
    programs/recall/Cargo.toml | grep -vx 'compusophy-weave.workspace = true')
  if [ -n "$deps" ]; then
    echo "FAIL: programs/recall takes no dependency but the weave:"
    echo "$deps"
    fail=1
  fi
fi

# Sizes past their aims are told, never failed on: only the gates fail.
if [ "$over" -gt 0 ]; then echo "sizes: $over past their aims (gauges, not gates)"; fi
if [ "$fail" = 0 ]; then echo "caps: ok"; fi
exit "$fail"
