"""Play (Debug): what RETUBED's start script records outside the game in a debug session (rl_play.py --debug).

The launcher's Play button with Shift held runs rl_play.py --debug. A normal start never imports this module. A debug
start:
  * passes -recomp-debug -recomp-debug-log <data>\\logs\\debug\\debug_<stamp>.log to the game (after launch.py's `--`,
    so a game folder built by an earlier release passes it on too), with two engine switches that add detail and
    change nothing the player sees: -timestamps (time and thread on every engine log line) and
    -log-memory-performance-stats (the engine's memory use when the game ends);
  * sets RETUBED_LOG_STAMP (launch.py names the engine log player_<stamp>.log with the same stamp; an earlier
    launch.py ignores it);
  * writes <data>\\logs\\debug\\debug_<stamp>_system.txt: before the start (in the background while the game starts)
    Windows, CPU, RAM, the graphics adapters and their drivers, the OpenXR runtime and API layers, the Vulkan implicit
    layers, free disk space, and the display-driver and crash events of the last 7 days; after the game ends its exit
    code and run time, the display-driver resets, crashes, and hangs Windows logged meanwhile (Event Log, read only),
    and the Windows Error Reporting and Unity crash reports of the session. Graphics driver events carry their whole
    text, or the driver's raw strings when Windows has no text for them (nvlddmkm 13 and 153). A short count of the
    session's graphics driver errors and its graphics live kernel reports follows (DRIVER_ERRORS, copied into the
    logs zip's about.txt by gui.py);
  * samples the graphics card's memory and the PC's free memory every 2 s with Windows' typeperf into
    debug_<stamp>_gpu.csv (outside the game, so a frozen game does not stop it);
  * samples the game's own load on the graphics card's engines (3D and Compute: \\GPU Engine(pid_<game>_*)\\Utilization
    Percentage) every 2 s into debug_<stamp>_gpu_engine.csv, with a second typeperf started by the stall watcher once the
    game's debug log has its first heartbeat (the game's process has its graphics device by then: a wildcard counter
    only takes the instances that exist when typeperf starts). Outside the game too: during a freeze it tells a game
    whose GPU work runs on and on (near 100 %) from one whose work waits for something that never comes (near 0 %);
  * lists the Vulkan implicit layers registered on the PC (registry, read only) with each layer's name and the
    variable its manifest names to switch it off for one program (disable_environment);
  * watches the game's debug log for a stall (its watchdog's STALL lines): when the game has stood still for
    STALL_DUMP_SECONDS, a snapshot of the game's threads is written to debug_<stamp>_stall<n>.dmp (a Windows minidump:
    the threads' stacks and the list of loaded modules, not the game's memory), and what each thread was in (module +
    offset) is added to the system file. A second one follows when the same stall lasts STALL_DUMP_AGAIN seconds.
A session that did not end (the PC restarted, the start script was ended) is finished at the next debug start: the
events since it began are added to its file.
Never written: environment variables (the FMOD bank key is passed there; a stall snapshot is searched for it and any
copy is blanked before the file is closed), events of other programs (only display drivers, Windows crashes, and the
game's own crash and hang events are kept), the PC's name, or the contents of Windows' own crash dumps.
Every query is read only, needs no administrator rights, and is quiet when Windows refuses it.
Standard library only (the release's own Python).
"""
import ctypes
import glob
import json
import os
import platform
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time

DEBUG_DIR = 'debug'
GAME_SWITCH = '-recomp-debug'
LOG_SWITCH = '-recomp-debug-log'
ENGINE_ARGS = ['-timestamps', '-log-memory-performance-stats']
STAMP_ENV = 'RETUBED_LOG_STAMP'
END_MARK = '--- end ---'
SAMPLE_SECONDS = 2
STALL_DUMP_SECONDS = 5        # a stall this long: the first snapshot of the game's threads
STALL_DUMP_AGAIN = 30         # the same stall still going: one more
STALL_DUMPS_MOST = 4          # per session
STALL_LINE = re.compile(r' STALL (?:main thread stopped since .*?\((\d+) ms ago\)|still stopped: ([0-9.]+) s|(over) after)')
NO_WINDOW = getattr(subprocess, 'CREATE_NO_WINDOW', 0)
POWERSHELL = os.path.join(os.environ.get('SystemRoot', r'C:\Windows'), 'System32', 'WindowsPowerShell', 'v1.0',
                          'powershell.exe')
# System log providers whose events are display-driver resets and graphics driver faults. The sources of this PC that
# match GRAPHICS_SOURCE are added from the registry (Intel's and AMD's driver names change with the driver).
DISPLAY_PROVIDERS = ('Display', 'amdkmdag', 'amdwddmg', 'amdkmpfd', 'nvlddmkm', 'igfx', 'igfxn', 'igfxnd',
                     'Microsoft-Windows-DxgKrnl')
GRAPHICS_SOURCE = re.compile(r'^(display|dxgkrnl|microsoft-windows-dxgkrnl|nvlddmkm|amdkm\w*|amdwddmg|atikm\w*|igfx\w*|'
                             r'igdkmd\w*)$', re.I)
EVENT_SOURCES_KEY = r'SYSTEM\CurrentControlSet\Services\EventLog\System'
GRAPHICS_SOURCES_MOST = 24
MESSAGE_MOST = 1500                # an event's text in the file
GRAPHICS_MESSAGE_MOST = 4000       # a graphics driver event's text (the whole of it, as a rule)
DRIVER_ERRORS = 'Graphics driver errors during this session:'     # gui.py copies this line into the logs zip's about.txt
# live kernel reports (Windows Error Reporting's LiveKernelEvent) that the graphics stack leaves
GRAPHICS_LIVE_CODES = {'117': 'the graphics driver stopped responding and was reset',
                       '141': 'a graphics engine stopped responding and was reset',
                       '193': 'a graphics kernel report', '1a8': 'a black screen report',
                       '1b0': 'a graphics driver start failure', '1b8': 'a black screen report'}
SYSTEM_PROVIDERS = DISPLAY_PROVIDERS + ('Microsoft-Windows-Kernel-Power', 'Microsoft-Windows-WER-SystemErrorReporting',
                                        'Microsoft-Windows-Resource-Exhaustion-Detector')
APP_PROVIDERS = ('Application Error', 'Application Hang', 'Windows Error Reporting')
COUNTERS = [r'\GPU Adapter Memory(*)\Dedicated Usage', r'\GPU Adapter Memory(*)\Shared Usage',
            r'\Memory\Available MBytes', r'\Memory\% Committed Bytes In Use']
# the game's own engine load: one counter per engine type, the game's process id put in for {pid}
ENGINE_COUNTERS = [r'\GPU Engine(pid_{pid}_*engtype_3D)\Utilization Percentage',
                   r'\GPU Engine(pid_{pid}_*engtype_Compute)\Utilization Percentage']
HEARTBEAT_LINE = re.compile(r' f\d+ HB ')


