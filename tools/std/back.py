"""Grade 1 Thai braille → print, by segmenting the cells into known words (golden lexicon) and characters.
Used to read the braille edition of the 2559 manual (V1–V4 BRF) back into print. Analysis tool only."""
import gzip, json, sys, functools
sys.path.insert(0, __file__.rsplit('/', 1)[0])
from brf import brf2uni, uni2brf

def load(table='th-g1.utb'):
    lex = {}
    for f in ['golden/thai-words.jsonl.gz', 'golden/thai-syllables.jsonl.gz', 'golden/symbols.jsonl.gz']:
        for l in gzip.open(f, 'rt'):
            d = json.loads(l)
            if d['table'] == table and d['cells'] and ' ' not in d['text']:
                lex.setdefault(d['cells'], d['text'])
    return lex

class Back:
    def __init__(self, table='th-g1.utb'):
        self.lex = load(table)
        self.maxlen = max(map(len, self.lex))
    def word(self, cells):
        n = len(cells)
        best = [None] * (n + 1); best[0] = (0, '')
        for i in range(n):
            if best[i] is None: continue
            for j in range(i + 1, min(n, i + self.maxlen) + 1):
                t = self.lex.get(cells[i:j])
                if t is None: continue
                cost = best[i][0] + 1
                if best[j] is None or cost < best[j][0]: best[j] = (cost, best[i][1] + t)
        return best[n][1] if best[n] else None
    def line(self, cells):
        return ' '.join(self.word(w) or ('[' + uni2brf(w) + ']') for w in cells.split('⠀'))

if __name__ == '__main__':
    b = Back()
    for l in sys.stdin:
        print(b.line(brf2uni(l.rstrip('\n'))))
