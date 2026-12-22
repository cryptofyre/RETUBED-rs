"""Persistent Python worker for running port/patches/NNN_*.py inside one process.

Preserves ugate_shim's in-memory file hash cache and thread pool across all
compiler-guided patches, and eliminates per-patch Python startup overhead.

Protocol (JSON lines):
  stdin  -> {"cmd": "run", "patch": "<abs path>"}
  stdout <- {"rc": <int>, "output": "<captured stdout+stderr>"}

  stdin  -> {"cmd": "shutdown"}
  stdout <- {"ok": true}
"""
import io
import json
import os
import runpy
import sys
import traceback
import types

HERE = os.path.dirname(os.path.abspath(__file__))
RECOMP = os.path.normpath(os.path.join(HERE, '..'))
ROOT = os.path.normpath(os.path.join(RECOMP, '..'))


def _setup_environment(port_dir, proto_stderr):
    if RECOMP not in sys.path:
        sys.path.insert(0, RECOMP)
    if port_dir not in sys.path:
        sys.path.insert(0, port_dir)

    import gamever
    for attr, env in (
        ('LIBIL2CPP', 'RECOMP_LIBIL2CPP'),
        ('METADATA', 'RECOMP_METADATA'),
        ('REWIND_OUT', 'RECOMP_REWIND_OUT'),
    ):
        val = os.environ.get(env)
        if val:
            setattr(gamever, attr, val)
    if os.environ.get('RECOMP_LIBIL2CPP'):
        gamever.GAME_BIN = os.path.dirname(os.environ['RECOMP_LIBIL2CPP'])

    mode = os.environ.get('RECOMP_UGATE', 'shim')
    shim_mod = None
    if mode.startswith('file:'):
        real = os.path.normpath(os.path.join(port_dir, '..', '_analysis', 'compile_gate', 'ugate.py'))
        mod = types.ModuleType('ugate')
        mod.__file__ = real
        cg_dir = os.path.dirname(real)
        if cg_dir not in sys.path:
            sys.path.insert(0, cg_dir)
        with open(mode[5:], encoding='utf-8') as f:
            exec(compile(f.read(), real, 'exec'), mod.__dict__)
        sys.modules['ugate'] = mod
    elif mode == 'shim':
        from recomplib import ugate_shim
        shim_mod = ugate_shim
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
    return shim_mod


def _drain_ahead(shim_mod):
    if shim_mod is None:
        return
    ahead = getattr(shim_mod, '_ahead', None)
    if not ahead:
        return
    for fut in list(ahead.values()):
        try:
            fut.exception()
        except Exception:
            pass
    ahead.clear()


def _shutdown_pool(shim_mod):
    if shim_mod is None:
        return
    _drain_ahead(shim_mod)
    pool = getattr(shim_mod, '_pool', None)
    if pool is not None:
        try:
            pool.shutdown(wait=True)
        except Exception:
            pass
        shim_mod._pool = None


def main():
    # Dedicate original stdout fd strictly to JSON-line protocol framing.
    proto_fd = os.dup(1)
    proto_out = os.fdopen(proto_fd, 'w', encoding='utf-8', buffering=1, newline='\n')
    try:
        os.dup2(2, 1)
    except OSError:
        pass

    port_dir = os.environ.get('PORT_DIR') or os.path.join(ROOT, 'port')
    if len(sys.argv) > 1 and sys.argv[1]:
        port_dir = os.path.abspath(sys.argv[1])

    shim_mod = _setup_environment(port_dir, sys.stderr)
    base_sys_path = list(sys.path)

    for raw in sys.stdin:
        line = raw.strip()
        if not line:
            continue
        try:
            req = json.loads(line)
        except ValueError as e:
            proto_out.write(json.dumps({'rc': 1, 'output': f'patch_worker: bad JSON: {e}\n'}) + '\n')
            proto_out.flush()
            continue

        cmd = req.get('cmd')
        if cmd == 'shutdown':
            _shutdown_pool(shim_mod)
            proto_out.write(json.dumps({'ok': True}) + '\n')
            proto_out.flush()
            return 0

        if cmd != 'run':
            proto_out.write(json.dumps({'rc': 1, 'output': f'patch_worker: unknown cmd {cmd!r}\n'}) + '\n')
            proto_out.flush()
            continue

        patch = os.path.abspath(req['patch'])
        patches_dir = os.path.dirname(patch)
        buf = io.StringIO()
        old_stdout, old_stderr, old_argv = sys.stdout, sys.stderr, sys.argv
        rc = 0
        try:
            sys.stdout = buf
            sys.stderr = buf
            sys.argv = [patch]
            sys.path[:] = list(base_sys_path)
            if patches_dir not in sys.path:
                sys.path.insert(0, patches_dir)
            runpy.run_path(patch, run_name='__main__')
        except SystemExit as e:
            code = e.code
            if code is None:
                rc = 0
            elif isinstance(code, int):
                rc = code
            else:
                buf.write(str(code) + '\n')
                rc = 1
        except BaseException:
            traceback.print_exc(file=buf)
            rc = 1
        finally:
            sys.stdout = old_stdout
            sys.stderr = old_stderr
            sys.argv = old_argv
            sys.path[:] = list(base_sys_path)
            _drain_ahead(shim_mod)

        proto_out.write(json.dumps({'rc': rc, 'output': buf.getvalue()}) + '\n')
        proto_out.flush()

    _shutdown_pool(shim_mod)
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
