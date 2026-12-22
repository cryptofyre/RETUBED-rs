"""Run a child process and measure it: wall time, peak memory (Windows: peak private bytes and peak working set),
with a watchdog that kills the child when the machine's free physical memory drops below a floor (on a PC with less
than 16 GB: when what Windows can still hand out, page file included, does; see watch_rule).

Standard library only (ctypes on Windows; on other systems only the wall time is measured).
"""
import ctypes
import os
import subprocess
import sys
import threading
import time

_WIN = sys.platform == 'win32'

if _WIN:
    from ctypes import wintypes

    class _PMC(ctypes.Structure):   # PROCESS_MEMORY_COUNTERS_EX
        _fields_ = [('cb', wintypes.DWORD), ('PageFaultCount', wintypes.DWORD),
                    ('PeakWorkingSetSize', ctypes.c_size_t), ('WorkingSetSize', ctypes.c_size_t),
                    ('QuotaPeakPagedPoolUsage', ctypes.c_size_t), ('QuotaPagedPoolUsage', ctypes.c_size_t),
                    ('QuotaPeakNonPagedPoolUsage', ctypes.c_size_t), ('QuotaNonPagedPoolUsage', ctypes.c_size_t),
                    ('PagefileUsage', ctypes.c_size_t), ('PeakPagefileUsage', ctypes.c_size_t),
                    ('PrivateUsage', ctypes.c_size_t)]

    class _MEMSTAT(ctypes.Structure):   # MEMORYSTATUSEX
        _fields_ = [('dwLength', wintypes.DWORD), ('dwMemoryLoad', wintypes.DWORD),
                    ('ullTotalPhys', ctypes.c_ulonglong), ('ullAvailPhys', ctypes.c_ulonglong),
                    ('ullTotalPageFile', ctypes.c_ulonglong), ('ullAvailPageFile', ctypes.c_ulonglong),
                    ('ullTotalVirtual', ctypes.c_ulonglong), ('ullAvailVirtual', ctypes.c_ulonglong),
                    ('ullAvailExtendedVirtual', ctypes.c_ulonglong)]

    _psapi = ctypes.WinDLL('psapi')
    _k32 = ctypes.WinDLL('kernel32')
    _psapi.GetProcessMemoryInfo.argtypes = [wintypes.HANDLE, ctypes.POINTER(_PMC), wintypes.DWORD]
    _k32.GlobalMemoryStatusEx.argtypes = [ctypes.POINTER(_MEMSTAT)]
    try:
        _k32.GetPhysicallyInstalledSystemMemory.argtypes = [ctypes.POINTER(ctypes.c_ulonglong)]
        _k32.GetPhysicallyInstalledSystemMemory.restype = wintypes.BOOL
    except AttributeError:
        pass


def mem_counters(handle):
    """(peak private bytes, peak working set) of a process handle, or (0, 0)."""
    if not _WIN:
        return 0, 0
    c = _PMC(); c.cb = ctypes.sizeof(_PMC)
    if not _psapi.GetProcessMemoryInfo(wintypes.HANDLE(int(handle)), ctypes.byref(c), c.cb):
        return 0, 0
    return c.PeakPagefileUsage, c.PeakWorkingSetSize


def machine_memory():
    """(total physical bytes, available physical bytes), or (0, 0) where unknown."""
    if not _WIN:
        try:
            pages, avail, size = os.sysconf('SC_PHYS_PAGES'), os.sysconf('SC_AVPHYS_PAGES'), os.sysconf('SC_PAGE_SIZE')
            return pages * size, avail * size
        except (ValueError, OSError, AttributeError):
            return 0, 0
    m = _MEMSTAT(); m.dwLength = ctypes.sizeof(_MEMSTAT)
    _k32.GlobalMemoryStatusEx(ctypes.byref(m))
    return m.ullTotalPhys, m.ullAvailPhys