# ------------------------------------------------------------------------------------------- the start's arguments
def paths(data, stamp):
    d = os.path.join(os.path.abspath(data), 'logs', DEBUG_DIR)
    return {'dir': d, 'log': os.path.join(d, f'debug_{stamp}.log'), 'system': os.path.join(d, f'debug_{stamp}_system.txt'),
            'gpu': os.path.join(d, f'debug_{stamp}_gpu.csv'), 'engine': os.path.join(d, f'debug_{stamp}_gpu_engine.csv')}


def player_args(log_path):
    """the game's switches of a debug start"""
    return [GAME_SWITCH, LOG_SWITCH, log_path] + ENGINE_ARGS


def launch_argv(argv, log_path):
    """launch.py's arguments for a debug start: the given ones, and the game's switches after `--` (launch.py, of
    every release, passes everything after `--` to the game as it is)"""
    argv = list(argv)
    return argv + ([] if '--' in argv else ['--']) + player_args(log_path)


def env_additions(stamp):
    return {STAMP_ENV: stamp}


# ------------------------------------------------------------------------------------------- small helpers
def run(cmd, timeout=60):
    """a command's output (text), or None when it cannot run; never a window"""
    try:
        r = subprocess.run(cmd, capture_output=True, timeout=timeout, creationflags=NO_WINDOW, stdin=subprocess.DEVNULL)
        return r.stdout.decode('utf-8', 'replace')
    except (OSError, subprocess.SubprocessError, ValueError):
        return None


def powershell(script, timeout=60):
    pre = '$ErrorActionPreference="Stop"; [Console]::OutputEncoding=[Text.Encoding]::UTF8; $ProgressPreference="SilentlyContinue"; '
    return run([POWERSHELL, '-NoProfile', '-NonInteractive', '-Command', pre + script], timeout)


def load_json(text):
    try:
        return json.loads(text) if text and text.strip() else None
    except ValueError:
        return None


def as_list(v):
    return v if isinstance(v, list) else [] if v is None else [v]


def reg_values(hive, path, names):
    try:
        import winreg
        with winreg.OpenKey(hive, path) as k:
            out = {}
            for n in names:
                try:
                    out[n] = winreg.QueryValueEx(k, n)[0]
                except OSError:
                    pass
            return out
    except (OSError, ImportError):
        return {}


def reg_subkeys(hive, path, most=4000):
    try:
        import winreg
        with winreg.OpenKey(hive, path) as k:
            out = []
            for i in range(most):
                try:
                    out.append(winreg.EnumKey(k, i))
                except OSError:
                    break
            return out
    except (OSError, ImportError):
        return []


def reg_value_names(hive, path):
    try:
        import winreg
        with winreg.OpenKey(hive, path) as k:
            out, i = [], 0
            while True:
                try:
                    n, v, _ = winreg.EnumValue(k, i)
                except OSError:
                    return out
                out.append((n, v))
                i += 1
    except (OSError, ImportError):
        return []


def local_time(t):
    return time.strftime('%Y-%m-%d %H:%M:%S', time.localtime(t))


def utc_offset(t):
    off = -(time.altzone if time.localtime(t).tm_isdst > 0 else time.timezone)
    return f'UTC{"+" if off >= 0 else "-"}{abs(off) // 3600:02d}:{abs(off) % 3600 // 60:02d}'


# ------------------------------------------------------------------------------------------- this PC
def windows_version():
    import winreg
    v = reg_values(winreg.HKEY_LOCAL_MACHINE, r'SOFTWARE\Microsoft\Windows NT\CurrentVersion',
                   ('ProductName', 'DisplayVersion', 'CurrentBuild', 'UBR', 'EditionID'))
    build = str(v.get('CurrentBuild', ''))
    name = v.get('ProductName', 'Windows')
    if build.isdigit() and int(build) >= 22000 and 'Windows 10' in name:
        name = name.replace('Windows 10', 'Windows 11')       # the registry still says 10 on 11
    return f'{name}, version {v.get("DisplayVersion", "?")}, build {build}.{v.get("UBR", "?")} ({platform.platform()})'


def cpu_name():
    import winreg
    v = reg_values(winreg.HKEY_LOCAL_MACHINE, r'HARDWARE\DESCRIPTION\System\CentralProcessor\0', ('ProcessorNameString',))
    return f'{(v.get("ProcessorNameString") or platform.processor() or "?").strip()}, {os.cpu_count()} threads'


class _MemoryStatus(ctypes.Structure):
    _fields_ = [('length', ctypes.c_ulong), ('load', ctypes.c_ulong), ('totalPhys', ctypes.c_ulonglong),
                ('availPhys', ctypes.c_ulonglong), ('totalPageFile', ctypes.c_ulonglong),
                ('availPageFile', ctypes.c_ulonglong), ('totalVirtual', ctypes.c_ulonglong),
                ('availVirtual', ctypes.c_ulonglong), ('availExtended', ctypes.c_ulonglong)]


def memory():
    try:
        m = _MemoryStatus()
        m.length = ctypes.sizeof(m)
        if not ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(m)):
            return '?'
        g = 1024 ** 3
        return (f'{m.totalPhys / g:.1f} GB RAM, {m.availPhys / g:.1f} GB free (load {m.load}%); commit limit '
                f'{m.totalPageFile / g:.1f} GB, {m.availPageFile / g:.1f} GB free')
    except (AttributeError, OSError):
        return '?'


def gpu_registry():
    """the display adapters' driver entries: name, driver version and date, maker, memory (the registry's 64-bit
    value; WMI's AdapterRAM stops at 4 GB). AMD's own release number when the driver writes it."""
    import winreg
    cls = r'SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}'
    out = []
    try:
        with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, cls) as k:
            i = 0
            while True:
                try:
                    sub = winreg.EnumKey(k, i)
                except OSError:
                    break
                i += 1
                if not sub.isdigit():
                    continue
                v = reg_values(winreg.HKEY_LOCAL_MACHINE, cls + '\\' + sub,
                               ('DriverDesc', 'DriverVersion', 'DriverDate', 'ProviderName', 'HardwareInformation.qwMemorySize',
                                'HardwareInformation.MemorySize', 'RadeonSoftwareVersion', 'RadeonSoftwareEdition',
                                'MatchingDeviceId'))
                if v.get('DriverDesc'):
                    out.append(v)
    except OSError:
        pass
    return out


def format_gpu_registry(entries):
    lines = []
    for v in entries:
        mem = v.get('HardwareInformation.qwMemorySize') or v.get('HardwareInformation.MemorySize')
        if isinstance(mem, bytes):
            mem = int.from_bytes(mem[:8], 'little')
        extra = ''
        if v.get('RadeonSoftwareVersion'):
            extra = f', AMD Software {v["RadeonSoftwareVersion"]} {v.get("RadeonSoftwareEdition", "")}'.rstrip()
        lines.append(f'  {v.get("DriverDesc")}: driver {v.get("DriverVersion", "?")} of {v.get("DriverDate", "?")} '
                     f'by {v.get("ProviderName", "?")}, memory {int(mem) // 2**20 if isinstance(mem, int) else "?"} MB'
                     f'{extra} ({v.get("MatchingDeviceId", "?")})')
    return lines


