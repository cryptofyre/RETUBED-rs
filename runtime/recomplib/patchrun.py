"""Run one port patch (port/patches/NNN_*.py) against the converter's work tree, without the Unity editor and without
touching port/src. Used by convert.py's patch stage, one process per patch (as apply_all.py does).

usage: python patchrun.py <patch.py>
Environment (set by convert.py):
  PORT_SRC, PORT_REPORTS, PORT_GAME_VERSION   read by port/patches/_lib.py and port/gamever.py as usual
  RECOMP_LIBIL2CPP, RECOMP_METADATA           the binaries unpacked from the player's APK (gamever.LIBIL2CPP / METADATA)
  RECOMP_REWIND_OUT                           the recovered tree's root (gamever.REWIND_OUT)
  RECOMP_UGATE=shim|real                      shim (default): compiler-guided patches compile with recomplib/ugate_shim;
                                              real: use _analysis/compile_gate/ugate.py (needs unity/PortT3)
                                              file:<path>: a modified copy of ugate.py run in its place (needs PortT3)
The compiler-guided patches check for unity/PortT3/Library/Bee before they run their compiler loop and skip
themselves without it; with the shim that check is answered "present" (the shim does not need the folder).
"""
import os
import runpy
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.normpath(os.path.join(HERE, '..')))


def main():
    patch = os.path.abspath(sys.argv[1])
    patches_dir = os.path.dirname(patch)
    port_dir = os.path.dirname(patches_dir)

    sys.path.insert(0, port_dir)
    import gamever
    for attr, env in (('LIBIL2CPP', 'RECOMP_LIBIL2CPP'), ('METADATA', 'RECOMP_METADATA'), ('REWIND_OUT', 'RECOMP_REWIND_OUT')):
        if os.environ.get(env):
            setattr(gamever, attr, os.environ[env])
    if os.environ.get('RECOMP_LIBIL2CPP'):
        gamever.GAME_BIN = os.path.dirname(os.environ['RECOMP_LIBIL2CPP'])

    mode = os.environ.get('RECOMP_UGATE', 'shim')
    if mode.startswith('file:'):
        # a modified copy of ugate.py (to test a proposed change without editing the shared file): its code runs as if
        # it were _analysis/compile_gate/ugate.py, so its paths (unity/PortT3, port/src, gamever) resolve as usual
        import types
        real = os.path.normpath(os.path.join(port_dir, '..', '_analysis', 'compile_gate', 'ugate.py'))
        mod = types.ModuleType('ugate')
        mod.__file__ = real
        sys.path.insert(0, os.path.dirname(real))
        exec(compile(open(mode[5:], encoding='utf-8').read(), real, 'exec'), mod.__dict__)
        sys.modules['ugate'] = mod
    elif mode == 'shim':
        from recomplib import ugate_shim
        sys.modules['ugate'] = ugate_shim
        bee = os.path.join('unity', 'PortT3', 'Library', 'Bee')
        real_isdir = os.path.isdir

        def isdir(p):
            try:
                if os.path.normpath(os.fspath(p)).endswith(bee):
                    return True
            except TypeError:
                pass
            return real_isdir(p)
        os.path.isdir = isdir

    sys.argv = [patch]
    sys.path.insert(0, patches_dir)
    runpy.run_path(patch, run_name='__main__')


if __name__ == '__main__':
    main()
