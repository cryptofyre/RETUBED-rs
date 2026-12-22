/* RETUBED OpenXR API layer: one Vulkan start per OpenXR instance.

   Why: the Windows player's Vulkan start runs twice. Unity first makes a short-lived Vulkan instance to detect
   Vulkan (the engine log's "Vulkan detection: N" line), destroys it, and then makes the real one. The OpenXR plugin's
   pre-init hooks both, so under one OpenXR instance the runtime is asked for the graphics device twice, with two
   different Vulkan instances. One PC VR runtime refuses the second request most of the time
   (xrGetVulkanGraphicsDevice2KHR: XR_ERROR_RUNTIME_FAILURE) and the game closes as it starts.

   What: the first xrCreateInstance of the process that enables a Vulkan extension (the pre-init's, made during the
   detection pass) is answered XR_ERROR_RUNTIME_UNAVAILABLE without reaching the runtime. The plugin then lets the
   detection pass run on plain Vulkan and creates its OpenXR instance on the next Vulkan start, the real one, as it
   does when no runtime is running yet. The runtime then sees one OpenXR instance with one Vulkan instance, the pattern
   it always accepts. Every later call passes through unchanged.

   Fail-safe: the layer is loaded only when the launcher names it (XR_API_LAYER_PATH and XR_ENABLE_API_LAYERS in the
   game's own environment; the OpenXR loader ignores both in an elevated process). If the library cannot pin itself in
   memory (the loader unloads a layer between instance creations, so the "first call" would be forgotten), if the
   first instance enables no Vulkan extension, or if RETUBED_XR_LAYER_REFUSE_FIRST=0, nothing is refused and the start
   is as without the layer.

   Optional log: RETUBED_XR_LAYER_LOG=<file> appends one line per OpenXR instance and Vulkan call the layer sees
   (handles and results only), and a summary when an OpenXR instance ends: how many Vulkan instances the runtime was
   shown.

   Built without the C runtime and without the Windows headers (build_xr_layer.py): the few Windows and OpenXR
   declarations used are written out below, the OpenXR ones from the public specification (loader negotiation
   interface version 1). The DLL imports kernel32.dll only. */

typedef signed int int32_t;
typedef unsigned int uint32_t;
typedef unsigned long long uint64_t;
typedef unsigned long long uintptr_t;
typedef unsigned long long size_t;

/* ---- kernel32 ---- */
typedef int BOOL;
typedef unsigned long DWORD;
typedef void *HANDLE;
typedef struct { void *Ptr; } SRWLOCK;
typedef struct { unsigned short wYear, wMonth, wDayOfWeek, wDay, wHour, wMinute, wSecond, wMilliseconds; } SYSTEMTIME;
#define WINAPI __stdcall
#define IMPORT __declspec(dllimport)
IMPORT DWORD WINAPI GetEnvironmentVariableA(const char *, char *, DWORD);
IMPORT BOOL WINAPI GetModuleHandleExW(DWORD, const unsigned short *, void **);
IMPORT HANDLE WINAPI CreateFileA(const char *, DWORD, DWORD, void *, DWORD, DWORD, HANDLE);
IMPORT BOOL WINAPI WriteFile(HANDLE, const void *, DWORD, DWORD *, void *);
IMPORT BOOL WINAPI CloseHandle(HANDLE);
IMPORT void WINAPI GetLocalTime(SYSTEMTIME *);
IMPORT DWORD WINAPI GetCurrentProcessId(void);
IMPORT void WINAPI AcquireSRWLockExclusive(SRWLOCK *);
IMPORT void WINAPI ReleaseSRWLockExclusive(SRWLOCK *);
#define GET_MODULE_HANDLE_EX_FLAG_PIN 0x1
#define GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS 0x4
#define FILE_APPEND_DATA 0x4
#define FILE_SHARE_READ 0x1
#define FILE_SHARE_WRITE 0x2
#define OPEN_ALWAYS 4
#define FILE_ATTRIBUTE_NORMAL 0x80
#define INVALID_HANDLE_VALUE ((HANDLE)(intptr_t_neg1()))
static __inline uintptr_t intptr_t_neg1(void) { return ~(uintptr_t)0; }