VIDEO_PS = ('$v = @(Get-CimInstance Win32_VideoController | ForEach-Object { [pscustomobject]@{ Name=$_.Name; '
            'DriverVersion=$_.DriverVersion; DriverDate=$(if ($_.DriverDate) { $_.DriverDate.ToString("yyyy-MM-dd") } else { "" }); '
            'Status=$_.Status; Width=$_.CurrentHorizontalResolution; Height=$_.CurrentVerticalResolution; '
            'Refresh=$_.CurrentRefreshRate; Pnp=$_.PNPDeviceID } }); ConvertTo-Json -InputObject $v -Compress')


def parse_video_controllers(text):
    """Get-CimInstance Win32_VideoController as JSON (VIDEO_PS) -> lines. The device id loses its last part (an
    instance number of this PC)."""
    lines = []
    for v in as_list(load_json(text)):
        if not isinstance(v, dict):
            continue
        pnp = str(v.get('Pnp') or '')
        pnp = pnp.rsplit('\\', 1)[0] if pnp.count('\\') >= 2 else pnp
        mode = f'{v.get("Width")}x{v.get("Height")} @ {v.get("Refresh")} Hz' if v.get('Width') else 'no picture'
        lines.append(f'  {v.get("Name")}: driver {v.get("DriverVersion")} of {v.get("DriverDate") or "?"}, '
                     f'status {v.get("Status")}, {mode} ({pnp})')
    return lines


def file_version(path):
    """a DLL's file version (its version resource), or None"""
    try:
        ver = ctypes.windll.version
        size = ver.GetFileVersionInfoSizeW(path, None)
        if not size:
            return None
        buf = ctypes.create_string_buffer(size)
        if not ver.GetFileVersionInfoW(path, 0, size, buf):
            return None
        ptr, n = ctypes.c_void_p(), ctypes.c_uint()
        if not ver.VerQueryValueW(buf, '\\', ctypes.byref(ptr), ctypes.byref(n)) or n.value < 16:
            return None
        ms, ls = ctypes.c_uint32.from_address(ptr.value + 8).value, ctypes.c_uint32.from_address(ptr.value + 12).value
        return f'{ms >> 16}.{ms & 0xFFFF}.{ls >> 16}.{ls & 0xFFFF}'
    except (AttributeError, OSError, ValueError):
        return None


def openxr_lines(runtime):
    import winreg
    lines = []
    if runtime:
        path = os.path.expandvars(runtime)
        try:
            with open(path, encoding='utf-8-sig') as f:
                m = json.load(f)
            rt = m.get('runtime') or {}
            lib = rt.get('library_path') or ''
            lib_abs = lib if os.path.isabs(lib) else os.path.normpath(os.path.join(os.path.dirname(path), lib))
            lines.append(f'OpenXR runtime: {path}: name "{rt.get("name", "?")}", library {lib_abs} '
                         f'(file version {file_version(lib_abs) or "?"}), manifest format {m.get("file_format_version", "?")}')
        except (OSError, ValueError, AttributeError) as e:
            lines.append(f'OpenXR runtime: {path} (manifest not read: {e.__class__.__name__})')
    else:
        lines.append('OpenXR runtime: none active')
    for title, key in (('OpenXR runtimes installed', r'SOFTWARE\Khronos\OpenXR\1\AvailableRuntimes'),
                       ('OpenXR implicit API layers (loaded into every OpenXR program)', r'SOFTWARE\Khronos\OpenXR\1\ApiLayers\Implicit'),
                       ('Vulkan implicit layers (loaded into every Vulkan program; overlays, recorders)', r'SOFTWARE\Khronos\Vulkan\ImplicitLayers')):
        found = []
        vulkan = 'Vulkan' in key
        for hive, hn in ((winreg.HKEY_LOCAL_MACHINE, 'machine'), (winreg.HKEY_CURRENT_USER, 'user')):
            for n, v in reg_value_names(hive, key):
                found.append(f'  {n} ({hn}, {"on" if v == 0 else "off"}){vulkan_layer_detail(n) if vulkan else ""}')
        lines.append(f'{title}: {len(found)}')
        lines += found
    return lines


def vulkan_layer_detail(manifest):
    """a Vulkan layer manifest's layer name and the variable that keeps it out of one program (disable_environment),
    as text for its line; '' when the file cannot be read"""
    try:
        with open(manifest, encoding='utf-8-sig') as f:
            m = json.load(f)
        layers = m.get('layers') or ([m['layer']] if isinstance(m.get('layer'), dict) else [])
        parts = []
        for layer in layers:
            off = layer.get('disable_environment') or {}
            parts.append(f'{layer.get("name", "?")}, api {layer.get("api_version", "?")}' +
                         (', off for one program with ' + ', '.join(f'{k}={v}' for k, v in off.items()) if off else ''))
        return (': ' + '; '.join(parts)) if parts else ''
    except (OSError, ValueError, AttributeError, TypeError):
        return ''


def disk_lines(data):
    out = []
    for label, p in (('the data folder\'s drive', data), ('the Windows drive', os.environ.get('SystemRoot', 'C:\\'))):
        try:
            u = shutil.disk_usage(p)
            out.append(f'free disk space on {label}: {u.free / 1024**3:.1f} of {u.total / 1024**3:.1f} GB')
        except OSError:
            pass
    return out


# ------------------------------------------------------------------------------------------- Windows events
def is_graphics(provider):
    p = str(provider or '')
    return p.lower() in (d.lower() for d in DISPLAY_PROVIDERS) or GRAPHICS_SOURCE.match(p) is not None


def graphics_sources():
    """this PC's System log sources of graphics drivers that DISPLAY_PROVIDERS does not name (the registry's list of
    event sources, read only)"""
    try:
        import winreg
    except ImportError:
        return []
    known = {p.lower() for p in SYSTEM_PROVIDERS}
    out = []
    for n in reg_subkeys(winreg.HKEY_LOCAL_MACHINE, EVENT_SOURCES_KEY):
        if GRAPHICS_SOURCE.match(n) and n.lower() not in known and re.match(r'^[\w.-]+$', n):
            known.add(n.lower())
            out.append(n)
    return out[:GRAPHICS_SOURCES_MOST]


