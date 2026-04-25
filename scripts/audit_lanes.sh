#!/usr/bin/env bash
# audit_lanes.sh — verify every lane declared in agent/proof-lanes.toml has a
# matching recipe in justfile.
#
# This catches drift where a lane is added/renamed in one file but not the other.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
LANES="$ROOT/agent/proof-lanes.toml"
JUSTFILE="$ROOT/justfile"

if [[ ! -f "$LANES" ]]; then
  echo "audit_lanes: $LANES not found" >&2
  exit 2
fi
if [[ ! -f "$JUSTFILE" ]]; then
  echo "audit_lanes: $JUSTFILE not found" >&2
  exit 2
fi

# Extract lane names: lines like `[lanes.fast]` → `fast`.
declared_lanes="$(grep -E '^\[lanes\.' "$LANES" | sed -E 's/^\[lanes\.([^]]+)\]/\1/' || true)"

# Extract recipe names from justfile: lines that start with a name followed by
# a colon and optional dependencies. We strip recipe attributes / shebangs.
just_recipes="$(grep -E '^[a-zA-Z][a-zA-Z0-9_-]*:' "$JUSTFILE" | sed -E 's/^([a-zA-Z][a-zA-Z0-9_-]*):.*/\1/' || true)"

missing=0
while IFS= read -r lane; do
  [[ -z "$lane" ]] && continue
  if ! echo "$just_recipes" | grep -qx "$lane"; then
    echo "❌ lane '$lane' declared in $LANES but no matching recipe in $JUSTFILE"
    missing=$((missing + 1))
  fi
done <<< "$declared_lanes"

if [[ $missing -gt 0 ]]; then
  echo ""
  echo "audit_lanes: $missing lane(s) drifted between proof-lanes.toml and justfile." >&2
  exit 1
fi

echo "audit_lanes: ok (all $(echo "$declared_lanes" | grep -c .) lanes declared in TOML have justfile recipes)"
