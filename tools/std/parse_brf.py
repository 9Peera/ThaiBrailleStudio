"""Split a BRF volume of the 2559 manual into paragraphs (page headers, separators and form feeds removed).
A line starting with two spaces, or a table row, starts a new paragraph; other lines continue the previous one."""
import re
HEADER = re.compile(r'^#[a-j]+\s{3,}u39m5om')
def paragraphs(path, join=''):
    paras, cur = [], None
    for raw in open(path, encoding='latin1'):
        l = raw.rstrip('\r\n').lstrip('\f')
        if HEADER.match(l) or re.match(r'^-{10,}', l): continue
        if not l.strip():
            if cur is not None: paras.append(cur); cur = None
            continue
        if cur is None or l.startswith('  ') or re.match(r'^(l|p|v-|2)\s', l) or l.startswith(('pccc', 'v---')):
            if cur is not None: paras.append(cur)
            cur = l.strip()
        else:
            cur += join + l.strip()
    if cur is not None: paras.append(cur)
    return paras
