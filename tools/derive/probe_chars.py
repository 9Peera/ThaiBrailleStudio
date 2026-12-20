"""Record how version 0.3.0 translates every printable BMP character on its own.

Needs the liblouis build and tables that version 0.3.0 ships (paths below); writes
golden/chars-<table>.tsv. Only outputs are kept: code point, character, dots.
"""
import subprocess, sys, pathlib
LOU = '/home/claude/llinst'
TABLES = '/home/claude/brailletranslation/data/tables'
table = sys.argv[1] if len(sys.argv) > 1 else "th-g0.utb"
chars = [c for c in range(0x21, 0x3000) if not (0xD800 <= c < 0xE000) and not (0x0E00 <= c < 0x0E80)
         and not (0x2800 <= c < 0x2900) and chr(c).isprintable() and not chr(c).isspace()]
env = {'LD_LIBRARY_PATH': LOU + '/lib', 'LOUIS_TABLEPATH': TABLES}
out = subprocess.run([LOU + '/bin/lou_translate', '--forward', 'unicode.dis,' + table],
                     input='\n'.join(chr(c) for c in chars) + '\n', capture_output=True, text=True, env=env).stdout.split('\n')
def dots(s): return '-'.join(''.join(str(i + 1) for i in range(8) if (ord(c) - 0x2800) >> i & 1) or '0' for c in s)
root = pathlib.Path(__file__).resolve().parents[2]
with open(root / f'golden/chars-{table.split(".")[0]}.tsv', 'w', encoding='utf-8') as f:
    for c, o in zip(chars, out):
        d = dots(o)
        if not d.startswith('3-12567-1346'):          # not known: written as '\xNNNN'
            f.write(f'{c:04X}\t{chr(c)}\t{d}\n')
