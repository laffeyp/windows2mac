#include <windows.h>
/* Sprint 387, judge 2 of docs/design-host-requests-off-the-runtime-word-2026-11-26.md (card 1, with VirtualQuery
 * alone): every host request made from two vCPUs at once gets its own answer. Each vCPU makes its requests on its own
 * transport page; a host that read or answered a request on another vCPU's page would give a thread another's answer,
 * or none. Run on one vCPU and two by crates/w2m_vm/tests/run_loop.rs.
 *
 * The main thread and a worker each take a region of their own size from VirtualAlloc (64 KB and 192 KB, so no answer
 * of one fits the other's question) and make QUERIES VirtualQuery calls on it, the i-th at page i modulo the region's
 * pages, each into a buffer cleared first. Windows answers a committed private region's page with BaseAddress that
 * page, AllocationBase the region's base, RegionSize the bytes from that page to the region's end, State MEM_COMMIT and
 * Protect PAGE_READWRITE ("BaseAddress: A pointer to the base address of the region of pages", "RegionSize: The size of
 * the region beginning at the base address in which all pages have identical attributes", Microsoft Learn,
 * MEMORY_BASIC_INFORMATION; VirtualQuery returns the bytes written, 48). An answer that differs in any of these, or a
 * return other than 48, is wrong. The worker is made first and the main thread queries at once, so on two vCPUs both
 * threads' requests run side by side. Each thread's count of wrong answers is printed, and the run ends with code 0. */
#define QUERIES 100000

static void line(const char *s) {
    DWORD n = 0, w;
    while (s[n]) n++;
    WriteFile(GetStdHandle(STD_OUTPUT_HANDLE), s, n, &w, NULL);
}
static char *put(char *p, unsigned long v) {
    char t[24];
    int k = 0;
    do { t[k++] = (char)('0' + v % 10); v /= 10; } while (v);
    while (k) *p++ = t[--k];
    return p;
}
static char *text(char *p, const char *s) {
    while (*s) *p++ = *s++;
    return p;
}

/* The wrong answers among QUERIES calls on a region of `size` bytes of this thread's own. */
static unsigned long ask(SIZE_T size) {
    char *base = (char *)VirtualAlloc(NULL, size, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    if (!base) return QUERIES + 1;
    SIZE_T pages = size / 4096;
    unsigned long wrong = 0;
    for (unsigned long i = 0; i < QUERIES; i++) {
        SIZE_T off = (i % pages) * 4096;
        volatile MEMORY_BASIC_INFORMATION m;
        m.BaseAddress = NULL;
        m.AllocationBase = NULL;
        m.RegionSize = 0;
        m.State = 0;
        m.Protect = 0;
        SIZE_T n = VirtualQuery(base + off, (PMEMORY_BASIC_INFORMATION)&m, sizeof m);
        if (n != sizeof m || m.BaseAddress != base + off || m.AllocationBase != base || m.RegionSize != size - off ||
            m.State != MEM_COMMIT || m.Protect != PAGE_READWRITE)
            wrong++;
    }
    return wrong;
}

static volatile unsigned long worker_wrong;
static DWORD WINAPI worker(LPVOID p) {
    (void)p;
    worker_wrong = ask(192 * 1024);
    return 0;
}

void start(void) {
    HANDLE t = CreateThread(NULL, 0, worker, NULL, 0, NULL);
    unsigned long main_wrong = ask(64 * 1024);
    WaitForSingleObject(t, INFINITE);
    char s[128], *p = s;
    p = text(p, "main: wrong ");
    p = put(p, main_wrong);
    p = text(p, " of ");
    p = put(p, QUERIES);
    p = text(p, "\nworker: wrong ");
    p = put(p, worker_wrong);
    p = text(p, " of ");
    p = put(p, QUERIES);
    p = text(p, "\n");
    *p = 0;
    line(s);
    ExitProcess(0);
}
