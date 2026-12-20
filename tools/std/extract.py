"""Extract the 2559 manual's grade 2 data from the braille edition (V2.brf):
example pairs (grade 1 line → grade 2 line) and the contraction tables. Writes golden/std2559-*.json."""
import sys, re, json
sys.path.insert(0, __file__.rsplit('/', 1)[0])
from parse_brf import paragraphs
from back import Back
from brf import brf2uni, uni2dots
b = Back()
P = paragraphs(sys.argv[1] if len(sys.argv) > 1 else '/mnt/user-data/uploads/e3390d51-V2.brf')
def thai(c): return b.line(brf2uni(c))
examples = []
for i, p in enumerate(P[:-2]):
    if p == '\\eoy9*]':
        examples.append({'g1': P[i + 1], 'g2': P[i + 2], 'text': thai(P[i + 1])})
rows, section, code = [], '', ''
for p in P:
    if re.match(r'^#[a-j]+4', p) or p.startswith('glc9m)29'):
        section = thai(p); code = p.split(' ')[0] if p.startswith('#') else 'phrase'
    if p.startswith('l ') and not p.startswith('l  rh>s'):
        cols = [c.strip() for c in re.split(r'(?<=\s)_(?=\s|$)', p[1:]) if c.strip()]
        rows.append({'code': code, 'section': section, 'cols': cols, 'thai': [thai(c) for c in cols]})
json.dump({'examples': examples, 'rows': rows}, open('golden/std2559-g2.json', 'w'), ensure_ascii=False, indent=1)
print(len(examples), 'examples', len(rows), 'rows')
