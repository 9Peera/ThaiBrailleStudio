"""Like probe_chars.py, but each character between two letters ("ab?ab"), so that rules for
characters standing alone (EBAE puts ⠸ before a mark on its own) do not show. Writes
golden/chars-mid-<table>.tsv."""
import subprocess, sys, pathlib
LOU, TABLES = '/home/claude/llinst', '/home/claude/brailletranslation/data/tables'
table = sys.argv[1]
chars = [c for c in range(0x21, 0x3000) if not (0xD800 <= c < 0xE000) and not (0x0E00 <= c < 0x0E80)
         and not (0x2800 <= c < 0x2900) and chr(c).isprintable() and not chr(c).isspace() and chr(c) != '\\']
env = {'LD_LIBRARY_PATH': LOU + '/lib', 'LOUIS_TABLEPATH': TABLES}
out = subprocess.run([LOU + '/bin/lou_translate', '--forward', 'unicode.dis,' + table],
                     input=''.join(f'ab{chr(c)}ab\n' for c in chars), capture_output=True, text=True, env=env).stdout.split('\n')
def dots(s): return '-'.join(''.join(str(i + 1) for i in range(8) if (ord(c) - 0x2800) >> i & 1) or '0' for c in s)
root = pathlib.Path(__file__).resolve().parents[2]
with open(root / f'golden/chars-mid-{table.split(".")[0]}.tsv', 'w', encoding='utf-8') as f:
    for c, o in zip(chars, out):
        d = dots(o).split('-')
        if len(d) >= 5 and d[:2] == ['1', '12'] and d[-2:] == ['1', '12'] and '12567' not in d:
            f.write(f'{c:04X}\t{chr(c)}\t{"-".join(d[2:-2])}\n')