# ---- PCs with little memory (under 16 GB fitted): the build lets Windows use the page file there
LOW_MEMORY_GB = 16          # fitted memory under this is a low-memory PC
LOW_MEMORY_TOTAL_GB = 15    # the same by what Windows can use, where the fitted size cannot be read (a 16 GB PC whose
                            # graphics chip keeps some shows 15.x GB here)
MIN_FREE_GB = 1.5           # the watchdog's floor elsewhere: free physical memory
MIN_COMMIT_GB = 1.0         # the watchdog's floor on a low-memory PC: what Windows can still hand out, page file included
# Tests only, never in the player's documents: RECOMP_TEST_INSTALLED_GB=8 makes this PC count as one with 8 GB fitted,
# so the low-memory rule can be tried on a large PC (with recomp/tests/tools/ballast.py holding the rest).
TEST_INSTALLED_ENV = 'RECOMP_TEST_INSTALLED_GB'


def installed_memory():
    """The memory fitted in this PC in bytes (GetPhysicallyInstalledSystemMemory), or 0 where it cannot be read."""
    v = os.environ.get(TEST_INSTALLED_ENV)
    if v:
        try:
            return int(float(v) * 2**30)
        except ValueError:
            pass
    return _installed_kb() * 1024


def _installed_kb():
    """GetPhysicallyInstalledSystemMemory: kilobytes fitted, or 0 (it fails on some PCs whose firmware tables lack it)"""
    if not _WIN:
        return 0
    kb = ctypes.c_ulonglong(0)
    try:
        if _k32.GetPhysicallyInstalledSystemMemory(ctypes.byref(kb)):
            return kb.value
    except (AttributeError, OSError):
        pass
    return 0


def low_memory():
    """A PC with less than 16 GB of memory fitted (by what Windows can use, under 15 GB, where that is unknown)."""
    fitted = installed_memory()
    if fitted:
        return fitted < LOW_MEMORY_GB * 2**30
    total = machine_memory()[0]
    return bool(total) and total < LOW_MEMORY_TOTAL_GB * 2**30


_MM_KEY = r'SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management'


