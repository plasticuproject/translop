#!/usr/bin/env python3
"""Measure a PNG screenshot numerically (no viewing): size, palette,
horizontal color bands (panels), and text-pixel density per band."""
import sys, zlib  # noqa

def read_png(path):
    d = open(path, 'rb').read()
    assert d[:8] == b'\x89PNG\r\n\x1a\n', 'not a png'
    pos = 8
    idat = b''
    pal = []
    trns = b''
    ihdr = None
    while pos < len(d):
        ln = int.from_bytes(d[pos:pos+4], 'big')
        typ = d[pos+4:pos+8]
        data = d[pos+8:pos+8+ln]
        pos += 12 + ln
        if typ == b'IHDR':
            ihdr = dict(w=int.from_bytes(data[0:4],'big'), h=int.from_bytes(data[4:8],'big'),
                        bd=data[8], ct=data[9], comp=data[10], filt=data[11], il=data[12])
        elif typ == b'IDAT':
            idat += data
        elif typ == b'PLTE':
            pal = [(data[i], data[i+1], data[i+2]) for i in range(0, len(data), 3)]
        elif typ == b'tRNS':
            trns = data
        elif typ == b'IEND':
            break
    z = zlib.decompress(idat)
    w, h, bd, ct, il = ihdr['w'], ihdr['h'], ihdr['bd'], ihdr['ct'], ihdr['il']
    if bd != 8 or il != 0:
        print(f'UNSUPPORTED bitdepth={bd} interlace={il}')
        sys.exit(2)
    ch = {0:1, 2:3, 3:1, 4:2, 6:4}[ct]
    stride = w * ch
    rec = bytearray(stride)
    prior = bytearray(stride)
    px = bytearray(w*h*ch)
    off = 0
    def paeth(a, b, c):
        p = a + b - c
        pa, pb, pc = abs(p-a), abs(p-b), abs(p-c)
        if pa <= pb and pa <= pc: return a
        if pb <= pc: return b
        return c
    for y in range(h):
        f = z[off]; off += 1
        line = bytearray(z[off:off+stride]); off += stride
        if f == 1:
            for i in range(ch, stride):
                line[i] = (line[i] + line[i-ch]) & 0xFF
        elif f == 2:
            for i in range(stride):
                line[i] = (line[i] + prior[i]) & 0xFF
        elif f == 3:
            for i in range(stride):
                a = line[i-ch] if i >= ch else 0
                line[i] = (line[i] + ((a + prior[i]) >> 1)) & 0xFF
        elif f == 4:
            for i in range(stride):
                a = line[i-ch] if i >= ch else 0
                c = prior[i-ch] if i >= ch else 0
                line[i] = (line[i] + paeth(a, prior[i], c)) & 0xFF
        px[y*stride:(y+1)*stride] = line
        prior = line
    return w, h, ch, px, pal, ct

def get(p, x, y, ch, w):
    o = (y*w + x)*ch
    return p[o:o+ch]

def main(path):
    w, h, ch, px, pal, ct = read_png(path)
    print(f'dims={w}x{h} channels={ch} colortype={ct} palette={len(pal)}')
    def rgb(x, y):
        c = get(px, x, y, ch, w)
        if ct == 3:
            return pal[c[0]] if c[0] < len(pal) else (0,0,0)
        return (c[0], c[1], (c[2] if ch>2 else c[0]))
    # palette: quantized to 4 bits per channel
    from collections import Counter
    cnt = Counter()
    step = max(1, (w*h)//200000)
    n = 0
    for y in range(0, h, step):
        for x in range(0, w, step):
            cnt[rgb(x,y)] += 1
            n += 1
    print('top colors (r,g,b,count%):')
    for c, k in cnt.most_common(14):
        print(f'  {c[0]:3d},{c[1]:3d},{c[2]:3d}  {100*k/n:5.1f}%')
    # horizontal bands: rows whose near-uniform color (>=85% same quantized color)
    def q(c):
        return (c[0]>>3, c[1]>>3, c[2]>>3)
    bands = []
    cur = None
    for y in range(0, h, 4):
        c0 = Counter(q(rgb(x, y)) for x in range(0, w, 8))
        dom, k = c0.most_common(1)[0]
        uni = k / len(list(range(0, w, 8)))
        tag = dom if uni >= 0.8 else None
        if cur and cur[0] == tag:
            cur[2] = y
        else:
            if cur: bands.append(cur)
            cur = [tag, y, y]
    if cur: bands.append(cur)
    print('horizontal bands (color 5b/ch, y0..y1, height, dark-text-share):')
    for tag, y0, y1 in bands:
        if tag is None and y1 - y0 < 8:
            continue
        # sample band interior for dark and light pixel share
        dark = light = tot = 0
        for y in range(max(0,y0), min(h-1,y1+1), max(1,(y1-y0)//12 or 1)):
            for x in range(0, w, 6):
                r, g, b = rgb(x, y)
                lum = (r*3 + g*6 + b) // 10
                tot += 1
                if lum < 60: dark += 1
                elif lum > 185: light += 1
        print(f'  {str(tag):16s} y={y0:4d}..{y1:4d} h={y1-y0:4d} textpix={100*dark/tot:4.1f}% light={100*light/tot:4.1f}%')
    # dominant vertical structure inside chosen regions
    def vscan(name, y0, y1):
        if y1 - y0 < 12 or y1 > h:
            return
        cols = []
        cur = None
        for x in range(0, w, 4):
            c0 = Counter(q(rgb(x, y)) for y in range(y0, min(y1, h-1), 8))
            dom, k = c0.most_common(1)[0]
            uni = k / max(1, len(list(range(y0, min(y1, h-1), 8))))
            tag = dom if uni >= 0.75 else None
            if cur and cur[0] == tag:
                cur[2] = x
            else:
                if cur: cols.append(cur)
                cur = [tag, x, x]
        if cur: cols.append(cur)
        print(f'vertical bands inside {name} y={y0}..{y1} (5b-color, x0..x1, width):')
        for tag, x0, x1 in cols:
            if tag is None and x1 - x0 < 8:
                continue
            print(f'  {str(tag):16s} x={x0:4d}..{x1:4d} w={x1-x0:4d}')

    vscan('top-area', 60, 150)
    vscan('cream-band', 150, 440)
    vscan('bottom-half', 440, 672)

if __name__ == '__main__':
    main(sys.argv[1])