/* the compiler may emit calls to these for structure copies and zeroing */
void *memset(void *d, int c, size_t n);
void *memcpy(void *d, const void *s, size_t n);
#pragma intrinsic(memset, memcpy)
#pragma function(memset, memcpy)
void *memset(void *d, int c, size_t n)
{
    unsigned char *p = (unsigned char *)d;
    while (n--) *p++ = (unsigned char)c;
    return d;
}
void *memcpy(void *d, const void *s, size_t n)
{
    unsigned char *p = (unsigned char *)d;
    const unsigned char *q = (const unsigned char *)s;
    while (n--) *p++ = *q++;
    return d;
}
static int str_eq(const char *a, const char *b)
{
    while (*a && *a == *b) a++, b++;
    return *a == *b;
}
static int starts_with(const char *a, const char *prefix)
{
    while (*prefix)
        if (*a++ != *prefix++) return 0;
    return 1;
}

BOOL WINAPI DllEntry(void *module, DWORD reason, void *reserved)
{
    (void)module; (void)reason; (void)reserved;
    return 1;
}

/* ---- OpenXR ---- */
typedef int32_t XrResult;
typedef uint64_t XrVersion;
typedef uint64_t XrSystemId;
typedef struct XrInstance_T *XrInstance;
typedef void *VkHandle;   /* VkInstance, VkPhysicalDevice, VkDevice: dispatchable handles are pointers */
typedef void (*PFN_xrVoidFunction)(void);
typedef XrResult (*PFN_xrGetInstanceProcAddr)(XrInstance, const char *, PFN_xrVoidFunction *);

#define XR_SUCCESS 0
#define XR_ERROR_VALIDATION_FAILURE (-1)
#define XR_ERROR_INITIALIZATION_FAILED (-6)
#define XR_ERROR_FUNCTION_UNSUPPORTED (-7)
#define XR_ERROR_HANDLE_INVALID (-12)
#define XR_ERROR_RUNTIME_UNAVAILABLE (-51)
#define XR_MAKE_VERSION(a, b, c) ((((uint64_t)(a) & 0xffff) << 48) | (((uint64_t)(b) & 0xffff) << 32) | ((uint64_t)(c) & 0xffffffff))

typedef struct XrApplicationInfo {
    char applicationName[128];
    uint32_t applicationVersion;
    char engineName[128];
    uint32_t engineVersion;
    XrVersion apiVersion;
} XrApplicationInfo;

typedef struct XrInstanceCreateInfo {
    int32_t type;
    const void *next;
    uint64_t createFlags;
    XrApplicationInfo applicationInfo;
    uint32_t enabledApiLayerCount;
    const char *const *enabledApiLayerNames;
    uint32_t enabledExtensionCount;
    const char *const *enabledExtensionNames;
} XrInstanceCreateInfo;

typedef struct XrVulkanGraphicsDeviceGetInfoKHR {
    int32_t type;
    const void *next;
    XrSystemId systemId;
    VkHandle vulkanInstance;
} XrVulkanGraphicsDeviceGetInfoKHR;

enum { LIS_LOADER_INFO = 1, LIS_API_LAYER_REQUEST = 2, LIS_API_LAYER_CREATE_INFO = 4, LIS_API_LAYER_NEXT_INFO = 5 };

struct XrApiLayerCreateInfo;
typedef XrResult (*PFN_xrCreateApiLayerInstance)(const XrInstanceCreateInfo *, const struct XrApiLayerCreateInfo *, XrInstance *);

typedef struct XrApiLayerNextInfo {
    int32_t structType;
    uint32_t structVersion;
    size_t structSize;
    char layerName[256];
    PFN_xrGetInstanceProcAddr nextGetInstanceProcAddr;
    PFN_xrCreateApiLayerInstance nextCreateApiLayerInstance;
    struct XrApiLayerNextInfo *next;
} XrApiLayerNextInfo;