def events_script(start, end, extra=None):
    """PowerShell: the events of the display drivers, Windows crashes, and programs' crashes and hangs between two
    times, as {"events": [...], "errors": [...]} (JSON). Read only; an empty or refused log is an error entry, not a
    failure. Each event carries its level as a number (Lv, the same in every language) and its inserted strings
    (Strings: what Windows shows when a driver has no text for the event; data as {"Bytes": n})."""
    fmt = '%Y-%m-%dT%H:%M:%S'
    extra = graphics_sources() if extra is None else extra
    qs = [('System', p) for p in tuple(SYSTEM_PROVIDERS) + tuple(extra)] + [('Application', p) for p in APP_PROVIDERS]
    pairs = ','.join(f'@("{lg}","{p}")' for lg, p in qs)
    script = ('$s=[datetime]::ParseExact("START","yyyy-MM-ddTHH:mm:ss",$null); '
              '$e=[datetime]::ParseExact("END","yyyy-MM-ddTHH:mm:ss",$null); '
              '$out=@(); $err=@(); '
              'foreach ($q in @(PAIRS)) { try { $out += @(Get-WinEvent -FilterHashtable @{LogName=$q[0]; ProviderName=$q[1]; '
              'StartTime=$s; EndTime=$e} -MaxEvents 60 -ErrorAction Stop) } catch { if ($_.FullyQualifiedErrorId -notmatch '
              '"NoMatchingEventsFound|NoMatchingProvidersFound|LogsAndProvidersDontOverlap") '
              '{ $err += ($q[1] + ": " + $_.Exception.Message) } } }; '
              '$list = @($out | Sort-Object TimeCreated | ForEach-Object { [pscustomobject]@{ '
              'Time=$_.TimeCreated.ToString("yyyy-MM-dd HH:mm:ss",[Globalization.CultureInfo]::InvariantCulture); Log=$_.LogName; Provider=$_.ProviderName; Id=$_.Id; '
              'Level=$_.LevelDisplayName; Lv=[int]$_.Level; Message=[string]$_.Message; '
              'Strings=@($_.Properties | Select-Object -First 12 | ForEach-Object { $v=$_.Value; '
              'if ($v -is [byte[]]) { [pscustomobject]@{Bytes=$v.Length} } else { $t=[string]$v; '
              'if ($t.Length -gt 500) { $t.Substring(0,500) } else { $t } } }) } }); '
              'ConvertTo-Json -InputObject @{events=$list; errors=@($err)} -Depth 4 -Compress')
    return (script.replace('START', time.strftime(fmt, time.localtime(start)))
            .replace('END', time.strftime(fmt, time.localtime(end))).replace('PAIRS', pairs))


def keep_event(ev, exe):
    """the events that belong in the file: display drivers, Windows crashes and restarts, low memory, and crashes and
    hangs of the game (or of RETUBED's other programs, which share its name). Other programs' events are left out."""
    prov = str(ev.get('Provider') or '')
    msg = str(ev.get('Message') or '')
    low = msg.lower()
    if is_graphics(prov):
        return True
    if prov == 'Microsoft-Windows-Kernel-Power':
        return ev.get('Id') == 41
    if prov in ('Microsoft-Windows-WER-SystemErrorReporting', 'Microsoft-Windows-Resource-Exhaustion-Detector'):
        return True
    if prov in APP_PROVIDERS:
        return exe.lower() in low or (prov == 'Windows Error Reporting' and 'livekernelevent' in low)
    return False


def event_message(ev, exe):
    msg = re.sub(r'\s+', ' ', str(ev.get('Message') or '')).strip()
    if ev.get('Provider') == 'Microsoft-Windows-Resource-Exhaustion-Detector':
        # the first sentence, and what the game itself used: the names of other programs are left out
        first = msg.split('. ')[0] + '.'
        mine = re.findall(re.escape(exe) + r' \(\d+\) consumed \d+ bytes', msg, re.I)
        return first + (' ' + '; '.join(mine) if mine else f' ({exe} is not among the programs it names)')
    if not msg:
        msg = raw_strings(ev)
    most = GRAPHICS_MESSAGE_MOST if is_graphics(ev.get('Provider')) else MESSAGE_MOST
    return msg[:most] + ('...' if len(msg) > most else '')


def raw_strings(ev):
    """an event with no text from Windows (nvlddmkm's 13 and 153 have none on most drivers): the strings the driver put
    in it"""
    parts = []
    for v in as_list(ev.get('Strings'))[:12]:
        if isinstance(v, dict):
            n = v.get('Bytes')
            parts.append(f'{n} bytes of data' if isinstance(n, int) else 'data')
        elif v is not None and str(v).strip():
            parts.append('"' + re.sub(r'\s+', ' ', str(v)).strip()[:500] + '"')
    if not parts:
        return 'Windows has no text for this event.'
    listed = parts[0] if len(parts) == 1 else ', '.join(parts[:-1]) + (',' if len(parts) > 2 else '') + ' and ' + parts[-1]
    return f'Windows has no text for this event. Its strings are {listed}.'


def event_time(ev):
    try:
        return time.mktime(time.strptime(str(ev.get('Time')), '%Y-%m-%d %H:%M:%S'))
    except (ValueError, OverflowError):
        return None


def is_problem(ev):
    """critical, error, or warning (the numeric level; the level's name is in the PC's language)"""
    lv = ev.get('Lv')
    if isinstance(lv, int) and lv > 0:
        return lv <= 3
    return str(ev.get('Level') or '').lower() not in ('information', 'verbose', '')


def live_kernel_report(ev):
    """a Windows Error Reporting LiveKernelEvent of the graphics stack -> (code, what it is, its file names), or None"""
    if ev.get('Provider') != 'Windows Error Reporting':
        return None
    msg = str(ev.get('Message') or '')
    if 'livekernelevent' not in msg.lower():
        return None
    m = re.search(r'\bP1:\s*([0-9a-fA-F]+)', msg)
    code = m.group(1).lower().lstrip('0') if m else ''
    bucket = re.search(r'Fault bucket\s+([^,\s]*)', msg)
    bucket = bucket.group(1).lower() if bucket else ''
    if code not in GRAPHICS_LIVE_CODES and not re.search(r'tdr|dxgkrnl|nvlddmkm|amdkm|atikm|igdkmd', bucket):
        return None
    files = []
    for f in re.findall(r'LiveKernelReports\\(?:[^\\\s]+\\)*([^\\\s]+\.dmp)', msg, re.I):
        if f not in files:
            files.append(f)
    return code or '?', GRAPHICS_LIVE_CODES.get(code, 'a graphics report'), files[:4]


def graphics_lines(text, start, end):
    """the session's graphics driver errors in short: the count and time (DRIVER_ERRORS, which gui.py copies into the
    logs zip's about.txt), and the graphics live kernel reports. The events themselves are listed with the others."""
    doc = load_json(text)
    if not isinstance(doc, dict):
        return []
    errors, reports = [], []
    for ev in as_list(doc.get('events')):
        if not isinstance(ev, dict):
            continue
        t = event_time(ev)
        if t is None or not (start - 5 <= t <= end + 5):
            continue
        if is_graphics(ev.get('Provider')) and is_problem(ev):
            errors.append(t)
        else:
            r = live_kernel_report(ev)
            if r:
                reports.append((t, r))
    if errors:
        first, last = min(errors), max(errors)
        when = (f'at {time.strftime("%H:%M:%S", time.localtime(first))}' if last - first <= 60 else
                f'between {time.strftime("%H:%M:%S", time.localtime(first))} and {time.strftime("%H:%M:%S", time.localtime(last))}')
        out = [f'{DRIVER_ERRORS} {len(errors)} {when}.']
    else:
        out = [f'{DRIVER_ERRORS} none.']
    out.append(f'Graphics live kernel reports during this session: {len(reports)}')
    for t, (code, what, files) in reports[:20]:
        out.append(f'  {local_time(t)} code {code}, {what}' + (f', file {", ".join(files)}' if files else ''))
    return out


