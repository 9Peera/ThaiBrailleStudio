"""Split a generated piece file in two: pieces of Thai letters only (good for every English code)
and pieces with other characters (marks, Latin, digits: right only for the code they were learnt
with). rules/<name>.toml keeps the first, rules/<name>-marks.toml gets the second.
  split_pieces.py <name>"""
import sys, re, pathlib, tomllib
root = pathlib.Path(__file__).resolve().parents[2]
name = sys.argv[1]
p = root / 'rules' / (name + '.toml')
text = p.read_text(encoding='utf-8')
head = text[:text.index('[[rule]]')] if '[[rule]]' in text else text
rules = tomllib.loads(text).get('rule', [])
def thai_only(m): return all('฀' <= c <= '๿' for c in m.replace('\\', ''))
def emit(rs):
    out = []
    for r in rs:
        out += ['[[rule]]', 'match = "' + r['match'].replace('\\', '\\\\').replace('"', '\\"') + '"', f'braille = "{r["braille"]}"']
        for k in ('before', 'after'):
            if k in r: out.append(f'{k} = "' + r[k].replace('\\', '\\\\').replace('"', '\\"') + '"')
        out.append('')
    return '\n'.join(out)
a = [r for r in rules if thai_only(r['match'])]; b = [r for r in rules if not thai_only(r['match'])]
p.write_text(head + emit(a), encoding='utf-8')
(root / 'rules' / (name + '-marks.toml')).write_text(head + emit(b), encoding='utf-8')
print(name, len(a), 'Thai pieces,', len(b), 'with other characters')
