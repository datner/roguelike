#!/usr/bin/env bash
# Audit ledger: which docs the auditor agent has covered, at which content hash.
# Coverage is what this script records, never what an agent claims.
#
#   scripts/audit.sh status          docs never audited or changed since (the only meaning of "due")
#   scripts/audit.sh unit DOC        the unit for one agent call: DOC plus the docs it links to
#   scripts/audit.sh refs DOC        backticked identifiers found in no code, data or other doc
#   scripts/audit.sh candidates [N]  doc pairs sharing identifiers but linking neither way (synthesis leads)
#   scripts/audit.sh batch [N]       the next N due units, each with its refs: one agent call per block
#   scripts/audit.sh accept DOC FILE verify FILE, then record DOC; a failed quote leaves DOC due
#   scripts/audit.sh verify FILE     check a findings file: every quote is at its path:line
#   scripts/audit.sh record DOC...   mark DOCs audited at their current hash (after a verified report)
#
# A findings file has one line per finding side: `path:LINE | verbatim quote`.
# A quote absent from that line (whitespace-normalised) fails: the finding is dropped.
set -euo pipefail

LEDGER=docs/audits/ledger.tsv

# Generated or non-claim docs are not audited: MAP is rewritten by a script, audits hold ledgers.
docs() {
  find docs -name '*.md' -not -path 'docs/audits/*' -not -name MAP.md | LC_ALL=C sort
}

hash_of() { shasum -a 256 "$1" | cut -d' ' -f1; }

# What the ledger stores: the doc and every doc in its unit, so a changed neighbour makes it due.
unit_hash() {
  "$0" unit "$1" | while IFS= read -r f; do hash_of "$f"; done | shasum -a 256 | cut -d' ' -f1
}

recorded() { # path -> recorded hash, or empty
  [ -f "$LEDGER" ] && awk -F'\t' -v p="$1" '$1 == p { h = $2 } END { print h }' "$LEDGER" || true
}

cmd=${1:-status}
shift || true

case "$cmd" in
status)
  total=0 due=0
  while IFS= read -r d; do
    total=$((total + 1))
    old=$(recorded "$d")
    if [ -z "$old" ]; then
      echo "new      $d"
      due=$((due + 1))
    elif [ "$old" != "$(unit_hash "$d")" ]; then
      echo "changed  $d"
      due=$((due + 1))
    fi
  done < <(docs)
  echo "audited $((total - due)) of $total docs; $due due"
  ;;

unit)
  doc=${1:?usage: audit.sh unit DOC}
  echo "$doc"
  # [[Title]] links resolve to the doc whose frontmatter title matches.
  grep -o '\[\[[^]|#]*' "$doc" | sed 's/^\[\[//' | LC_ALL=C sort -u | while IFS= read -r t; do
    [ -n "$t" ] || continue
    docs | while IFS= read -r d; do
      if sed -n '1,12p' "$d" | grep -qix "title: *\"\?$(printf '%s' "$t" | sed 's/[][\.*^$/]/\\&/g')\"\?"; then
        echo "$d"
      fi
    done
  done | LC_ALL=C sort -u
  ;;

refs)
  # Drift without a model: a backticked identifier that exists in no code, data or other doc.
  # Noise is expected (a proposal names things not built yet); the agent judges these, not reads all.
  doc=${1:?usage: audit.sh refs DOC}
  grep -o '`[A-Za-z_][A-Za-z0-9_]\{3,\}`' "$doc" | tr -d '`' | LC_ALL=C sort -u | while IFS= read -r tok; do
    case "$tok" in *[_A-Z]*) ;; *) continue ;; esac # plain lowercase words are prose, not ids
    if ! grep -rqwF --include='*.rs' --include='*.ron' --include='*.sh' --include='*.ts' --include='*.toml' \
      -e "$tok" game front gui bench rq data scripts .pi 2>/dev/null &&
      ! grep -rqwF --include='*.md' -e "$tok" docs --exclude="$(basename "$doc")" 2>/dev/null; then
      echo "unresolved  $tok"
    fi
  done
  ;;

