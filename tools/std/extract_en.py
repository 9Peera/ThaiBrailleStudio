"""English grade 2 examples of the 2559 manual (chapter 4, V3.brf): grade 1 line (decoded to print) → grade 2 line."""
import sys, re, json, gzip
sys.path.insert(0, __file__.rsplit('/', 1)[0])
from parse_brf import paragraphs
from brf import brf2uni
P = paragraphs(sys.argv[1] if len(sys.argv) > 1 else '/mnt/user-data/uploads/4ecc00fe-V3.brf', ' ')
def ueb1(s):
    out, i, caps, word_caps, num = '', 0, False, False, False
    while i < len(s):
        c = s[i]
        if s.startswith(',,', i): word_caps = True; i += 2; continue
        if c == ',': caps = True; i += 1; continue
        if c == '#': num = True; i += 1; continue
        if c == ' ': word_caps = num = False; out += ' '; i += 1; continue
        if num and c in 'abcdefghij': out += '1234567890'['abcdefghij'.index(c)]; i += 1; continue
        if num and c == '4': out += '.'; i += 1; continue
        num = False
        m = {'4': '.', '1': ',', '2': ';', '3': ':', '6': '!', '0': '”', "'": "'", '-': '-'}
        if c == '8': out += '?' if (i + 1 == len(s) or s[i + 1] == ' ') else '“'; i += 1; continue
        if c in m: out += m[c]; i += 1; continue
        if c.isalpha(): out += c.upper() if (caps or word_caps) else c; caps = False; i += 1; continue
        return None
    return out
pairs = []
for i, p in enumerate(P[:-2]):
    if p in ('\\eoy9*]',) or p.startswith('_4 ') and i + 1 < len(P):
        a = P[i + 1] if p == '\\eoy9*]' else p[3:]
        b = P[i + 2] if p == '\\eoy9*]' else P[i + 1]
        t = ueb1(a)
        if t and re.search('[a-zA-Z]', t) and not b.startswith(('_4', '\\eoy', '#', ',august', ',one of')):
            pairs.append({'g1': a, 'text': t.replace('yongers', 'youngers').replace('“', '"').replace('”', '"'), 'g2': b})
with gzip.open('golden/std2559-en-examples.jsonl.gz', 'wt') as f:
    for x in pairs: f.write(json.dumps({'table': 'std2559-ueb-g2', 'text': x['text'], 'cells': brf2uni(x['g2'])}, ensure_ascii=False) + '\n')
for x in pairs: print(x['text'], '||', x['g2'])