typedef struct XrApiLayerCreateInfo {
    int32_t structType;
    uint32_t structVersion;
    size_t structSize;
    void *loaderInstance;
    char settings_file_location[512];
    XrApiLayerNextInfo *nextInfo;
} XrApiLayerCreateInfo;

typedef struct XrNegotiateLoaderInfo {
    int32_t structType;
    uint32_t structVersion;
    size_t structSize;
    uint32_t minInterfaceVersion;
    uint32_t maxInterfaceVersion;
    XrVersion minApiVersion;
    XrVersion maxApiVersion;
} XrNegotiateLoaderInfo;

typedef struct XrNegotiateApiLayerRequest {
    int32_t structType;
    uint32_t structVersion;
    size_t structSize;
    uint32_t layerInterfaceVersion;
    XrVersion layerApiVersion;
    PFN_xrGetInstanceProcAddr getInstanceProcAddr;
    PFN_xrCreateApiLayerInstance createApiLayerInstance;
} XrNegotiateApiLayerRequest;

typedef XrResult (*PFN_xrDestroyInstance)(XrInstance);
typedef XrResult (*PFN_xrCreateVulkanInstanceKHR)(XrInstance, const void *, VkHandle *, int32_t *);
typedef XrResult (*PFN_xrCreateVulkanDeviceKHR)(XrInstance, const void *, VkHandle *, int32_t *);
typedef XrResult (*PFN_xrGetVulkanGraphicsDevice2KHR)(XrInstance, const XrVulkanGraphicsDeviceGetInfoKHR *, VkHandle *);
typedef XrResult (*PFN_xrGetVulkanGraphicsDeviceKHR)(XrInstance, XrSystemId, VkHandle, VkHandle *);

#define LAYER_NAME "XR_APILAYER_RETUBED_vulkan_start"
#define MAX_INSTANCES 16
#define MAX_VK 8

typedef struct Entry {
    XrInstance handle;
    int serial;
    PFN_xrGetInstanceProcAddr nextGipa;
    PFN_xrDestroyInstance destroyInstance;
    PFN_xrCreateVulkanInstanceKHR createVulkanInstance;
    PFN_xrCreateVulkanDeviceKHR createVulkanDevice;
    PFN_xrGetVulkanGraphicsDevice2KHR getGraphicsDevice2;
    PFN_xrGetVulkanGraphicsDeviceKHR getGraphicsDevice;
    int deviceAsks, deviceFails, vkCount;
    VkHandle vk[MAX_VK];
} Entry;

/* Process state. The library pins itself, so this outlives the loader's unloads between instance creations. */
static SRWLOCK g_lock;
static Entry g_entries[MAX_INSTANCES];
static PFN_xrGetInstanceProcAddr g_lastNextGipa;
static int g_firstSeen, g_pinned = -1, g_serial;

/* ---- log: a line is built from pieces, then appended to RETUBED_XR_LAYER_LOG ---- */
typedef struct Line { char b[1024]; size_t n; } Line;

