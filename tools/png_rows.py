# Decode a PNG to raw rows (undo filters) and sample rows; pure python3+zlib.
import zlib, struct, sys

def load(path):
    d = open(path, 'rb').read(); pos = 8; idat = b''
    w = h = None; bpp = None
    while pos < len(d):
        ln, = struct.unpack('>I', d[pos:pos+4]); typ = d[pos+4:pos+8]
        if typ == b'IHDR':
            w, h, bd, ct = struct.unpack('>IIBB', d[pos+8:pos+18])
            bpp = {0: 1, 2: 3, 6: 4}[ct] * (bd // 8)
        elif typ == b'IDAT':
            idat += d[pos+8:pos+8+ln]
        pos += 12 + ln
    raw = zlib.decompress(idat)
    stride = w * bpp + 1
    rows = []
    prev = bytearray(w * bpp)
    for y in range(h):
        r = raw[y*stride:(y+1)*stride]
        f = r[0]; line = bytearray(r[1:])
        bpp_ = bpp
        if f == 1:
            for i in range(bpp_, len(line)):
                line[i] = (line[i] + line[i-bpp_]) & 0xFF
        elif f == 2:
            for i in range(len(line)):
                line[i] = (line[i] + prev[i]) & 0xFF
        elif f == 3:
            for i in range(len(line)):
                a = line[i-bpp_] if i >= bpp_ else 0
                line[i] = (line[i] + ((a + prev[i]) >> 1)) & 0xFF
        elif f == 4:
            for i in range(len(line)):
                a = line[i-bpp_] if i >= bpp_ else 0
                b = prev[i]
                c = prev[i-bpp_] if i >= bpp_ else 0
                pa = abs(b - c); pb = abs(a - c); pc = abs(a + b - 2*c)
                pred = b if (pa <= pb and pa <= pc) else (a if pb <= pc else c)
                line[i] = (line[i] + pred) & 0xFF
        rows.append(bytes(line))
        prev = line
    return w, h, bpp, rows

if __name__ == '__main__':
    path = sys.argv[1] if len(sys.argv) > 1 else 'shots/now.png'
    w, h, bpp, rows = load(path)
    print(f'dims={w}x{h} bpp={bpp}')
    ys = [int(a) for a in sys.argv[2:]] or list(range(0, h, 16))
    for y in ys:
        r = rows[y]
        mid = tuple(r[(w//2)*bpp:(w//2)*bpp+3])
        left = tuple(r[(w//5)*bpp:(w//5)*bpp+3])
        right = tuple(r[(4*w//5)*bpp:(4*w//5)*bpp+3])
        print(y, 'L', left, 'M', mid, 'R', right)
