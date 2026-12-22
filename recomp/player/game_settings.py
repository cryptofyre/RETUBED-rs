"""The game's project settings that the PC player must have, taken from the player's own APK and written into an
assembled player's globalgamemanagers (settings path (b); path (a) bakes the same values into the empty player at build).

    python game_settings.py read  <apk>                          print what the APK has (layer names, physics, time, version)
    python game_settings.py apply <apk> <player *_Data dir>      patch <dir>/globalgamemanagers in place (keeps a .orig copy)
    python game_settings.py check <apk> <player *_Data dir>      exit 0 when the player already has the APK's values
    python game_settings.py neutral <player *_Data dir>          write Unity's defaults (test helper: a "neutral" player)

What is set - exactly the fields the kit's GameSettingsImport sets in the editor (Assets/PortTest/Editor), plus the
version string:
  TagManager      layers (the game's 22 user layer names; content stores layer numbers, the code asks by name), tags
  PhysicsManager  m_Gravity, m_LayerCollisionMatrix, m_BounceThreshold, m_SleepThreshold, m_DefaultContactOffset,
                  m_DefaultSolverIterations, m_DefaultSolverVelocityIterations, m_QueriesHitTriggers, m_QueriesHitBackfaces,
                  m_AutoSyncTransforms, m_ReuseCollisionCallbacks, m_DefaultMaxDepenetrationVelocity, m_DefaultMaxAngularSpeed
  TimeManager     Fixed Timestep (1/72 s), Maximum Allowed Timestep
  NavMeshProjectSettings  the agent types (agentRadius 0.4, agentHeight 1.7, agentClimb 0.55 for the game's Humanoid,
                  not Unity's 0.5 / 2.0 / 0.75) and the area table. The game builds its Facility nav mesh at run time
                  (GridLevelGenerator: NavMeshSurface.BuildNavMesh for agent type 0), and the build takes the agent's
                  dimensions from these settings: with Unity's defaults the PC nav mesh was eroded 0.5 m instead of
                  0.4 m and needed 2.0 m of headroom instead of 1.7 m, so passages the game's own nav mesh has were cut
                  (FLevel_Bunker4_Habs: hall patrols stopped at the break, port/REPAIRS.md #566). Not set by path (a)'s
                  GameSettingsImport (the RecompEmpty project's ProjectSettings/NavMeshAreas.asset keeps Unity's).
  PlayerSettings  bundleVersion (Application.version: shown in the main menu, wrist menu and VendOS). PlayerSettings has
                  no readable type tree for UnityPy, so the string is replaced in place: the empty player is built with a
                  placeholder of the same padded length (RecompEmptyPlayer: RECOMP_VERSION_PLACEHOLDER, default 000000000).
  QualitySettings the texture mipmap limit group RecompWorld (not from the APK: PC only). The Texture Quality setting
                  (PortTest.RecompGraphics) moves this group's offset; only world textures that recomp/player/mipgroups.py
                  tags in the content are in it. Added to m_TextureMipmapLimitGroupNames with an entry {limitBiasMode 0
                  (OffsetGlobalLimit), limitBias 0} in every quality level's textureMipmapLimitSettings (the entries
                  follow the names by index), so the picture is the build's until the setting moves it. Path (a) gets
                  the same group from the kit's RenderParity (TextureMipmapLimitGroups.CreateGroup, editor-only).
How: UnityPy (no type trees in a player: its own 6000.3.3f1 trees; checked to re-save these three objects byte for byte),
only those objects re-serialized, every other object kept as its bytes; the result is read back and compared.
Not covered: URP asset / renderer / quality values (MonoBehaviours without type trees; they also decide shader variant
stripping at build time) - those stay in the empty player in both paths.
"""
import io, os, sys, json, shutil, struct, zipfile
import UnityPy
UnityPy.config.FALLBACK_UNITY_VERSION = '6000.3.3f1'

PHYSICS = ['m_Gravity', 'm_LayerCollisionMatrix', 'm_BounceThreshold', 'm_SleepThreshold', 'm_DefaultContactOffset',
           'm_DefaultSolverIterations', 'm_DefaultSolverVelocityIterations', 'm_QueriesHitTriggers', 'm_QueriesHitBackfaces',
           'm_AutoSyncTransforms', 'm_ReuseCollisionCallbacks', 'm_DefaultMaxDepenetrationVelocity', 'm_DefaultMaxAngularSpeed']
