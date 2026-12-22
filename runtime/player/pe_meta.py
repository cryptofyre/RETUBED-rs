"""Minimal ECMA-335 metadata reader for .NET assemblies (standard library only).

Reads what the player tools need from a managed DLL without .NET or Cecil:
  * the assembly name and version, the module MVID, the assembly references;
  * type definitions (namespace, name, enclosing type, base type);
  * methods carrying [UnityEngine.RuntimeInitializeOnLoadMethod], with their RuntimeInitializeLoadType;
  * custom attributes on the assembly (by attribute type name).

    from pe_meta import Assembly
    a = Assembly.load('Footlong.dll')
    a.name, a.version, a.references, a.runtime_initialize_methods()

    python pe_meta.py <dll> [...]        prints a summary of each file

Format: ECMA-335 6th edition, partition II, sections 22 (tables) and 24 (physical layout).
"""
import os, struct, sys

# table id -> (name, [column kinds]); kinds: 2/4 = fixed u16/u32, 1 = u8, 's' string heap, 'g' guid heap,
# 'b' blob heap, ('t', id) simple index into table id, ('c', name) coded index
CODED = {
    'TypeDefOrRef': (2, [0x02, 0x01, 0x1B]),
    'HasConstant': (2, [0x04, 0x08, 0x17]),
    'HasCustomAttribute': (5, [0x06, 0x04, 0x01, 0x02, 0x08, 0x09, 0x0A, 0x00, 0x0E, 0x17, 0x14, 0x11, 0x1A, 0x1B,
                               0x20, 0x23, 0x26, 0x27, 0x28, 0x2A, 0x2C, 0x2B]),
    'HasFieldMarshal': (1, [0x04, 0x08]),
    'HasDeclSecurity': (2, [0x02, 0x06, 0x20]),
    'MemberRefParent': (3, [0x02, 0x01, 0x1A, 0x06, 0x1B]),
    'HasSemantics': (1, [0x14, 0x17]),
    'MethodDefOrRef': (1, [0x06, 0x0A]),
    'MemberForwarded': (1, [0x04, 0x06]),
    'Implementation': (2, [0x26, 0x23, 0x27]),
    'CustomAttributeType': (3, [None, None, 0x06, 0x0A, None]),
    'ResolutionScope': (2, [0x00, 0x1A, 0x23, 0x01]),
    'TypeOrMethodDef': (1, [0x02, 0x06]),
}
T = lambda i: ('t', i)
C = lambda n: ('c', n)
SCHEMA = {
    0x00: ('Module', [2, 's', 'g', 'g', 'g']),
    0x01: ('TypeRef', [C('ResolutionScope'), 's', 's']),
    0x02: ('TypeDef', [4, 's', 's', C('TypeDefOrRef'), T(0x04), T(0x06)]),
    0x03: ('FieldPtr', [T(0x04)]),
    0x04: ('Field', [2, 's', 'b']),
    0x05: ('MethodPtr', [T(0x06)]),
    0x06: ('MethodDef', [4, 2, 2, 's', 'b', T(0x08)]),
    0x07: ('ParamPtr', [T(0x08)]),
    0x08: ('Param', [2, 2, 's']),
    0x09: ('InterfaceImpl', [T(0x02), C('TypeDefOrRef')]),
    0x0A: ('MemberRef', [C('MemberRefParent'), 's', 'b']),
    0x0B: ('Constant', [2, C('HasConstant'), 'b']),
    0x0C: ('CustomAttribute', [C('HasCustomAttribute'), C('CustomAttributeType'), 'b']),
    0x0D: ('FieldMarshal', [C('HasFieldMarshal'), 'b']),
    0x0E: ('DeclSecurity', [2, C('HasDeclSecurity'), 'b']),
    0x0F: ('ClassLayout', [2, 4, T(0x02)]),
    0x10: ('FieldLayout', [4, T(0x04)]),
    0x11: ('StandAloneSig', ['b']),
    0x12: ('EventMap', [T(0x02), T(0x14)]),
    0x13: ('EventPtr', [T(0x14)]),
    0x14: ('Event', [2, 's', C('TypeDefOrRef')]),
    0x15: ('PropertyMap', [T(0x02), T(0x17)]),
    0x16: ('PropertyPtr', [T(0x17)]),
    0x17: ('Property', [2, 's', 'b']),
    0x18: ('MethodSemantics', [2, T(0x06), C('HasSemantics')]),
    0x19: ('MethodImpl', [T(0x02), C('MethodDefOrRef'), C('MethodDefOrRef')]),
    0x1A: ('ModuleRef', ['s']),
    0x1B: ('TypeSpec', ['b']),
    0x1C: ('ImplMap', [2, C('MemberForwarded'), 's', T(0x1A)]),
    0x1D: ('FieldRVA', [4, T(0x04)]),
    0x1E: ('EncLog', [4, 4]),
    0x1F: ('EncMap', [4]),
    0x20: ('Assembly', [4, 2, 2, 2, 2, 4, 'b', 's', 's']),
    0x21: ('AssemblyProcessor', [4]),
    0x22: ('AssemblyOS', [4, 4, 4]),
    0x23: ('AssemblyRef', [2, 2, 2, 2, 4, 'b', 's', 's', 'b']),
    0x24: ('AssemblyRefProcessor', [4, T(0x23)]),
    0x25: ('AssemblyRefOS', [4, 4, 4, T(0x23)]),
    0x26: ('File', [4, 's', 'b']),
    0x27: ('ExportedType', [4, 4, 's', 's', C('Implementation')]),
    0x28: ('ManifestResource', [4, 4, 's', C('Implementation')]),
    0x29: ('NestedClass', [T(0x02), T(0x02)]),
    0x2A: ('GenericParam', [2, 2, C('TypeOrMethodDef'), 's']),
    0x2B: ('MethodSpec', [C('MethodDefOrRef'), 'b']),
    0x2C: ('GenericParamConstraint', [T(0x2A), C('TypeDefOrRef')]),
}
LOAD_TYPES = {0: 'AfterSceneLoad', 1: 'BeforeSceneLoad', 2: 'AfterAssembliesLoaded', 3: 'BeforeSplashScreen',
              4: 'SubsystemRegistration'}
