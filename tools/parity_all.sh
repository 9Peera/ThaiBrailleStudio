#!/bin/sh
# Measure every rule set against the old engine's corpora (lines exactly right).
# Usage: tools/parity_all.sh [path to tbs binary]
TBS=${1:-./target/release/tbs}
for p in th-g0:th-g0.utb=th/g0 th-g1:th-g1.utb=th/g1 th-g2:th-g2.ctb=sets/th-g2-ueb-g2 th-g2-ueb-g1:th-g2-ueb-g1.ctb=sets/th-g2-ueb-g1; do
  "$TBS" parity golden/corpus-${p%%:*}.jsonl.gz ${p#*:} --show 0
done
"$TBS" parity golden/corpus-big-th-g2.jsonl.gz th-g2-ueb-g1.ctb=sets/th-g2-ueb-g1 --show 0
"$TBS" parity golden/corpus-big-th-g1-ebae-g1.jsonl.gz th-g1-ebae-g1.ctb=sets/th-g1-ebae-g1 --show 0
for g in g0 g1 g2; do for e in ueb-g2 ebae-g1 ebae-g2 comp; do
  [ "$g-$e" = g2-ueb-g2 ] && continue
  f=golden/corpus-th-$g-$e.jsonl.gz; [ -f $f ] && "$TBS" parity $f th-$g-$e.ctb=sets/th-$g-$e --show 0
done; done