static void put(Line *l, const char *s)
{
    while (s && *s && l->n < sizeof l->b - 3) l->b[l->n++] = *s++;
}
static void put_int(Line *l, long long v, int width)
{
    char t[24];
    int k = 0, neg = v < 0;
    unsigned long long u = neg ? (unsigned long long)(-(v + 1)) + 1 : (unsigned long long)v;
    do t[k++] = (char)('0' + u % 10), u /= 10; while (u);
    while (k < width) t[k++] = '0';
    if (neg) put(l, "-");
    while (k) { char c[2] = {t[--k], 0}; put(l, c); }
}
static void put_ptr(Line *l, const void *p)
{
    static const char hex[] = "0123456789ABCDEF";
    uintptr_t v = (uintptr_t)p;
    char c[17];
    for (int i = 15; i >= 0; i--, v >>= 4) c[i] = hex[v & 15];
    c[16] = 0;
    put(l, c);
}
static void line_start(Line *l)
{
    SYSTEMTIME t;
    GetLocalTime(&t);
    l->n = 0;
    put_int(l, t.wHour, 2); put(l, ":"); put_int(l, t.wMinute, 2); put(l, ":"); put_int(l, t.wSecond, 2);
    put(l, "."); put_int(l, t.wMilliseconds, 3); put(l, " ["); put_int(l, GetCurrentProcessId(), 0); put(l, "] ");
}
static void line_end(Line *l)
{
    char path[1024];
    DWORD n = GetEnvironmentVariableA("RETUBED_XR_LAYER_LOG", path, sizeof path);
    if (n == 0 || n >= sizeof path) return;
    l->b[l->n++] = '\r';
    l->b[l->n++] = '\n';
    HANDLE h = CreateFileA(path, FILE_APPEND_DATA, FILE_SHARE_READ | FILE_SHARE_WRITE, 0, OPEN_ALWAYS,
                           FILE_ATTRIBUTE_NORMAL, 0);
    if (h == INVALID_HANDLE_VALUE) return;
    DWORD w;
    WriteFile(h, l->b, (DWORD)l->n, &w, 0);
    CloseHandle(h);
}
static void log_call(int serial, const char *what, const void *vk, XrResult r, const char *outName, const void *out)
{
    Line l;
    line_start(&l);
    put(&l, "OpenXR instance #"); put_int(&l, serial, 0); put(&l, ": "); put(&l, what);
    if (vk) { put(&l, "(VkInstance "); put_ptr(&l, vk); put(&l, ")"); }
    put(&l, " -> "); put_int(&l, r, 0);
    if (outName) { put(&l, ", "); put(&l, outName); put(&l, " "); put_ptr(&l, out); }
    line_end(&l);
}

/* ---- state helpers ---- */
static int pin_self(void)
{
    if (g_pinned < 0) {
        void *m;
        g_pinned = GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN,
                                      (const unsigned short *)(void *)&pin_self, &m) ? 1 : 0;
    }
    return g_pinned;
}

static int refuse_wanted(void)
{
    char v[8];
    DWORD n = GetEnvironmentVariableA("RETUBED_XR_LAYER_REFUSE_FIRST", v, sizeof v);
    return !(n > 0 && n < sizeof v && v[0] == '0');
}

static Entry *find(XrInstance h)   /* call with g_lock held */
{
    if (!h) return 0;
    for (int i = 0; i < MAX_INSTANCES; i++)
        if (g_entries[i].handle == h) return &g_entries[i];
    return 0;
}

static Entry snapshot(XrInstance h, int *found)
{
    Entry e;
    memset(&e, 0, sizeof e);
    AcquireSRWLockExclusive(&g_lock);
    Entry *p = find(h);
    if (p) e = *p;
    ReleaseSRWLockExclusive(&g_lock);
    *found = p != 0;
    return e;
}

static int wants_vulkan(const XrInstanceCreateInfo *info)
{
    if (!info || !info->enabledExtensionNames) return 0;
    for (uint32_t i = 0; i < info->enabledExtensionCount; i++) {
        const char *x = info->enabledExtensionNames[i];
        if (x && starts_with(x, "XR_KHR_vulkan_enable")) return 1;
    }
    return 0;
}

static void log_extensions(const XrInstanceCreateInfo *info)
{
    Line l;
    line_start(&l);
    put(&l, "  extensions:");
    int any = 0;
    for (uint32_t i = 0; info && info->enabledExtensionNames && i < info->enabledExtensionCount; i++)
        if (info->enabledExtensionNames[i]) { put(&l, " "); put(&l, info->enabledExtensionNames[i]); any = 1; }
    if (!any) put(&l, " (none)");
    line_end(&l);
}

/* ---- wrapped calls: pass through, note what the runtime was shown ---- */