def parse_events(text, exe):
    """events_script()'s JSON -> (lines, errors, left out)"""
    doc = load_json(text)
    if not isinstance(doc, dict):
        return [], ['the event query gave no answer'], 0
    lines, dropped = [], 0
    for ev in as_list(doc.get('events')):
        if not isinstance(ev, dict):
            continue
        if not keep_event(ev, exe):
            dropped += 1
            continue
        lines.append(f'  {ev.get("Time")} {ev.get("Log")} "{ev.get("Provider")}" {ev.get("Id")} {ev.get("Level")}: '
                     f'{event_message(ev, exe)}')
    return lines, [str(e) for e in as_list(doc.get('errors')) if e], dropped


def event_query(start, end):
    """the event query's answer (JSON text), or None when PowerShell did not run (90 s at most)"""
    return powershell(events_script(start, end), timeout=90)


ASK = object()


def event_lines(start, end, exe, title, newest=None, answer=ASK):
    """answer: event_query()'s, when it was asked already (None: PowerShell did not run)"""
    out = event_query(start, end) if answer is ASK else answer
    if out is None:
        return [f'{title}: the Windows event log could not be read (PowerShell did not run)']
    lines, errors, dropped = parse_events(out, exe)
    if newest and len(lines) > newest:
        dropped_old = len(lines) - newest
        lines = [f'  ({dropped_old} older ones not listed)'] + lines[-newest:]
    res = [f'{title}: {len(lines)}' + (f' ({dropped} events of other programs left out)' if dropped else '')] + lines
    res += [f'  (not read: {e[:300]})' for e in errors]
    return res


# ------------------------------------------------------------------------------------------- crash reports
def crash_lines(start, end, exe):
    """Unity's crash reports (<temp>\\<company>\\<product>\\Crashes\\Crash_*) and Windows Error Reporting's of the
    session: names, sizes, and the crash's error.log (the stack, not the dump)"""
    stem = os.path.splitext(exe)[0]
    lines = []
    roots = glob.glob(os.path.join(tempfile.gettempdir(), stem, '*', 'Crashes', '*'))
    for d in sorted(roots):
        try:
            t = os.path.getmtime(d)
        except OSError:
            continue
        if not (start - 5 <= t <= end + 120) or not os.path.isdir(d):
            continue
        files = []
        for f in sorted(os.listdir(d)):
            try:
                files.append(f'{f} ({os.path.getsize(os.path.join(d, f)):,} bytes)')
            except OSError:
                pass
        lines.append(f'  Unity crash report {d} at {local_time(t)}: {", ".join(files)}')
        err = os.path.join(d, 'error.log')
        if os.path.isfile(err):
            try:
                with open(err, encoding='utf-8', errors='replace') as f:
                    text = f.read(200_000)
                lines += ['    | ' + ln for ln in text.splitlines()]
            except OSError:
                pass
    wer = os.path.join(os.environ.get('ProgramData', r'C:\ProgramData'), 'Microsoft', 'Windows', 'WER')
    for sub in ('ReportArchive', 'ReportQueue'):
        for d in sorted(glob.glob(os.path.join(wer, sub, '*'))):
            name = os.path.basename(d)
            if stem.lower() not in name.lower() and 'livekernelevent' not in name.lower() and not name.startswith('Kernel_'):
                continue
            try:
                t = os.path.getmtime(d)
            except OSError:
                continue
            if start - 5 <= t <= end + 120:
                lines.append(f'  Windows Error Reporting {sub}\\{name} at {local_time(t)}')
    live = os.path.join(os.environ.get('SystemRoot', r'C:\Windows'), 'LiveKernelReports')
    for p in sorted(glob.glob(os.path.join(live, '**', '*.dmp'), recursive=True)):
        try:
            t = os.path.getmtime(p)
        except OSError:
            continue
        if start - 5 <= t <= end + 120:
            lines.append(f'  live kernel report (a graphics driver timeout leaves one) {p} at {local_time(t)}')
    return [f'crash reports of the session: {sum(1 for x in lines if not x.startswith("    |"))}'] + lines


# ------------------------------------------------------------------------------------------- the sampler
class _BasicLimits(ctypes.Structure):
    _fields_ = [('PerProcessUserTimeLimit', ctypes.c_int64), ('PerJobUserTimeLimit', ctypes.c_int64),
                ('LimitFlags', ctypes.c_uint32), ('MinimumWorkingSetSize', ctypes.c_size_t),
                ('MaximumWorkingSetSize', ctypes.c_size_t), ('ActiveProcessLimit', ctypes.c_uint32),
                ('Affinity', ctypes.c_size_t), ('PriorityClass', ctypes.c_uint32), ('SchedulingClass', ctypes.c_uint32)]


class _ExtendedLimits(ctypes.Structure):
    _fields_ = [('Basic', _BasicLimits), ('Io', ctypes.c_uint64 * 6), ('ProcessMemoryLimit', ctypes.c_size_t),
                ('JobMemoryLimit', ctypes.c_size_t), ('PeakProcessMemoryUsed', ctypes.c_size_t),
                ('PeakJobMemoryUsed', ctypes.c_size_t)]


_jobs = []      # job handles: open as long as this process runs; Windows ends the sampler when it ends


def _tie_to_this_process(proc):
    """the sampler ends with this process, whatever ends it (a Windows job object that kills on close)"""
    try:
        k = ctypes.windll.kernel32
        k.CreateJobObjectW.restype = ctypes.c_void_p
        job = k.CreateJobObjectW(None, None)
        if not job:
            return False
        info = _ExtendedLimits()
        info.Basic.LimitFlags = 0x2000                  # JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
        ok = k.SetInformationJobObject(ctypes.c_void_p(job), 9, ctypes.byref(info), ctypes.sizeof(info)) and \
            k.AssignProcessToJobObject(ctypes.c_void_p(job), ctypes.c_void_p(int(proc._handle)))
        _jobs.append(job)
        return bool(ok)
    except (AttributeError, OSError, ValueError):
        return False


