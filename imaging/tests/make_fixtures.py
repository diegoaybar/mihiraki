"""Writes the PNG test fixtures: every color type and bit depth, all five row
filters and Adam7 interlacing, plus the expected RGB (flattened onto white)
as decoded by Pillow. Run from this folder with `python3 make_fixtures.py`."""
import struct, zlib, io
from PIL import Image

W, H = 13, 11

def chunk(kind, body):
    return struct.pack('>I', len(body)) + kind + body + struct.pack('>I', zlib.crc32(kind + body) & 0xffffffff)

def paeth(a, b, c):
    p = a + b - c
    pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
    return a if pa <= pb and pa <= pc else (b if pb <= pc else c)

def filter_rows(rows, bpp):
    out, prev = b'', bytes(len(rows[0])) if rows else b''
    for y, row in enumerate(rows):
        f = y % 5
        line = bytearray()
        for x, v in enumerate(row):
            a = row[x - bpp] if x >= bpp else 0
            b = prev[x]
            c = prev[x - bpp] if x >= bpp else 0
            pred = [0, a, b, (a + b) // 2, paeth(a, b, c)][f]
            line.append((v - pred) & 0xff)
        out += bytes([f]) + bytes(line)
        prev = row
    return out

def pack(samples, depth):
    if depth == 8:
        return bytes(samples)
    if depth == 16:
        return b''.join(struct.pack('>H', s) for s in samples)
    out, acc, n = bytearray(), 0, 0
    for s in samples:
        acc = (acc << depth) | s; n += depth
        if n == 8:
            out.append(acc); acc = n = 0
    if n:
        out.append(acc << (8 - n))
    return bytes(out)

def pixel(x, y, channels, depth):
    top = (1 << depth) - 1
    return [((x * 7 + y * 5 + c * 3) * 37) % (top + 1) for c in range(channels)]

def write(name, color, depth, interlace=False, plte=None, trns=None):
    channels = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}[color]
    bpp = max(1, channels * depth // 8)
    def rows_for(xs, ys):
        rows = []
        for y in ys:
            samples = []
            for x in xs:
                p = pixel(x, y, channels, depth)
                if color == 3:
                    p = [p[0] % (len(plte) // 3)]
                samples += p
            rows.append(pack(samples, depth))
        return rows
    passes = [(0,0,8,8),(4,0,8,8),(0,4,4,8),(2,0,4,4),(0,2,2,4),(1,0,2,2),(0,1,1,2)] if interlace else [(0,0,1,1)]
    raw = b''
    for x0, y0, dx, dy in passes:
        xs, ys = list(range(x0, W, dx)), list(range(y0, H, dy))
        if xs and ys:
            raw += filter_rows(rows_for(xs, ys), bpp)
    data = b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', W, H, depth, color, 0, 0, int(interlace)))
    if plte:
        data += chunk(b'PLTE', bytes(plte))
    if trns is not None:
        data += chunk(b'tRNS', bytes(trns))
    data += chunk(b'IDAT', zlib.compress(raw, 9)) + chunk(b'IEND', b'')
    open(f'fixtures/{name}.png', 'wb').write(data)
    if color == 0 and depth == 16:
        # Pillow clips 16-bit gray to 255 instead of scaling, so build the
        # expected values (the high byte) directly.
        expected = bytes(v for y in range(H) for x in range(W) for v in [pixel(x, y, 1, 16)[0] >> 8] * 3)
        open(f'fixtures/{name}.rgb', 'wb').write(expected)
        return
    im = Image.open(io.BytesIO(data))
    rgba = im.convert('RGBA')
    flat = Image.new('RGBA', rgba.size, (255, 255, 255, 255))
    flat.alpha_composite(rgba)
    open(f'fixtures/{name}.rgb', 'wb').write(flat.convert('RGB').tobytes())

palette = [v for i in range(6) for v in ((i * 50) % 256, (i * 90 + 20) % 256, (i * 130 + 40) % 256)]
write('gray1', 0, 1)
write('gray2', 0, 2)
write('gray4', 0, 4)
write('gray8', 0, 8)
write('gray16', 0, 16)
write('gray8_key', 0, 8, trns=[0, 37])
write('rgb8', 2, 8)
write('rgb16', 2, 16)
write('palette4_alpha', 3, 4, plte=palette, trns=[255, 128, 0, 200])
write('palette8', 3, 8, plte=palette)
write('gray_alpha8', 4, 8)
write('rgba8', 6, 8)
write('rgba16', 6, 16)
write('rgb8_interlaced', 2, 8, interlace=True)
write('palette2_interlaced', 3, 2, interlace=True, plte=palette[:12])