static XrResult layer_xrDestroyInstance(XrInstance instance)
{
    int found;
    Entry e = snapshot(instance, &found);
    if (!found || !e.destroyInstance) return XR_ERROR_HANDLE_INVALID;
    XrResult r = e.destroyInstance(instance);
    Line l;
    line_start(&l);
    put(&l, "OpenXR instance #"); put_int(&l, e.serial, 0); put(&l, " ended ("); put_int(&l, r, 0);
    put(&l, "): the graphics device was asked "); put_int(&l, e.deviceAsks, 0); put(&l, " time(s), ");
    put_int(&l, e.deviceFails, 0); put(&l, " refused, with "); put_int(&l, e.vkCount, 0);
    put(&l, " Vulkan instance(s)");
    line_end(&l);
    AcquireSRWLockExclusive(&g_lock);
    Entry *p = find(instance);
    if (p) memset(p, 0, sizeof *p);
    ReleaseSRWLockExclusive(&g_lock);
    return r;
}

static void note_vk(XrInstance instance, VkHandle vk, int failed)
{
    AcquireSRWLockExclusive(&g_lock);
    Entry *p = find(instance);
    if (p) {
        p->deviceAsks++;
        if (failed) p->deviceFails++;
        int known = 0;
        for (int i = 0; i < p->vkCount && i < MAX_VK; i++)
            if (p->vk[i] == vk) known = 1;
        if (!known) {
            if (p->vkCount < MAX_VK) p->vk[p->vkCount] = vk;
            p->vkCount++;
        }
    }
    ReleaseSRWLockExclusive(&g_lock);
}

static XrResult layer_xrCreateVulkanInstanceKHR(XrInstance instance, const void *ci, VkHandle *vk, int32_t *vr)
{
    int found;
    Entry e = snapshot(instance, &found);
    if (!found || !e.createVulkanInstance) return XR_ERROR_FUNCTION_UNSUPPORTED;
    XrResult r = e.createVulkanInstance(instance, ci, vk, vr);
    log_call(e.serial, "xrCreateVulkanInstanceKHR", 0, r, "VkInstance", (r == XR_SUCCESS && vk) ? *vk : 0);
    return r;
}

static XrResult layer_xrCreateVulkanDeviceKHR(XrInstance instance, const void *ci, VkHandle *dev, int32_t *vr)
{
    int found;
    Entry e = snapshot(instance, &found);
    if (!found || !e.createVulkanDevice) return XR_ERROR_FUNCTION_UNSUPPORTED;
    XrResult r = e.createVulkanDevice(instance, ci, dev, vr);
    log_call(e.serial, "xrCreateVulkanDeviceKHR", 0, r, "VkDevice", (r == XR_SUCCESS && dev) ? *dev : 0);
    return r;
}

static XrResult layer_xrGetVulkanGraphicsDevice2KHR(XrInstance instance, const XrVulkanGraphicsDeviceGetInfoKHR *gi,
                                                    VkHandle *pd)
{
    int found;
    Entry e = snapshot(instance, &found);
    if (!found || !e.getGraphicsDevice2) return XR_ERROR_FUNCTION_UNSUPPORTED;
    XrResult r = e.getGraphicsDevice2(instance, gi, pd);
    VkHandle vk = gi ? gi->vulkanInstance : 0;
    note_vk(instance, vk, r != XR_SUCCESS);
    log_call(e.serial, "xrGetVulkanGraphicsDevice2KHR", vk, r, "physical device", (r == XR_SUCCESS && pd) ? *pd : 0);
    return r;
}

static XrResult layer_xrGetVulkanGraphicsDeviceKHR(XrInstance instance, XrSystemId sys, VkHandle vk, VkHandle *pd)
{
    int found;
    Entry e = snapshot(instance, &found);
    if (!found || !e.getGraphicsDevice) return XR_ERROR_FUNCTION_UNSUPPORTED;
    XrResult r = e.getGraphicsDevice(instance, sys, vk, pd);
    note_vk(instance, vk, r != XR_SUCCESS);
    log_call(e.serial, "xrGetVulkanGraphicsDeviceKHR", vk, r, "physical device", (r == XR_SUCCESS && pd) ? *pd : 0);
    return r;
}