TIME = ['Fixed Timestep', 'Maximum Allowed Timestep']
TAGS = ['layers', 'tags']
NAVMESH = ['areas', 'm_LastAgentTypeID', 'm_Settings', 'm_SettingNames']
BUILTIN_LAYERS = {0: 'Default', 1: 'TransparentFX', 2: 'Ignore Raycast', 4: 'Water', 5: 'UI'}
# Unity's defaults (a new 6000.3 project), for `neutral`
NEUTRAL = {
    'TagManager': {'layers': [BUILTIN_LAYERS.get(i, '') for i in range(32)], 'tags': []},
    'PhysicsManager': {'m_Gravity': {'x': 0.0, 'y': -9.81, 'z': 0.0}, 'm_LayerCollisionMatrix': [0xFFFFFFFF] * 32,
                       'm_BounceThreshold': 2.0, 'm_SleepThreshold': 0.005, 'm_DefaultContactOffset': 0.01,
                       'm_DefaultSolverIterations': 6, 'm_DefaultSolverVelocityIterations': 1, 'm_QueriesHitTriggers': True,
                       'm_QueriesHitBackfaces': False, 'm_AutoSyncTransforms': False, 'm_ReuseCollisionCallbacks': True,
                       'm_DefaultMaxDepenetrationVelocity': 10.0, 'm_DefaultMaxAngularSpeed': 50.0},
    'TimeManager': {'Fixed Timestep': {'m_Count': 2822400, 'm_Rate': {'m_Denominator': 1, 'm_Numerator': 141120000}},
                    'Maximum Allowed Timestep': 0.3333333},
    'NavMeshProjectSettings': {
        'areas': [{'name': 'Walkable', 'cost': 1.0}, {'name': 'Not Walkable', 'cost': 1.0}, {'name': 'Jump', 'cost': 2.0}]
                 + [{'name': '', 'cost': 1.0}] * 29,
        'm_LastAgentTypeID': -887442657,
        'm_Settings': [{'agentTypeID': 0, 'agentRadius': 0.5, 'agentHeight': 2.0, 'agentSlope': 45.0, 'agentClimb': 0.75,
                        'ledgeDropHeight': 0.0, 'maxJumpAcrossDistance': 0.0, 'minRegionArea': 2.0, 'manualCellSize': 0,
                        'cellSize': 0.1666666716337204, 'manualTileSize': 0, 'tileSize': 256, 'buildHeightMesh': 0,
                        'maxJobWorkers': 0, 'preserveTilesOutsideBounds': 0, 'debug': {'m_Flags': 0}}],
        'm_SettingNames': ['Humanoid']},
}
PLACEHOLDER = os.environ.get('RECOMP_VERSION_PLACEHOLDER', '000000000')
FIELDS = {'TagManager': TAGS, 'PhysicsManager': PHYSICS, 'TimeManager': TIME, 'NavMeshProjectSettings': NAVMESH}
TEXTURE_GROUPS = ('RecompWorld',)     # QualitySettings: PortTest.RecompGraphics.GroupName


def ensure_texture_groups(q, groups=TEXTURE_GROUPS):
    """QualitySettings (a type tree dict): every name of groups in m_TextureMipmapLimitGroupNames, and every quality
    level's textureMipmapLimitSettings as long as the names, new entries {limitBiasMode 0, limitBias 0} (the offset 0:
    the build's picture). Returns True when it changed anything. Existing groups and entries are kept as they are."""
    names = q.setdefault('m_TextureMipmapLimitGroupNames', [])
    changed = False
    for g in groups:
        if g not in names:
            names.append(g); changed = True
    for level in q.get('m_QualitySettings', []):
        lst = level.setdefault('textureMipmapLimitSettings', [])
        while len(lst) < len(names):
            lst.append({'limitBiasMode': 0, 'limitBias': 0}); changed = True
    return changed


def texture_groups(q):
    """{group: [(limitBiasMode, limitBias) per quality level]} of a QualitySettings dict"""
    names = q.get('m_TextureMipmapLimitGroupNames', [])
    out = {}
    for i, n in enumerate(names):
        out[n] = [(lv.get('textureMipmapLimitSettings', [])[i].get('limitBiasMode'), lv.get('textureMipmapLimitSettings', [])[i].get('limitBias'))
                  if i < len(lv.get('textureMipmapLimitSettings', [])) else None for lv in q.get('m_QualitySettings', [])]
    return out


