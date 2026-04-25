#!/usr/bin/env bash
# audit_unsafe.sh — fail if any `unsafe` block in backend/src is not declared in
# agent/unsafe-ledger.toml.
#
# This is a string-level scan (not a real Rust parser). It is intentionally
# strict: false positives are easily resolved by adding an ignore_pattern.
# False negatives (missed unsafe) are unacceptable, so the scan is broad.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
LEDGER="$ROOT/agent/unsafe-ledger.toml"

if [[ ! -f "$LEDGER" ]]; then
  echo "audit_unsafe: ledger not found at $LEDGER" >&2
  exit 2
fi

# Collect declared fingerprints from the ledger.
# We extract every `fingerprint = "…"` value.
declared_fingerprints="$(grep -E '^[[:space:]]*fingerprint[[:space:]]*=' "$LEDGER" | sed -E 's/^[[:space:]]*fingerprint[[:space:]]*=[[:space:]]*"(.*)"[[:space:]]*$/\1/' || true)"

# Walk backend Rust sources for the literal token `unsafe `.
# Skip lines that look like:
#   - comments (// or ///)
#   - CSP HeaderValue strings containing the literal "unsafe-inline"
#   - the macro literal "unsafe_op_in_unsafe_fn" lint name
violations=0
while IFS= read -r match; do
  file="${match%%:*}"
  rest="${match#*:}"
  line_no="${rest%%:*}"
  line="${rest#*:}"

  # Skip comments.
  trimmed="$(echo "$line" | sed -E 's/^[[:space:]]+//')"
  if [[ "$trimmed" == //* ]]; then continue; fi

  # Skip CSP header strings.
  if echo "$line" | grep -qE 'HeaderValue::from_static.*unsafe-inline'; then continue; fi

  # Skip lint name references.
  if echo "$line" | grep -q 'unsafe_op_in_unsafe_fn'; then continue; fi

  # Now check whether this unsafe block is declared. We match on a substring
  # of the declared fingerprint (since fingerprints in the ledger include the
  # whole unsafe { … } expression).
  matched=0
  while IFS= read -r fp; do
    [[ -z "$fp" ]] && continue
    # Use grep -F (fixed string) on the line.
    if echo "$line" | grep -qF "$fp"; then
      matched=1
      break
    fi
  done <<< "$declared_fingerprints"

  if [[ $matched -eq 0 ]]; then
    echo "❌ undeclared unsafe at $file:$line_no"
    echo "   $line"
    echo "   Add an entry to agent/unsafe-ledger.toml (requires @security-lead approval)."
    violations=$((violations + 1))
  fi
done < <(grep -RInE '\bunsafe\s*[{(]' "$ROOT/backend/src" || true)

if [[ $violations -gt 0 ]]; then
  echo ""
  echo "audit_unsafe: $violations undeclared unsafe block(s) found." >&2
  exit 1
fi

echo "audit_unsafe: ok (all unsafe blocks declared in $LEDGER)"