def start_sampler(csv_path, hours=12):
    """typeperf: the graphics memory and the PC's free memory every SAMPLE_SECONDS into csv_path (None when it cannot
    start; the counter names are those of an English Windows, so on another language it may write nothing)"""
    exe = os.path.join(os.environ.get('SystemRoot', r'C:\Windows'), 'System32', 'typeperf.exe')
    if not os.path.isfile(exe):
        return None
    try:
        p = subprocess.Popen([exe] + COUNTERS + ['-si', str(SAMPLE_SECONDS), '-sc', str(hours * 3600 // SAMPLE_SECONDS),
                                                 '-f', 'CSV', '-o', csv_path, '-y'],
                             stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                             creationflags=NO_WINDOW)
    except OSError:
        return None
    _tie_to_this_process(p)
    return p


def engine_counters(pid):
    return [c.replace('{pid}', str(int(pid))) for c in ENGINE_COUNTERS]


def start_engine_sampler(pid, csv_path, hours=12):
    """typeperf: the game's process's load on each 3D and Compute engine every SAMPLE_SECONDS into csv_path (None when it
    cannot start). Its own program, so it keeps writing while the game stands still."""
    exe = os.path.join(os.environ.get('SystemRoot', r'C:\Windows'), 'System32', 'typeperf.exe')
    if not os.path.isfile(exe):
        return None
    try:
        p = subprocess.Popen([exe] + engine_counters(pid) + ['-si', str(SAMPLE_SECONDS), '-sc', str(hours * 3600 // SAMPLE_SECONDS),
                                                            '-f', 'CSV', '-o', csv_path, '-y'],
                             stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                             creationflags=NO_WINDOW)
    except OSError:
        return None
    _tie_to_this_process(p)
    return p


def stop_sampler(p):
    if p is None:
        return
    try:
        p.terminate()
        p.wait(10)
    except (OSError, subprocess.SubprocessError):
        pass


def redact_pc_name(csv_path):
    """typeperf names the PC in every column (\\\\NAME\\counter): the name becomes PC"""
    name = os.environ.get('COMPUTERNAME') or platform.node()
    if not name or not os.path.isfile(csv_path):
        return
    try:
        with open(csv_path, encoding='utf-8', errors='replace') as f:
            text = f.read()
        new = re.sub(r'\\\\' + re.escape(name) + r'\\', lambda m: '\\\\PC\\', text, flags=re.I)
        if new != text:
            with open(csv_path, 'w', encoding='utf-8') as f:
                f.write(new)
    except OSError:
        pass


# ------------------------------------------------------------------------------------------- stall snapshots
def find_process(exe_path):
    """the process id of the running program whose file is exe_path, or None"""
    k = ctypes.windll.kernel32
    k.OpenProcess.restype = ctypes.c_void_p
    psapi = ctypes.windll.psapi
    want = os.path.normcase(os.path.abspath(exe_path))
    ids = (ctypes.c_uint32 * 4096)()
    got = ctypes.c_uint32()
    if not psapi.EnumProcesses(ids, ctypes.sizeof(ids), ctypes.byref(got)):
        return None
    buf = ctypes.create_unicode_buffer(1024)
    for pid in ids[:got.value // 4]:
        h = k.OpenProcess(0x1000, False, pid)                       # PROCESS_QUERY_LIMITED_INFORMATION
        if not h:
            continue
        try:
            n = ctypes.c_uint32(len(buf))
            if k.QueryFullProcessImageNameW(ctypes.c_void_p(h), 0, buf, ctypes.byref(n)) and \
                    os.path.normcase(buf.value) == want:
                return pid
        finally:
            k.CloseHandle(ctypes.c_void_p(h))
    return None


def write_minidump(pid, path):
    """A minidump of the process: its threads (stacks, registers) and its module list; no heap. True when written."""
    k = ctypes.windll.kernel32
    k.OpenProcess.restype = ctypes.c_void_p
    k.CreateFileW.restype = ctypes.c_void_p
    h = k.OpenProcess(0x0410 | 0x0040, False, pid)                  # QUERY_INFORMATION | VM_READ | DUP_HANDLE
    if not h:
        return False
    f = k.CreateFileW(path, 0x40000000, 0, None, 2, 0x80, None)     # GENERIC_WRITE, CREATE_ALWAYS
    if not f or f == ctypes.c_void_p(-1).value:
        k.CloseHandle(ctypes.c_void_p(h))
        return False
    try:
        dbghelp = ctypes.WinDLL('dbghelp.dll')
        kind = 0x0000 | 0x1000 | 0x0020                             # Normal | WithThreadInfo | WithUnloadedModules
        ok = dbghelp.MiniDumpWriteDump(ctypes.c_void_p(h), pid, ctypes.c_void_p(f), kind, None, None, None)
        return bool(ok)
    except OSError:
        return False
    finally:
        k.CloseHandle(ctypes.c_void_p(f))
        k.CloseHandle(ctypes.c_void_p(h))


def blank_in_file(path, secrets):
    """every copy of a secret text in the file (as UTF-8 and as UTF-16) is overwritten with zero bytes; the count"""
    forms = []
    for sec in secrets or ():
        if sec and len(sec) >= 6:
            forms += [sec.encode('utf-8', 'ignore'), sec.encode('utf-16-le', 'ignore')]
    if not forms:
        return 0
    with open(path, 'r+b') as f:
        data = bytearray(f.read())
        n = 0
        for form in forms:
            i = data.find(form)
            while i >= 0:
                data[i:i + len(form)] = bytes(len(form))
                n += 1
                i = data.find(form, i + len(form))
        if n:
            f.seek(0)
            f.write(data)
    return n


INTERESTING = re.compile(r'^(amd|ati|nv|vulkan|vrclient|openvr|openxr|unityopenxr|steamxr|virtualdesktop|d3d|dxgi|'
                         r'libovr|ovr|oculus|fmod|obs|gameoverlay|steamoverlay|unityplayer)', re.I)


def minidump_threads(path, most_frames=28):
    """What each thread of a minidump was in, without symbols: the module and offset of the instruction it stood at,
    then the return addresses found on its stack that point into a loaded module (nearest first). Managed (Mono)
    code has no module and does not show. Lines for the system file."""
    import struct
    with open(path, 'rb') as f:
        d = f.read()
    if d[:4] != b'MDMP':
        return ['  (not a minidump)']
    nstreams, dir_rva = struct.unpack_from('<II', d, 8)
    streams = {}
    for i in range(nstreams):
        kind, size, rva = struct.unpack_from('<III', d, dir_rva + 12 * i)
        streams[kind] = (rva, size)
    mods = []
    if 4 in streams:
        rva = streams[4][0]
        (n,) = struct.unpack_from('<I', d, rva)
        for i in range(n):
            base, size, _c, _t, name_rva = struct.unpack_from('<QIIII', d, rva + 4 + 108 * i)
            (ln,) = struct.unpack_from('<I', d, name_rva)
            name = d[name_rva + 4:name_rva + 4 + ln].decode('utf-16-le', 'replace')
            mods.append((base, base + size, os.path.basename(name)))
    mods.sort()

    def where(addr):
        for a, b, name in mods:
            if a <= addr < b:
                return f'{name}+0x{addr - a:X}'
        return None
    out = [f'  {len(mods)} modules loaded; third-party ones: ' +
           ', '.join(sorted({m[2] for m in mods if INTERESTING.match(m[2]) and not m[2].lower().startswith('unityplayer')})[:40])]
    if 3 not in streams:
        return out + ['  (no thread list)']
    rva = streams[3][0]
    (n,) = struct.unpack_from('<I', d, rva)
    quiet = 0
    for i in range(n):
        tid, _s, _pc, _p, _teb, stack_start, stack_size, stack_rva, ctx_size, ctx_rva = \
            struct.unpack_from('<IIIIQQIIII', d, rva + 4 + 48 * i)
        rip = struct.unpack_from('<Q', d, ctx_rva + 0xF8)[0] if ctx_size >= 0x100 else 0
        frames = []
        for off in range(0, min(stack_size, 64 * 1024) - 7, 8):
            (v,) = struct.unpack_from('<Q', d, stack_rva + off)
            w = where(v)
            if w and (not frames or frames[-1] != w):
                frames.append(w)
                if len(frames) >= most_frames:
                    break
        at = where(rip) or f'0x{rip:X} (no module: managed or generated code)'
        loud = i == 0 or any(INTERESTING.match(x) and not x.lower().startswith('unityplayer') for x in frames[:most_frames])
        if loud:
            out.append(f'  thread {tid}{" (the first thread: usually the main thread)" if i == 0 else ""}: at {at}')
            out += ['      ' + x for x in frames]
        else:
            quiet += 1
            out.append(f'  thread {tid}: at {at}; then ' + ', '.join(frames[:4]))
    out.append(f'  {n} threads; {quiet} shown short (nothing but Windows, Unity, and Mono on their stacks)')
    return out


# ------------------------------------------------------------------------------------------- the session
class Session:
    def __init__(self, data, stamp, game, launch_args, runtime, exe='RETUBED.exe', app=None, started=None):
        self.data, self.stamp, self.game, self.exe = os.path.abspath(data), stamp, game, exe
        self.launch_args, self.runtime, self.app = list(launch_args), runtime, app
        self.started = started or time.time()
        p = paths(data, stamp)
        self.dir, self.log, self.system, self.gpu, self.engine_csv = p['dir'], p['log'], p['system'], p['gpu'], p['engine']
        self.engine = None             # the game's engine load sampler (started at the game's first heartbeat)
        self.engine_tried = False
        self.lock = threading.Lock()
        self.thread = self.sampler = None
        self.secrets = None            # a function that returns texts a stall snapshot must not hold (the FMOD bank key)
        self.watcher = None
        self.stop = threading.Event()
        self.dumps = []

    def write(self, lines):
        with self.lock:
            try:
                with open(self.system, 'a', encoding='utf-8') as f:
                    f.write('\n'.join(lines) + '\n')
            except OSError:
                pass

    def section(self, title, fn):
        try:
            return fn()
        except Exception as e:  # noqa: BLE001  (one part that fails never stops the others)
            return [f'{title}: not read ({e.__class__.__name__}: {e})']

    def start(self):
        os.makedirs(self.dir, exist_ok=True)
        t = self.started
        self.write([f'=== RETUBED debug session {self.stamp}: this PC, outside the game ===',
                    f'Written by rl_play.py (Play (Debug)). The game\'s own debug log: debug_{self.stamp}.log; the engine log: '
                    f'game\\player_{self.stamp}.log; graphics memory every {SAMPLE_SECONDS} s: debug_{self.stamp}_gpu.csv.',
                    'Never written here: environment variables, other programs\' events, or the PC\'s name.', '',
                    f'--- before the start ({local_time(t)} local time, {utc_offset(t)}) ---'])
        self.sampler = start_sampler(self.gpu)
        self.thread = threading.Thread(target=self.before, name='debug before', daemon=True)
        self.thread.start()
        if sys.platform == 'win32':
            self.watcher = threading.Thread(target=self.watch_stalls, name='debug stalls', daemon=True)
            self.watcher.start()
        return self

    # the game's debug log is read as it grows; its watchdog says when the main thread stands still
    def watch_stalls(self):
        pos, taken, tail = 0, 0, b''           # taken: snapshots of the stall that is going on
        while not self.stop.wait(0.5):
            try:
                with open(self.log, 'rb') as f:
                    f.seek(pos)
                    chunk = f.read()
                    pos = f.tell()
            except OSError:
                continue
            lines = (tail + chunk).split(b'\n')
            tail = lines.pop()
            for raw in lines:
                text = raw.decode('utf-8', 'replace')
                if not self.engine_tried and HEARTBEAT_LINE.search(text):
                    self.engine_tried = True
                    self.start_engine()
                m = STALL_LINE.search(text)
                if not m:
                    continue
                if m.group(3):
                    taken = 0
                    continue
                seconds = float(m.group(2)) if m.group(2) else int(m.group(1)) / 1000.0
                due = (taken == 0 and seconds >= STALL_DUMP_SECONDS) or (taken == 1 and seconds >= STALL_DUMP_AGAIN)
                if due and len(self.dumps) < STALL_DUMPS_MOST:
                    taken += 1
                    self.snapshot(seconds)

    def start_engine(self):
        """the game's engine load sampler, once (at the first heartbeat of its debug log)"""
        try:
            pid = find_process(os.path.join(self.game, self.exe))
            self.engine = start_engine_sampler(pid, self.engine_csv) if pid is not None else None
            line = (f'the game\'s graphics engine load (3D and Compute engines of its process): typeperf every {SAMPLE_SECONDS} s '
                    f'from {local_time(time.time())} into {os.path.basename(self.engine_csv)}' if self.engine else
                    'the game\'s graphics engine load: not sampled (' + ('the game\'s process was not found)' if pid is None
                                                                        else 'typeperf did not start)'))
        except Exception as e:  # noqa: BLE001
            line = f'the game\'s graphics engine load: not sampled ({e.__class__.__name__}: {e})'
        self.write([line])

    def snapshot(self, seconds):
        n = len(self.dumps) + 1
        path = os.path.join(self.dir, f'debug_{self.stamp}_stall{n}.dmp')
        lines = ['', f'--- stall snapshot {n} ({local_time(time.time())} local time): the game had stood still for {seconds:.0f} s ---']
        try:
            pid = find_process(os.path.join(self.game, self.exe))
            if pid is None:
                lines.append('the game\'s process was not found')
            elif not write_minidump(pid, path):
                lines.append('Windows did not write the snapshot')
            else:
                blanked = 0
                try:
                    blanked = blank_in_file(path, self.secrets() if self.secrets else None)
                except Exception as e:  # noqa: BLE001  (a snapshot that cannot be checked is not kept)
                    os.remove(path)
                    lines.append(f'the snapshot could not be checked and was removed ({e.__class__.__name__})')
                    self.write(lines)
                    return
                self.dumps.append(path)
                lines.append(f'{os.path.basename(path)}: {os.path.getsize(path):,} bytes (threads\' stacks and the module list; '
                             f'{blanked} copies of the sound key blanked). What each thread was in:')
                lines += self.section('threads', lambda: minidump_threads(path))
        except Exception as e:  # noqa: BLE001
            lines.append(f'snapshot not taken ({e.__class__.__name__}: {e})')
        self.write(lines)

    def release_lines(self):
        out = []
        rel = os.path.join(self.app, 'release.json') if self.app else None
        if rel and os.path.isfile(rel):
            with open(rel, encoding='utf-8') as f:
                r = json.load(f)
            out.append(f'RETUBED {r.get("version", "?")} (build id {r.get("build_id", "?")})')
        stamp = os.path.join(self.game, 'rl_build_stamp.json')
        if os.path.isfile(stamp):
            with open(stamp, encoding='utf-8') as f:
                s = json.load(f)
            out.append(f'the game was built by RETUBED {s.get("release", "?")} (build id {s.get("release_id", "?")}) on '
                       f'{s.get("finished", "?")}, add-ons {[a[0] if isinstance(a, list) else a for a in s.get("addons") or []]}')
        return out

    def before(self):
        lines = []
        lines += self.section('RETUBED', self.release_lines)
        lines += self.section('Windows', lambda: ['Windows: ' + windows_version()])
        lines += self.section('CPU', lambda: ['CPU: ' + cpu_name(), 'memory: ' + memory()])
        lines += self.section('graphics adapters', lambda: ['graphics adapters (driver entries in the registry):'] +
                              format_gpu_registry(gpu_registry()))
        lines += self.section('graphics adapters (WMI)', lambda: ['graphics adapters (Windows Management Instrumentation):'] +
                              (parse_video_controllers(powershell(VIDEO_PS)) or ['  (no answer)']))
        lines += self.section('OpenXR', lambda: openxr_lines(self.runtime))
        lines += self.section('disk', lambda: disk_lines(self.data))
        lines.append('the start: launch.py ' + ' '.join(self.launch_args))
        lines.append('  (the game\'s whole command line is at the top of the game\'s debug log)')
        lines.append('graphics memory sampler: ' + ('typeperf every %d s' % SAMPLE_SECONDS if self.sampler else 'not started'))
        lines += self.section('earlier events', lambda: event_lines(self.started - 7 * 86400, self.started, self.exe,
                                                                     'display-driver, crash, and hang events of the 7 days before',
                                                                     newest=40))
        lines += self.section('unfinished sessions', self.finish_earlier)
        self.write(lines)

    def finish_earlier(self):
        """earlier debug sessions whose file has no end (the PC restarted, or the start script was ended): what Windows
        logged from their start until now is added to their file"""
        done = []
        for path in sorted(glob.glob(os.path.join(self.dir, 'debug_*_system.txt'))):
            m = re.search(r'debug_(\d{8}_\d{6})_system\.txt$', path)
            if not m or m.group(1) == self.stamp:
                continue
            try:
                with open(path, encoding='utf-8', errors='replace') as f:
                    if END_MARK in f.read():
                        continue
                began = time.mktime(time.strptime(m.group(1), '%Y%m%d_%H%M%S'))
            except (OSError, ValueError):
                continue
            if self.started - began > 14 * 86400:
                continue
            end = min(self.started, began + 3 * 86400)
            lines = ['', f'--- after: collected at the next debug start ({local_time(self.started)}); this session did not end '
                         'normally (the start script did not see the game end: the PC may have restarted, or the program was ended) ---']
            answer = event_query(began - 60, end)
            lines += event_lines(began - 60, end, self.exe, 'display-driver, crash, and hang events since this session began',
                                 answer=answer)
            lines += graphics_lines(answer, began, end)
            lines += crash_lines(began, end, self.exe)
            lines.append(END_MARK)
            try:
                with open(path, 'a', encoding='utf-8') as f:
                    f.write('\n'.join(lines) + '\n')
            except OSError:
                continue
            redact_pc_name(path.replace('_system.txt', '_gpu.csv'))
            redact_pc_name(path.replace('_system.txt', '_gpu_engine.csv'))
            done.append('  ' + os.path.basename(path))
        return [f'earlier debug sessions that had not ended, finished now: {len(done)}'] + done

    def finish(self, code):
        end = time.time()
        self.stop.set()
        if self.watcher:
            self.watcher.join(30)
        stop_sampler(self.sampler)
        stop_sampler(self.engine)
        if self.thread:
            self.thread.join(120)
        redact_pc_name(self.gpu)
        redact_pc_name(self.engine_csv)
        hexcode = f'0x{code & 0xFFFFFFFF:08X}' if isinstance(code, int) else '?'
        lines = ['', f'--- after the game ended ({local_time(end)} local time) ---',
                 f'exit code {code} ({hexcode}); run time {int(end - self.started) // 60} min {int(end - self.started) % 60} s']
        answer = self.section('events', lambda: event_query(self.started - 60, end + 5))
        answer = answer if isinstance(answer, str) else None
        lines += self.section('events', lambda: event_lines(self.started - 60, end + 5, self.exe,
                                                             'display-driver, crash, and hang events during the session',
                                                             answer=answer))
        lines += self.section('graphics driver errors', lambda: graphics_lines(answer, self.started, end))
        lines += self.section('crash reports', lambda: crash_lines(self.started, end, self.exe))
        try:
            with open(self.gpu, encoding='utf-8', errors='replace') as f:
                n = sum(1 for _ in f) - 1
            lines.append(f'graphics memory samples: {max(0, n)} in debug_{self.stamp}_gpu.csv')
        except OSError:
            lines.append('graphics memory samples: none (typeperf wrote nothing)')
        if self.engine:
            try:
                with open(self.engine_csv, encoding='utf-8', errors='replace') as f:
                    n = sum(1 for _ in f) - 1
                lines.append(f'graphics engine load samples: {max(0, n)} in {os.path.basename(self.engine_csv)}')
            except OSError:
                lines.append('graphics engine load samples: none (typeperf wrote nothing)')
        lines.append(END_MARK)
        self.write(lines)


def begin(data, stamp, game, launch_args, runtime, exe='RETUBED.exe', app=None, secrets=None):
    """starts a debug session's outside record (returns at once: the slow parts run while the game starts).
    secrets: a function returning the texts a stall snapshot must not hold."""
    s = Session(data, stamp, game, launch_args, runtime, exe=exe, app=app)
    s.secrets = secrets
    return s.start()


if __name__ == '__main__':
    # a look at this PC without starting anything: python rl_debug.py [<data folder>]
    s = Session(sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(), time.strftime('%Y%m%d_%H%M%S'), '', [], None)
    os.makedirs(s.dir, exist_ok=True)
    s.before()
    print(open(s.system, encoding='utf-8').read())