def ensure_pc_solver(phys):
    """Upgrade PhysicsManager solver type from PGS (0) to Temporal Gauss-Seidel (1) for PC stability.
    Returns True if modified."""
    if 'm_SolverType' in phys and phys['m_SolverType'] != 1:
        phys['m_SolverType'] = 1
        return True
    return False


def _pstr(s):
    b = s.encode('utf-8')
    return struct.pack('<I', len(b)) + b


def read_apk(apk):
    """{class: {field: value}} + 'bundleVersion' from the APK's (or an unpacked APK folder's) data.unity3d"""
    rel = 'assets/bin/Data/data.unity3d'
    data = open(os.path.join(apk, *rel.split('/')), 'rb').read() if os.path.isdir(apk) else zipfile.ZipFile(apk).read(rel)
    env = UnityPy.load(io.BytesIO(data))
    ggm = next(iter(env.files.values())).files['globalgamemanagers']
    out = {}
    for o in ggm.objects.values():
        t = o.type.name
        if t in FIELDS:
            d = o.read_typetree()
            out[t] = {k: d[k] for k in FIELDS[t]}
        elif t == 'PlayerSettings':
            out['bundleVersion'] = o.read_typetree(check_read=False)['bundleVersion']
    missing = [t for t in FIELDS if t not in out]
    if missing or 'bundleVersion' not in out: sys.exit(f'APK globalgamemanagers: {missing or "PlayerSettings"} not found')
    return out


def _load(data_dir):
    p = os.path.join(data_dir, 'globalgamemanagers')
    raw = open(p, 'rb').read()
    env = UnityPy.load(raw)
    return p, raw, env, next(iter(env.files.values()))


def current(data_dir):
    _, raw, _, sf = _load(data_dir)
    out = {}
    for o in sf.objects.values():
        if o.type.name in FIELDS:
            d = o.read_typetree(); out[o.type.name] = {k: d[k] for k in FIELDS[o.type.name]}
        elif o.type.name == 'PlayerSettings':
            out['bundleVersion'] = o.read_typetree(check_read=False).get('bundleVersion')
        elif o.type.name == 'QualitySettings':
            out['textureGroups'] = texture_groups(o.read_typetree())
    return out


def apply(data_dir, values, keep_orig=True, texture_groups=TEXTURE_GROUPS, pc_solver=False):
    p, raw, env, sf = _load(data_dir)
    before = {pid: o.get_raw_data() for pid, o in sf.objects.items()}
    changed = []
    for o in sf.objects.values():
        t = o.type.name
        if t in FIELDS and t in values:
            d = o.read_typetree()
            if o.get_raw_data() != before[o.path_id]: sys.exit('read changed the object')
            for k, v in values[t].items():
                if k not in d: sys.exit(f'{t}.{k} not in this player\'s {t}')
                d[k] = v
            if t == 'PhysicsManager' and pc_solver:
                ensure_pc_solver(d)
            o.save_typetree(d); changed.append(t)
        elif t == 'QualitySettings' and texture_groups:
            d = o.read_typetree()
            if o.get_raw_data() != before[o.path_id]: sys.exit('read changed the object')
            if ensure_texture_groups(d, texture_groups):
                o.save_typetree(d); changed.append(t)
        elif t == 'PlayerSettings' and values.get('bundleVersion'):
            r = o.get_raw_data()
            new = values['bundleVersion']
            cur = o.read_typetree(check_read=False).get('bundleVersion')
            if cur == new: continue
            old_b, new_b = _pstr(cur), _pstr(new)
            pad = lambda n: (n + 3) & ~3
            if r.count(old_b) != 1: sys.exit(f'PlayerSettings: version string {cur!r} not found exactly once')
            if pad(len(old_b)) != pad(len(new_b)):
                sys.exit(f'PlayerSettings: version {new!r} does not fit the placeholder {cur!r} (build the empty player with '
                         f'RECOMP_VERSION_PLACEHOLDER of {len(new)} characters)')
            i = r.index(old_b)
            r2 = r[:i] + new_b + b'\0' * (pad(len(new_b)) - len(new_b)) + r[i + pad(len(old_b)):]
            o.set_raw_data(r2); changed.append(t)
    if not changed: return []
    # the new bytes of the changed objects (UnityPy's serializer), then our own layout of the file: Unity's header and
    # object table with only sizes / offsets updated, objects in their order at Unity's 16-byte alignment
    env2 = UnityPy.load(sf.save()); sf2 = next(iter(env2.files.values()))
    new_raw = {pid: o.get_raw_data() for pid, o in sf2.objects.items()}
    for pid, o in sf2.objects.items():
        if o.type.name not in changed and new_raw[pid] != before[pid]: sys.exit(f'object {pid} ({o.type.name}) changed - not written')
    out = relayout(raw, sf, new_raw)
    # read back: the set fields have the values (as float32 / int as stored), every other object byte-identical
    env3 = UnityPy.load(out); sf3 = next(iter(env3.files.values()))
    for pid, o in sf3.objects.items():
        if o.get_raw_data() != new_raw[pid]: sys.exit(f'object {pid}: relayout read back differs - not written')
    if keep_orig and not os.path.exists(p + '.orig'): shutil.copy2(p, p + '.orig')
    open(p, 'wb').write(out)
    return changed


