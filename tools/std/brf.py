"""North American ASCII braille (BRF) ↔ Unicode braille ↔ dot numbers."""
A = " A1B'K2L@CIF/MSP\"E3H9O6R^DJG>NTQ,*5<-U8V.%[$+X!&;:4\\0Z7(_?W]#Y)="
def brf2uni(s): return ''.join(chr(0x2800 + A.index(c.upper())) if c.upper() in A else c for c in s)
def uni2brf(s): return ''.join(A[ord(c) - 0x2800].lower() if 0x2800 <= ord(c) < 0x2840 else c for c in s)
def uni2dots(s): return '-'.join(''.join(str(b + 1) for b in range(6) if (ord(c) - 0x2800) >> b & 1) or '0' for c in s)
def dots2uni(d): return ''.join(chr(0x2800 + sum(1 << (int(x) - 1) for x in c if x != '0')) for c in d.split('-'))
