#!/bin/sh
# Measure the rule sets: version 0.3.0 compatibility sets against the old engine's corpora,
# and the 2559 standard sets against the manual's examples (lines exactly right).
# Usage: tools/parity_all.sh [path to tbs binary]
TBS=${1:-./target/release/tbs}
for p in th-g0:th-g0.utb=th/g0 th-g1:th-g1.utb=th/g1 th-g2:th-g2.ctb=sets/v03-th-g2-ueb-g2 th-g2-ueb-g1:th-g2-ueb-g1.ctb=sets/v03-th-g2-ueb-g1; do
  "$TBS" parity golden/corpus-${p%%:*}.jsonl.gz ${p#*:} --show 0
done
"$TBS" parity golden/corpus-big-th-g2.jsonl.gz th-g2-ueb-g1.ctb=sets/v03-th-g2-ueb-g1 --show 0
"$TBS" parity golden/corpus-big-th-g1-ebae-g1.jsonl.gz th-g1-ebae-g1.ctb=sets/th-g1-ebae-g1 --show 0
for g in g0 g1 g2; do for e in ueb-g2 ebae-g1 ebae-g2 comp; do
  [ "$g-$e" = g2-ueb-g2 ] && continue
  v=; [ $g = g2 ] && v=v03-
  f=golden/corpus-th-$g-$e.jsonl.gz; [ -f $f ] && "$TBS" parity $f th-$g-$e.ctb=sets/${v}th-$g-$e --show 0
done; done
# the 2559 national standard (examples from the manual's braille edition)
"$TBS" parity golden/std2559-examples.jsonl.gz std2559-g1=th/g1 wbu-g1=th/g1 std2559-g2-rhyme=test/th-g2-std-rhyme --show 0
"$TBS" parity golden/std2559-en-examples.jsonl.gz std2559-ueb-g2=sets/th-g2-ueb-g2 --show 0
"$TBS" examples th/g2 | tail -1
"$TBS" parity golden/std2559-math.jsonl.gz std2559-nemeth=math/nemeth --show 0