candidates)
  # Synthesis candidates from the link graph: two docs that share several uncommon identifiers
  # but do not link either way are where an interaction may be stated nowhere. Ranked by overlap.
  docs | tr '\n' '\0' | xargs -0 awk '
    function add(arr, k, v) { arr[k] = arr[k] SUBSEP v }
    FNR == 1 { inhead = 1 }
    FNR <= 12 && /^title:/ { t = $0; sub(/^title: *"?/, "", t); sub(/"? *$/, "", t); title[t] = FILENAME; mine[FILENAME] = t }
    {
      line = $0
      while (match(line, /`[A-Za-z_][A-Za-z0-9_]+`/)) {
        tok = substr(line, RSTART + 1, RLENGTH - 2); line = substr(line, RSTART + RLENGTH)
        if (tok !~ /[_A-Z]/ || length(tok) < 5) continue
        if (!((FILENAME, tok) in seen)) { seen[FILENAME, tok] = 1; docsof[tok] = docsof[tok] SUBSEP FILENAME; n[tok]++ }
      }
      line = $0
      while (match(line, /\[\[[^]|#]+/)) {
        l = substr(line, RSTART + 2, RLENGTH - 2); line = substr(line, RSTART + RLENGTH)
        links[FILENAME, l] = 1
      }
    }
    END {
      for (tok in n) {
        if (n[tok] < 2 || n[tok] > 6) continue
        k = split(docsof[tok], d, SUBSEP)
        for (i = 2; i <= k; i++) for (j = i + 1; j <= k; j++) { pair[d[i] SUBSEP d[j]]++; why[d[i] SUBSEP d[j]] = why[d[i] SUBSEP d[j]] " " tok }
      }
      for (p in pair) {
        if (pair[p] < 3) continue
        split(p, ab, SUBSEP)
        if ((ab[1], mine[ab[2]]) in links || (ab[2], mine[ab[1]]) in links) continue
        printf "%d\t%s\t%s\t%s\n", pair[p], ab[1], ab[2], why[p]
      }
    }' | LC_ALL=C sort -t"$(printf '\t')" -k1,1nr -k2,2 | head -${1:-20}
  ;;

batch)
  # Due units for parallel agent calls: each block is one subagent task (the unit and its refs).
  want=${1:-5}
  got=0
  while IFS= read -r line; do
    d=${line#* }; d=${d#* }
    case "$line" in new*|changed*) ;; *) continue ;; esac
    d=$(printf '%s' "$line" | sed 's/^[a-z]*  *//')
    echo "=== $d"
    echo "unit:"; "$0" unit "$d" | sed 's/^/  /'
    r=$("$0" refs "$d")
    [ -z "$r" ] || { echo "refs:"; echo "$r" | sed 's/^/  /'; }
    got=$((got + 1))
    [ "$got" -lt "$want" ] || break
  done < <("$0" status)
  ;;

accept)
  # Record DOC only when its findings verify: an unverifiable report means the unit was not
  # really read, and the doc stays due.
  doc=${1:?usage: audit.sh accept DOC FINDINGS}
  findings=${2:?usage: audit.sh accept DOC FINDINGS}
  if [ -s "$findings" ]; then
    "$0" verify "$findings" || { echo "not recorded: $doc stays due" >&2; exit 1; }
  fi
  "$0" record "$doc"
  ;;

verify)
  file=${1:?usage: audit.sh verify FILE}
  bad=0 n=0
  while IFS= read -r row; do
    [ -n "$row" ] || continue
    n=$((n + 1))
    loc=${row%% | *}
    quote=${row#* | }
    path=${loc%:*}
    line=${loc##*:}
    if [ ! -f "$path" ] || ! [[ "$line" =~ ^[0-9]+$ ]]; then
      echo "DROP  $row  (no such file or line)"
      bad=$((bad + 1))
      continue
    fi
    # Markdown emphasis and code marks are not content: a reader quotes the rendered words.
    norm() { tr -d '`*' | sed 's/—/-/g; s/…/.../g' | tr -s '[:space:]' ' '; }
    have=$(sed -n "${line}p" "$path" | norm)
    # A quote may elide with "...": each piece between must be on the line, in order.
    want=$(printf '%s' "$quote" | norm)
    ok=1 rest=$have
    while [ -n "$want" ]; do
      piece=${want%%...*}
      if [ "$piece" = "$want" ]; then want=; else want=${want#*...}; fi
      piece=$(printf '%s' "$piece" | sed 's/^ *//; s/ *$//')
      [ -n "$piece" ] || continue
      case "$rest" in
      *"$piece"*) rest=${rest#*"$piece"} ;;
      *) ok=0; break ;;
      esac
    done
    if [ "$ok" -ne 1 ]; then
      echo "DROP  $row  (line $line of $path says: $have)"
      bad=$((bad + 1))
    fi
  done <"$file"
  echo "$((n - bad)) of $n quotes verified"
  [ "$bad" -eq 0 ]
  ;;

record)
  [ "$#" -gt 0 ] || { echo "usage: audit.sh record DOC..." >&2; exit 2; }
  mkdir -p "$(dirname "$LEDGER")"
  today=$(date +%Y-%m-%d)
  for d in "$@"; do
    [ -f "$d" ] || { echo "no such doc: $d" >&2; exit 1; }
    printf '%s\t%s\t%s\n' "$d" "$(unit_hash "$d")" "$today" >>"$LEDGER"
  done
  echo "recorded $# doc(s)"
  ;;

*)
  echo "usage: audit.sh status|unit DOC|refs DOC|candidates [N]|batch [N]|accept DOC FILE|verify FILE|record DOC..." >&2
  exit 2
  ;;
esac
