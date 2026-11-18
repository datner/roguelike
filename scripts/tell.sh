#!/usr/bin/env bash
# Writes the telling samples the owner reads (docs/plans/telling.md, The owner reads
# samples): the narrator's tellings of the named deaths in game/src/telling/samples.rs,
# grouped by angle, with the fragment ids beside each line, and the seeds that give the
# owner's two examples for the tired archer.
#
#   scripts/tell.sh [tellings]     default 200 a death
#   scripts/tell.sh proof          docs/telling/proof.md: 50 floor-bot deaths an origin, told
#                                  once each: how often each angle fires, each fact is present
#                                  and told (docs/plans/telling.md, Proof)
#
# Writes docs/telling/samples.md; regenerate it in every slice that adds words. The
# printer is game/examples/tell.rs. Fails if an owner's example is not reached.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p docs/telling target
if [ "${1:-}" = proof ]; then
  cargo run -q -p game --release --example tell -- proof >target/proof.md
  mv target/proof.md docs/telling/proof.md
  echo "wrote docs/telling/proof.md ($(wc -l <docs/telling/proof.md) lines)"
  exit 0
fi
# Written whole and then moved, so the knowledge base's watcher never sees it half done.
cargo run -q -p game --release --example tell -- "${1:-200}" >target/samples.md
if ! grep -q "^## " target/samples.md; then
  echo "tell.sh: the printer wrote no samples" >&2
  exit 1
fi
mv target/samples.md docs/telling/samples.md
if grep -q "NOT REACHED" docs/telling/samples.md; then
  echo "tell.sh: an owner's example is not reached; see docs/telling/samples.md" >&2
  exit 1
fi
echo "wrote docs/telling/samples.md ($(wc -l <docs/telling/samples.md) lines)"
