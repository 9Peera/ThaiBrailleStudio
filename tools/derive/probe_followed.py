"""Version 0.3.0 contracts some syllables only when something follows them (ทาง alone stays
ทาง, but ทางมา / "ทาง " contract). This records every built syllable followed by a space,
translated by the old liblouis build: golden/thai-syllables-followed-<table>.tsv (text, dots
without the final space cell). Needs the paths in probe_chars.py."""
import gzip, json, subprocess, sys, pathlib
sys.path.insert(0, str(pathlib.Path(__file__).parent))
LOU, TABLES = "/home/claude/llinst", "/home/claude/brailletranslation/data/tables"   # as in probe_chars.py
root = pathlib.Path(__file__).resolve().parents[2]
table = sys.argv[1] if len(sys.argv) > 1 else 'th-g2.ctb'
set_ = sys.argv[2] if len(sys.argv) > 2 else 'thai-syllables'
texts = sorted({json.loads(l)['text'] for l in gzip.open(root / f'golden/{set_}.jsonl.gz', 'rt', encoding='utf-8')})
env = {'LD_LIBRARY_PATH': LOU + '/lib', 'LOUIS_TABLEPATH': TABLES}
out = subprocess.run([LOU + '/bin/lou_translate', '--forward', 'unicode.dis,' + table],
                     input=''.join(t + ' \n' for t in texts), capture_output=True, text=True, env=env).stdout.split('\n')
def dots(s): return '-'.join(''.join(str(i + 1) for i in range(8) if (ord(c) - 0x2800) >> i & 1) or '0' for c in s)
with open(root / f'golden/{set_}-followed-{table.split(".")[0]}.tsv', 'w', encoding='utf-8') as f:
    for t, o in zip(texts, out):
        d = dots(o.rstrip('\n'))
        d = d[:-2] if d.endswith('-0') else ('' if d == '0' else d)   # the space we added
        f.write(f'{t}\t{d}\n')
print(len(texts))
