"""The game's packed content container (.hdog) - reading only.

Layout (FEASIBILITY.md, "Container layout"; the recovered Footlong.Content.PackedFile.GetFileEntries):
  "HDOG\\0", then the entries back to back (the first is INFO: a gzip member holding the JSON catalog; then Unity
  bundles UABP / UABR and FMOD banks FMBK), then the manifest: per entry u32 offset, u32 length, 7-bit length-prefixed
  UTF-8 name, 4-byte FourCC; the file ends with u32 entry count, u32 manifest offset. Offsets are u32 (4 GiB per file).

This is the interface of _analysis/asset_spike/hdog.py (which the kit's content tools import as `hdog`), with the
container path taken from the environment (RECOMP_CONTAINER) instead of the developer machine's layout, so
convert_content.py can run the kit tools on any player's files: it installs this module as `hdog` before importing them.
"""
import os, json, struct, zlib

HDOG = os.environ.get('RECOMP_CONTAINER', '')


def catalog(path=None):
    path = path or HDOG
    with open(path, 'rb') as f:
        h = f.read(4 << 20)
    d = zlib.decompressobj(31); cat = d.decompress(h[5:])
    first = 5 + (len(h) - 5 - len(d.unused_data))
    return json.loads(cat), first


def read_bundle(off, size, path=None):
    with open(path or HDOG, 'rb') as f:
        f.seek(off); return f.read(size)


def manifest(path=None):
    path = path or HDOG
    with open(path, 'rb') as f:
        f.seek(-8, 2); count, moff = struct.unpack('<II', f.read(8))
        f.seek(moff); buf = f.read()
    out = []; p = 0
    for _ in range(count):
        off, ln = struct.unpack_from('<II', buf, p); p += 8
        n = 0; shift = 0
        while True:
            b = buf[p]; p += 1; n |= (b & 0x7F) << shift; shift += 7
            if not b & 0x80: break
        name = buf[p:p + n].decode('utf-8'); p += n
        cc = buf[p:p + 4].decode('latin1'); p += 4
        out.append(dict(name=name, off=off, size=ln, fourcc=cc))
    return out


def install(container):
    """make this module the `hdog` the kit tools import, reading `container`"""
    import sys
    global HDOG
    HDOG = os.path.abspath(container)
    os.environ['RECOMP_CONTAINER'] = HDOG          # inherited by worker processes (they re-import this module)
    sys.modules['hdog'] = sys.modules[__name__]