/* ---- loader interface ---- */

static XrResult layer_xrGetInstanceProcAddr(XrInstance instance, const char *name, PFN_xrVoidFunction *fn);

typedef struct Wrapped { const char *name; PFN_xrVoidFunction wrapper; int slot; } Wrapped;
enum { SLOT_DESTROY, SLOT_CREATE_VK_INSTANCE, SLOT_CREATE_VK_DEVICE, SLOT_DEVICE2, SLOT_DEVICE1 };
static const Wrapped WRAPPED[] = {
    {"xrDestroyInstance", (PFN_xrVoidFunction)layer_xrDestroyInstance, SLOT_DESTROY},
    {"xrCreateVulkanInstanceKHR", (PFN_xrVoidFunction)layer_xrCreateVulkanInstanceKHR, SLOT_CREATE_VK_INSTANCE},
    {"xrCreateVulkanDeviceKHR", (PFN_xrVoidFunction)layer_xrCreateVulkanDeviceKHR, SLOT_CREATE_VK_DEVICE},
    {"xrGetVulkanGraphicsDevice2KHR", (PFN_xrVoidFunction)layer_xrGetVulkanGraphicsDevice2KHR, SLOT_DEVICE2},
    {"xrGetVulkanGraphicsDeviceKHR", (PFN_xrVoidFunction)layer_xrGetVulkanGraphicsDeviceKHR, SLOT_DEVICE1},
};

static void set_slot(Entry *p, int slot, PFN_xrVoidFunction fn)
{
    switch (slot) {
    case SLOT_DESTROY: p->destroyInstance = (PFN_xrDestroyInstance)fn; break;
    case SLOT_CREATE_VK_INSTANCE: p->createVulkanInstance = (PFN_xrCreateVulkanInstanceKHR)fn; break;
    case SLOT_CREATE_VK_DEVICE: p->createVulkanDevice = (PFN_xrCreateVulkanDeviceKHR)fn; break;
    case SLOT_DEVICE2: p->getGraphicsDevice2 = (PFN_xrGetVulkanGraphicsDevice2KHR)fn; break;
    default: p->getGraphicsDevice = (PFN_xrGetVulkanGraphicsDeviceKHR)fn; break;
    }
}

static XrResult layer_xrGetInstanceProcAddr(XrInstance instance, const char *name, PFN_xrVoidFunction *fn)
{
    if (!name || !fn) return XR_ERROR_VALIDATION_FAILURE;
    if (str_eq(name, "xrGetInstanceProcAddr")) {
        *fn = (PFN_xrVoidFunction)layer_xrGetInstanceProcAddr;
        return XR_SUCCESS;
    }
    int found;
    Entry e = snapshot(instance, &found);
    PFN_xrGetInstanceProcAddr next = found ? e.nextGipa : g_lastNextGipa;
    if (!next) {
        *fn = 0;
        return XR_ERROR_HANDLE_INVALID;
    }
    XrResult r = next(instance, name, fn);
    if (r != XR_SUCCESS || !*fn || !found) return r;
    for (int i = 0; i < (int)(sizeof WRAPPED / sizeof WRAPPED[0]); i++) {
        if (!str_eq(name, WRAPPED[i].name)) continue;
        AcquireSRWLockExclusive(&g_lock);
        Entry *p = find(instance);
        if (p) set_slot(p, WRAPPED[i].slot, *fn);
        ReleaseSRWLockExclusive(&g_lock);
        if (p) *fn = WRAPPED[i].wrapper;
        break;
    }
    return r;
}