def relayout(raw, sf, new_raw):
    """Unity SerializedFile v22: big-endian header (metadataSize u32 @20, fileSize u64 @24, dataOffset u64 @32), object
    table entries (pathID i64, byteStart i64 relative to dataOffset, byteSize u32, typeID u32), objects aligned to 16."""
    if struct.unpack('>I', raw[8:12])[0] != 22: sys.exit('globalgamemanagers: only SerializedFile version 22 is supported')
    data_off = struct.unpack('>Q', raw[32:40])[0]
    meta = bytearray(raw[:data_off])
    objs = sorted(sf.objects.values(), key=lambda o: o.byte_start)
    body = bytearray(); pos = 0
    for o in objs:
        old = struct.pack('<qqII', o.path_id, o.byte_start - data_off, o.byte_size, o.type_id)
        if meta.count(old) != 1: sys.exit(f'object table entry of {o.path_id} not found exactly once')
        pos = (pos + 15) & ~15
        body += b'\0' * (pos - len(body))
        data = new_raw[o.path_id]
        i = meta.index(old)
        meta[i:i + len(old)] = struct.pack('<qqII', o.path_id, pos, len(data), o.type_id)
        body += data; pos += len(data)
    out = bytes(meta) + bytes(body)
    out = out[:24] + struct.pack('>Q', len(out)) + out[32:]
    return out


def main():
    if len(sys.argv) < 3: sys.exit(__doc__)
    cmd = sys.argv[1]
    if cmd == 'read':
        v = read_apk(sys.argv[2])
        print('layers:', [(i, n) for i, n in enumerate(v['TagManager']['layers']) if n])
        print('physics:', {k: v['PhysicsManager'][k] for k in PHYSICS if k != 'm_LayerCollisionMatrix'})
        print('time:', v['TimeManager'], 'version:', v['bundleVersion'])
        print('nav mesh agents:', [(a['agentTypeID'], v['NavMeshProjectSettings']['m_SettingNames'][i] if i < len(v['NavMeshProjectSettings']['m_SettingNames']) else '?',
                                    {k: a[k] for k in ('agentRadius', 'agentHeight', 'agentSlope', 'agentClimb')})
                                   for i, a in enumerate(v['NavMeshProjectSettings']['m_Settings'])])
    elif cmd == 'apply':
        print('changed:', apply(sys.argv[3], read_apk(sys.argv[2])) or 'nothing (already the APK\'s values)')
    elif cmd == 'check':
        want, got = read_apk(sys.argv[2]), current(sys.argv[3])
        diff = [k for k in want if want[k] != got.get(k)]
        diff += [f'QualitySettings group {g}' for g in TEXTURE_GROUPS if g not in got.get('textureGroups', {})]
        print('player has the APK\'s settings' if not diff else f'differs: {diff}'); sys.exit(1 if diff else 0)
    elif cmd == 'neutral':
        print('changed:', apply(sys.argv[2], dict(NEUTRAL, bundleVersion=PLACEHOLDER), texture_groups=(), pc_solver=False))
    else:
        sys.exit(__doc__)


if __name__ == '__main__':
    main()
