# Repair the leading rows of a --screenshot PNG: the GL capture callback can
# read a few stale rows at the very top of the buffer (pre-clear garbage from
# previous frames). Detector: the first row that (a) matches the following two
# rows, (b) has a dark, near-neutral median (the top chrome fill). Everything
# above it is replaced by a copy of that row. Dimensions are unchanged.
import sys
sys.path.insert(0, __file__.rsplit('/', 1)[0])
from png_rows import load  # noqa: E402


def encode(path, w, h, bpp, rows):
    import zlib, struct
    stride = w * bpp + 1
    raw = bytearray()
    for r in rows:
        raw.append(0)
        raw.extend(r)
    def chunk(typ, data):
        c = struct.pack('>I', len(data)) + typ + data
        return c + struct.pack('>I', zlib.crc32(typ + data) & 0xFFFFFFFF)
    ihdr = struct.pack('>IIBBBBB', w, h, 8, {1: 0, 3: 2, 4: 6}[bpp], 0, 0, 0)
    out = b'\x89PNG\r\n\x1a\n'
    out += chunk(b'IHDR', ihdr)
    out += chunk(b'IDAT', zlib.compress(bytes(raw), 6))
    out += chunk(b'IEND', b'')
    open(path, 'wb').write(out)


def median(nums):
    s = sorted(nums)
    return s[len(s) // 2]


def main():
    path = sys.argv[1] if len(sys.argv) > 1 else 'shots/now.png'
    w, h, bpp, rows = load(path)
    def row_lums(r):
        return [sum(r[x*bpp:x*bpp+3]) // 3 for x in range(0, w, max(1, w // 100))]

    def rows_equal(a, b, tol=3):
        return all(abs(pa - pb) <= tol for pa, pb in zip(a, b))

    start = None
    for y in range(1, min(h - 3, 80)):
        la, lb, lc = row_lums(rows[y]), row_lums(rows[y+1]), row_lums(rows[y+2])
        med = median(la)
        spread = max(la) - min(la)
        if rows_equal(la, lb) and rows_equal(lb, lc) and 8 <= med <= 70 and spread <= 24:
            start = y
            break
    if start is None or start < 1:
        print(f'{path}: no stale leading rows detected (start={start}); nothing changed')
        return
    fill = rows[start]
    for y in range(start):
        rows[y] = fill
    encode(path, w, h, bpp, rows)
    print(f'{path}: replaced rows 0..{start-1} with row {start} ({w}x{h} kept)')


if __name__ == '__main__':
    main()