static XrResult layer_xrCreateApiLayerInstance(const XrInstanceCreateInfo *info, const XrApiLayerCreateInfo *li,
                                               XrInstance *instance)
{
    if (!li || li->structType != LIS_API_LAYER_CREATE_INFO || !li->nextInfo ||
        li->nextInfo->structType != LIS_API_LAYER_NEXT_INFO || !li->nextInfo->nextCreateApiLayerInstance ||
        !li->nextInfo->nextGetInstanceProcAddr || !instance)
        return XR_ERROR_INITIALIZATION_FAILED;

    AcquireSRWLockExclusive(&g_lock);
    int first = !g_firstSeen;
    g_firstSeen = 1;
    int pinned = pin_self();
    ReleaseSRWLockExclusive(&g_lock);

    if (first) {
        int vulkan = wants_vulkan(info), wanted = refuse_wanted();
        Line l;
        line_start(&l);
        put(&l, "first OpenXR instance of the process: Vulkan "); put(&l, vulkan ? "yes" : "no");
        put(&l, ", pinned "); put(&l, pinned ? "yes" : "no");
        put(&l, ", refusal "); put(&l, wanted ? "on" : "off (RETUBED_XR_LAYER_REFUSE_FIRST=0)");
        line_end(&l);
        log_extensions(info);
        if (vulkan && pinned && wanted) {
            line_start(&l);
            put(&l, "refused (XR_ERROR_RUNTIME_UNAVAILABLE) without reaching the runtime: the Vulkan detection pass "
                    "runs without OpenXR, the real Vulkan start makes the OpenXR instance");
            line_end(&l);
            *instance = 0;
            return XR_ERROR_RUNTIME_UNAVAILABLE;
        }
    }

    XrApiLayerCreateInfo down = *li;   /* the next layer or the runtime gets the rest of the chain */
    down.nextInfo = li->nextInfo->next;
    XrResult r = li->nextInfo->nextCreateApiLayerInstance(info, &down, instance);
    Line l;
    if (r != XR_SUCCESS) {
        line_start(&l); put(&l, "xrCreateInstance -> "); put_int(&l, r, 0); line_end(&l);
        return r;
    }
    AcquireSRWLockExclusive(&g_lock);
    g_lastNextGipa = li->nextInfo->nextGetInstanceProcAddr;
    Entry *p = 0;
    for (int i = 0; i < MAX_INSTANCES && !p; i++)
        if (!g_entries[i].handle) p = &g_entries[i];
    int serial = ++g_serial;
    if (p) {
        memset(p, 0, sizeof *p);
        p->handle = *instance;
        p->serial = serial;
        p->nextGipa = li->nextInfo->nextGetInstanceProcAddr;
    }
    ReleaseSRWLockExclusive(&g_lock);
    line_start(&l);
    put(&l, "OpenXR instance #"); put_int(&l, serial, 0); put(&l, " created ("); put_ptr(&l, *instance); put(&l, ")");
    if (!p) put(&l, ", not followed (table full)");
    line_end(&l);
    if (!first) log_extensions(info);
    return r;
}

__declspec(dllexport) XrResult xrNegotiateLoaderApiLayerInterface(const XrNegotiateLoaderInfo *loaderInfo,
                                                                  const char *layerName,
                                                                  XrNegotiateApiLayerRequest *req)
{
    if (!loaderInfo || !req || loaderInfo->structType != LIS_LOADER_INFO ||
        loaderInfo->structSize != sizeof(XrNegotiateLoaderInfo) || req->structType != LIS_API_LAYER_REQUEST ||
        req->structSize != sizeof(XrNegotiateApiLayerRequest) || loaderInfo->minInterfaceVersion > 1 ||
        loaderInfo->maxInterfaceVersion < 1)
        return XR_ERROR_INITIALIZATION_FAILED;
    if (layerName && !str_eq(layerName, LAYER_NAME)) return XR_ERROR_INITIALIZATION_FAILED;
    XrVersion v = XR_MAKE_VERSION(1, 0, 0);
    if (v < loaderInfo->minApiVersion) v = loaderInfo->minApiVersion;
    if (v > loaderInfo->maxApiVersion) v = loaderInfo->maxApiVersion;
    req->layerInterfaceVersion = 1;
    req->layerApiVersion = v;
    req->getInstanceProcAddr = layer_xrGetInstanceProcAddr;
    req->createApiLayerInstance = layer_xrCreateApiLayerInstance;
    return XR_SUCCESS;
}