def page_file_growth(total_phys=None):
    """How much Windows may still grow its page files, in bytes (0 where unknown or fixed). Windows grows a
    system-managed page file only when the commit limit is reached, so what is free of the commit limit now can come
    close to nothing while there is still room. System-managed: up to 3 times the memory or 4 GB, whichever is more,
    and an eighth of the drive at most; a set size: its maximum. Never past the drive's free space less 1 GB."""
    if not _WIN:
        return 0
    try:
        import shutil
        import winreg
        with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, _MM_KEY) as k:
            entries, _ = winreg.QueryValueEx(k, 'PagingFiles')
        if isinstance(entries, str):
            entries = [entries]
        total_phys = total_phys or machine_memory()[0]
        room = 0
        for e in entries or []:
            parts = e.split()
            if not parts:
                continue
            path = parts[0]
            if path.startswith('?:'):       # "Automatically manage": on the system drive
                path = os.environ.get('SystemDrive', 'C:') + path[2:]
            drive = os.path.splitdrive(path)[0] + os.sep
            try:
                now = os.stat(path).st_size
            except OSError:
                continue                    # not there: nothing Windows uses now
            du = shutil.disk_usage(drive)
            nums = [int(x) for x in parts[1:3] if x.isdigit()]
            if len(nums) < 2 or nums == [0, 0]:
                most = min(max(3 * total_phys, 4 * 2**30), du.total // 8)
            else:
                most = nums[1] * 2**20
            room += max(0, min(most - now, du.free - 2**30))
        return room
    except Exception:  # noqa: BLE001 - unknown: count no growth, the stricter reading
        return 0


def commit_room(growth=None):
    """What Windows can still hand out to programs, page file included (MEMORYSTATUSEX.ullAvailPageFile: the commit
    limit less what is committed) plus what its page files may still grow by, in bytes; None where unknown."""
    if not _WIN:
        return None
    m = _MEMSTAT(); m.dwLength = ctypes.sizeof(_MEMSTAT)
    if not _k32.GlobalMemoryStatusEx(ctypes.byref(m)):
        return None
    return m.ullAvailPageFile + (page_file_growth(m.ullTotalPhys) if growth is None else growth)


def watch_rule(min_free_gb=None):
    """What the watchdog of run() looks at: {'min_free_gb': G} (free physical memory, the rule on PCs with 16 GB or
    more and whenever a floor is given) or {'min_free_gb': None, 'min_commit_gb': G} (a low-memory PC: Windows pages
    and the step goes on until what it can still hand out, page file included, falls under G)."""
    if min_free_gb is not None:
        return {'min_free_gb': min_free_gb}
    if low_memory():
        return {'min_free_gb': None, 'min_commit_gb': MIN_COMMIT_GB}
    return {'min_free_gb': MIN_FREE_GB}


def stopped_why(rule):
    """The reason a step was stopped by the watchdog under rule, for its message (rl_build.py finds 'free memory fell
    below' in it)."""
    if rule.get('min_commit_gb') is not None:
        return f'free memory fell below {rule["min_commit_gb"]:g} GB, page file included'
    return f'free memory fell below {rule["min_free_gb"]:g} GB'


def run(cmd, cwd=None, log=None, env=None, min_free_gb=1.5, poll=0.25, started=None, background=False,
        min_commit_gb=None, growth_every=20.0):
    """Run cmd; return dict(rc, wall_s, peak_private, peak_ws, killed, min_free, min_commit). stdout+stderr go to the
    log file.
    min_commit_gb (a low-memory PC, see watch_rule): the child is ended when what Windows can still hand out, page file
    included, falls under it; free physical memory is then only recorded. Otherwise when free physical memory falls
    under min_free_gb. growth_every: seconds between two looks at the page files' room to grow (the registry and the
    drive).
    started: called with the Popen object once the child runs (for a caller that may have to stop it).
    background: run the child (and what it starts) below normal priority, so it gives way to other work."""
    out = open(log, 'w', encoding='utf-8', errors='replace') if log else subprocess.DEVNULL
    t0 = time.time()
    flags = getattr(subprocess, 'BELOW_NORMAL_PRIORITY_CLASS', 0) if background else 0
    p = subprocess.Popen(cmd, cwd=cwd, env=env, stdout=out, stderr=subprocess.STDOUT, creationflags=flags)
    res = {'peak_private': 0, 'peak_ws': 0, 'killed': False, 'min_free': None, 'min_commit': None}
    if started:
        started(p)
    handle = getattr(p, '_handle', None)
    growth, grown_at = 0, None

    def sample():
        if handle is not None:
            pp, pw = mem_counters(handle)
            res['peak_private'] = max(res['peak_private'], pp)
            res['peak_ws'] = max(res['peak_ws'], pw)

    while p.poll() is None:
        sample()
        _, free = machine_memory()
        if free:
            res['min_free'] = free if res['min_free'] is None else min(res['min_free'], free)
        if min_commit_gb is not None:
            now = time.time()
            if grown_at is None or now - grown_at >= growth_every:
                growth, grown_at = page_file_growth(), now
            room = commit_room(growth)
            if room is not None:
                res['min_commit'] = room if res['min_commit'] is None else min(res['min_commit'], room)
            low = room is not None and room < min_commit_gb * 2**30
        else:
            low = bool(free) and free < min_free_gb * 2**30
        if low:
            # the child and everything it started: the content conversion's workers hold the memory, not it
            res['killed'] = True
            kill_tree(p)
            break
        time.sleep(poll)
    p.wait()
    sample()   # the peak counters of an exited process are still readable while we hold its handle
    res['rc'] = p.returncode
    res['wall_s'] = round(time.time() - t0, 2)
    if log:
        out.close()
    return res


def gb(n):
    return round(n / 2**30, 2)


def kill_tree(p):
    """End a child and everything it started."""
    if p is None or p.poll() is not None:
        return
    if _WIN:
        subprocess.run(['taskkill', '/T', '/F', '/PID', str(p.pid)], capture_output=True)
    else:
        p.kill()
    try:
        p.wait(timeout=30)
    except subprocess.TimeoutExpired:
        p.kill()