RIOL = ('UnityEngine', 'RuntimeInitializeOnLoadMethodAttribute')


class NotManaged(Exception):
    pass


class Assembly:
    def __init__(self, data, path=None):
        self.path = path
        self.data = data
        self._parse()

    @classmethod
    def load(cls, path):
        with open(path, 'rb') as f:
            return cls(f.read(), path)

    # ---------- physical layout ----------
    def _parse(self):
        d = self.data
        if d[:2] != b'MZ': raise NotManaged('not a PE file')
        pe = struct.unpack_from('<I', d, 0x3C)[0]
        if d[pe:pe + 4] != b'PE\0\0': raise NotManaged('no PE signature')
        nsec = struct.unpack_from('<H', d, pe + 6)[0]
        optsize = struct.unpack_from('<H', d, pe + 20)[0]
        opt = pe + 24
        magic = struct.unpack_from('<H', d, opt)[0]
        dd = opt + (96 if magic == 0x10B else 112)
        nrva = struct.unpack_from('<I', d, dd - 4)[0]
        if nrva < 15: raise NotManaged('no CLI data directory')
        cli_rva, cli_size = struct.unpack_from('<II', d, dd + 14 * 8)
        if not cli_rva: raise NotManaged('no CLI header (native DLL)')
        self.sections = []
        s = opt + optsize
        for i in range(nsec):
            vsize, va, rawsize, rawptr = struct.unpack_from('<IIII', d, s + 40 * i + 8)
            self.sections.append((va, max(vsize, rawsize), rawptr))
        cli = self._off(cli_rva)
        md_rva, md_size = struct.unpack_from('<II', d, cli + 8)
        md = self._off(md_rva)
        if d[md:md + 4] != b'BSJB': raise NotManaged('bad metadata signature')
        vlen = struct.unpack_from('<I', d, md + 12)[0]
        p = md + 16 + vlen
        nstreams = struct.unpack_from('<H', d, p + 2)[0]; p += 4
        self.streams = {}
        for _ in range(nstreams):
            off, size = struct.unpack_from('<II', d, p); p += 8
            e = d.index(b'\0', p); name = d[p:e].decode('ascii'); p = (e + 4) & ~3
            self.streams[name] = (md + off, size)
        tilde = self.streams.get('#~') or self.streams.get('#-')
        t = tilde[0]
        heap = d[t + 6]
        self.str_w = 4 if heap & 1 else 2
        self.guid_w = 4 if heap & 2 else 2
        self.blob_w = 4 if heap & 4 else 2
        valid = struct.unpack_from('<Q', d, t + 8)[0]
        p = t + 24
        self.rows = {}
        for i in range(64):
            if valid >> i & 1:
                self.rows[i] = struct.unpack_from('<I', d, p)[0]; p += 4
        if heap & 0x40: p += 4   # extra data (uncompressed / ENC streams)
        self.tables = {}
        for tid in sorted(self.rows):
            if tid not in SCHEMA: raise NotManaged(f'unknown metadata table 0x{tid:02X}')
            cols = SCHEMA[tid][1]
            widths = [self._width(c) for c in cols]
            rs = sum(widths)
            self.tables[tid] = (p, rs, widths, cols)
            p += rs * self.rows[tid]

    def _off(self, rva):
        for va, size, raw in self.sections:
            if va <= rva < va + size: return rva - va + raw
        raise NotManaged(f'RVA 0x{rva:X} outside every section')

    def _width(self, c):
        if c in (1, 2, 4): return c
        if c == 's': return self.str_w
        if c == 'g': return self.guid_w
        if c == 'b': return self.blob_w
        kind, x = c
        if kind == 't': return 2 if self.rows.get(x, 0) < 0x10000 else 4
        bits, targets = CODED[x]
        m = max((self.rows.get(tt, 0) for tt in targets if tt is not None), default=0)
        return 2 if m < (1 << (16 - bits)) else 4

    # ---------- rows ----------
    def count(self, tid):
        return self.rows.get(tid, 0)

    def row(self, tid, i):
        """row i (1-based) as a list of raw column values (coded indexes stay coded)"""
        p, rs, widths, cols = self.tables[tid]
        q = p + rs * (i - 1); out = []
        for w in widths:
            out.append(struct.unpack_from('<H' if w == 2 else ('<I' if w == 4 else '<B'), self.data, q)[0]); q += w
        return out

    def string(self, i):
        o = self.streams['#Strings'][0] + i
        return self.data[o:self.data.index(b'\0', o)].decode('utf-8', 'replace')

    def blob(self, i):
        o = self.streams['#Blob'][0] + i
        n, k = self._cuint(o)
        return self.data[o + k:o + k + n]

    def guid(self, i):
        if not i: return None
        o = self.streams['#GUID'][0] + 16 * (i - 1)
        return self.data[o:o + 16]

    def _cuint(self, o):
        b = self.data[o]
        if b & 0x80 == 0: return b, 1
        if b & 0xC0 == 0x80: return ((b & 0x3F) << 8) | self.data[o + 1], 2
        return ((b & 0x1F) << 24) | (self.data[o + 1] << 16) | (self.data[o + 2] << 8) | self.data[o + 3], 4

    @staticmethod
    def decode(coded_name, v):
        bits, targets = CODED[coded_name]
        return targets[v & ((1 << bits) - 1)], v >> bits

    # ---------- what the tools use ----------
    @property
    def name(self):
        if not self.count(0x20): return None
        return self.string(self.row(0x20, 1)[7])

    @property
    def version(self):
        if not self.count(0x20): return None
        r = self.row(0x20, 1)
        return f'{r[1]}.{r[2]}.{r[3]}.{r[4]}'

    @property
    def mvid(self):
        g = self.guid(self.row(0x00, 1)[2])
        return g.hex() if g else None

    @property
    def references(self):
        out = []
        for i in range(1, self.count(0x23) + 1):
            r = self.row(0x23, i)
            out.append((self.string(r[6]), f'{r[0]}.{r[1]}.{r[2]}.{r[3]}'))
        return out

    def _enclosing(self):
        if not hasattr(self, '_enc'):
            self._enc = {}
            for i in range(1, self.count(0x29) + 1):
                n, e = self.row(0x29, i); self._enc[n] = e
        return self._enc

    def typedef_name(self, i):
        """(namespace, name) with nested types as Outer/Inner (the outermost type's namespace)"""
        r = self.row(0x02, i)
        ns, nm = self.string(r[2]), self.string(r[1])
        enc = self._enclosing()
        while i in enc:
            i = enc[i]; o = self.row(0x02, i)
            nm = self.string(o[1]) + '/' + nm; ns = self.string(o[2])
        return ns, nm

    def typeref_name(self, i):
        r = self.row(0x01, i)
        return self.string(r[2]), self.string(r[1])

    def types(self):
        return [self.typedef_name(i) for i in range(1, self.count(0x02) + 1)]

    def _method_owner(self):
        """MethodDef row -> TypeDef row (from the MethodList ranges)"""
        if not hasattr(self, '_mo'):
            n = self.count(0x02); nm = self.count(0x06); starts = [self.row(0x02, i)[5] for i in range(1, n + 1)]
            self._mo = {}
            for t in range(n):
                end = starts[t + 1] if t + 1 < n else nm + 1
                for m in range(starts[t], min(end, nm + 1)): self._mo[m] = t + 1
        return self._mo

    def _attr_type(self, coded):
        """(namespace, name) of a CustomAttribute's constructor type, and the constructor's signature blob"""
        tid, idx = self.decode('CustomAttributeType', coded)
        if tid == 0x06:   # MethodDef in this assembly
            owner = self._method_owner().get(idx)
            return (self.typedef_name(owner) if owner else ('', '?')), self.blob(self.row(0x06, idx)[4])
        if tid == 0x0A:
            cls, _, sig = self.row(0x0A, idx)
            ptid, pidx = self.decode('MemberRefParent', cls)
            if ptid == 0x01: return self.typeref_name(pidx), self.blob(sig)
            if ptid == 0x02: return self.typedef_name(pidx), self.blob(sig)
            return ('', '?'), self.blob(sig)
        return ('', '?'), b''

    def custom_attributes(self):
        """[(parent table id, parent row, (attr namespace, attr name), ctor signature, value blob)]"""
        out = []
        for i in range(1, self.count(0x0C) + 1):
            parent, typ, val = self.row(0x0C, i)
            ptid, pidx = self.decode('HasCustomAttribute', parent)
            at, sig = self._attr_type(typ)
            out.append((ptid, pidx, at, sig, self.blob(val)))
        return out

    def assembly_attributes(self, namespace, name):
        return [v for ptid, _, at, _, v in self.custom_attributes() if ptid == 0x20 and at == (namespace, name)]

    def runtime_initialize_methods(self):
        """[{nameSpace, className, methodName, loadTypes}] for every [RuntimeInitializeOnLoadMethod] method, in
        metadata order (nested classes as Outer/Inner)."""
        out = []
        owner = self._method_owner()
        for ptid, pidx, at, sig, val in self.custom_attributes():
            if ptid != 0x06 or at != RIOL: continue
            # ctor signature: HASTHIS, param count, ret, params; value: prolog 0x0001, fixed args, named-arg count
            nparams = sig[1] if len(sig) > 1 else 0
            if val[:2] != b'\x01\x00': raise ValueError(f'{self.path}: bad custom attribute prolog')
            load = struct.unpack_from('<i', val, 2)[0] if nparams == 1 else 0
            t = owner[pidx]
            ns, cls = self.typedef_name(t)
            out.append(dict(nameSpace=ns, className=cls, methodName=self.string(self.row(0x06, pidx)[3]), loadTypes=load))
        return out


def main():
    for p in sys.argv[1:]:
        try:
            a = Assembly.load(p)
        except NotManaged as e:
            print(f'{p}: {e}'); continue
        print(f'{os.path.basename(p)}: {a.name} {a.version} mvid {a.mvid}; {a.count(0x02)} types, {a.count(0x06)} methods')
        print('  references:', ', '.join(n for n, _ in a.references))
        for m in a.runtime_initialize_methods():
            print(f"  [RuntimeInitializeOnLoadMethod({LOAD_TYPES.get(m['loadTypes'], m['loadTypes'])})] "
                  f"{m['nameSpace']}.{m['className']}::{m['methodName']}".replace(' .', ' '))


if __name__ == '__main__':
    main()
