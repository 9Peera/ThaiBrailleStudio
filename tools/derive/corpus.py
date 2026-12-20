"""Make mixed Thai/English test lines and record how version 0.3.0 translates them.

Lines join random dictionary words (Thai runs without spaces, as Thai is written), English words,
numbers in common forms and punctuation, with a fixed seed. Each line is translated by the old
liblouis build (see probe_chars.py) with the given table. Writes golden/corpus-<table>.jsonl.gz
with {"text","cells","split"} — split "train" (for deriving rules) or "test" (only for measuring).
  corpus.py <table> [lines=40000] [seed] [thai share] [name]
"""
import gzip, json, random, subprocess, sys, pathlib
root = pathlib.Path(__file__).resolve().parents[2]
LOU, TABLES = '/home/claude/llinst', '/home/claude/brailletranslation/data/tables'
table = sys.argv[1]; N = int(sys.argv[2]) if len(sys.argv) > 2 else 40000
SEED = int(sys.argv[3]) if len(sys.argv) > 3 else 1515          # another seed gives another corpus
THAI = float(sys.argv[4]) if len(sys.argv) > 4 else 0.70        # share of Thai words
NAME = sys.argv[5] if len(sys.argv) > 5 else table.split('.')[0]
thai = sorted({json.loads(l)['text'] for l in gzip.open(root / 'golden/thai-words.jsonl.gz', 'rt', encoding='utf-8')})
thai = [w for w in thai if ' ' not in w]
eng = sorted({json.loads(l)['text'] for l in gzip.open(root / 'golden/english-words.jsonl.gz', 'rt', encoding='utf-8')})
eng = [w for w in eng if w.isalpha()]
r = random.Random(SEED)
def number():
    k = r.random()
    if k < .3: return str(r.randint(0, 99))
    if k < .45: return f'{r.randint(1, 999)},{r.randint(0, 999):03d}'
    if k < .6: return f'{r.randint(0, 99)}.{r.randint(0, 99)}'
    if k < .7: return f'{r.randint(1, 28)}/{r.randint(1, 12)}/{r.randint(2500, 2570)}'
    if k < .8: return f'{r.randint(0, 23)}:{r.randint(0, 59):02d}'
    if k < .9: return ''.join(chr(0x0E50 + int(d)) for d in str(r.randint(0, 9999)))
    return f'{r.randint(1, 100)}%'
def word():
    k = r.random()
    if k < THAI: return ''.join(r.choice(thai) for _ in range(r.choice([1, 1, 2, 2, 3, 4])))
    if k < THAI + (1 - THAI) / 2: return r.choice(eng)
    return number()
def line():
    out = []
    for i in range(r.randint(2, 7)):
        w = word()
        k = r.random()
        if k < .06: w = '(' + w + ')'
        elif k < .10: w = '"' + w + '"'
        if r.random() < .15: w += r.choice(list(',.:?!;') + ['...', ' -', ' ๆ'])
        out.append(w)
    return ' '.join(out)
lines = sorted({line() for _ in range(N)})
env = {'LD_LIBRARY_PATH': LOU + '/lib', 'LOUIS_TABLEPATH': TABLES}
o = subprocess.run([LOU + '/bin/lou_translate', '--forward', 'unicode.dis,' + table], input=''.join(l + '\n' for l in lines),
                   capture_output=True, text=True, env=env).stdout.split('\n')
with gzip.open(root / f'golden/corpus-{NAME}.jsonl.gz', 'wt', encoding='utf-8') as f:
    for i, (l, c) in enumerate(zip(lines, o)):
        f.write(json.dumps({'table': table, 'text': l, 'cells': c, 'split': 'test' if i % 5 == 0 else 'train'}, ensure_ascii=False) + '\n')
print(table, len(lines))
