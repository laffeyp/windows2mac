#include <windows.h>
/* Sprint 385 (reviewer-4's forty-fourth review, taken into card 370 and resumed in card 385): the APC queue's delivery,
 * w2m only, run on one vCPU and two by crates/w2m_vm/tests/run_loop.rs.
 *
 * Part A, the wait's end order: a worker parks in WaitForSingleObjectEx(an event never set, INFINITE, TRUE); the main
 * thread queues APC 1 to it, whose routine queues 2 and 3 to its own thread and makes an unalertable 20 ms wait on the
 * same event. The wait's state is cleared before the routines run, so that inner wait times out (258); were the outer
 * wait's INFINITE deadline left in the thread's scratch, the inner wait would read it and never end, and the run would
 * stop as a deadlock. The routines run in FIFO order, 1 2 3, all in the one alertable wait ("An alertable function will
 * return only after all APC entries have been processed", Microsoft Learn, Using a Waitable Timer with an Asynchronous
 * Procedure Call), and only then does the wait return WAIT_IO_COMPLETION (192), with three calls made.
 *
 * Part B, the flood: the main thread queues 10,000 APCs, data 0 to 9,999, to a worker that loops in
 * WaitForSingleObjectEx(the event, INFINITE, TRUE) until every one has run. On two vCPUs the two threads run on their
 * own, so each QueueUserAPC races the worker's check of its queue and its park. Every APC must run once, in the order
 * queued (each routine's data the one after the last), and every wait must return 192. At most 32 are outstanding at
 * once, the main thread yielding by Sleep(0) while 32 are: w2m's queue holds 64 entries and stops the run by name past
 * them, where Windows has no stated limit. A queued APC lost between the worker's check and its park leaves it waiting
 * with no deadline: the run stops as a deadlock. */
#define FLOOD 10000
#define WINDOW 32

static HANDLE never;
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

/* Part A */
static volatile LONG a_calls, a_order;
static volatile DWORD a_inner;
static void CALLBACK a_note(ULONG_PTR data) {
    a_calls++;
    a_order = a_order * 10 + (LONG)data;
}
static void CALLBACK a_first(ULONG_PTR data) {
    a_note(data);
    QueueUserAPC(a_note, GetCurrentThread(), 2);
    QueueUserAPC(a_note, GetCurrentThread(), 3);
    a_inner = WaitForSingleObject(never, 20);
}
static volatile DWORD a_wait, a_calls_at_return;
static volatile LONG a_parked;
static DWORD WINAPI a_worker(LPVOID p) {
    (void)p;
    a_parked = 1;
    a_wait = WaitForSingleObjectEx(never, INFINITE, TRUE);
    a_calls_at_return = (DWORD)a_calls;
    return 0;
}

/* Part C, an alertable sleep begun with nothing queued (Sprint 385, at grading): a worker in SleepEx(5000, TRUE) gets one
 * APC queued after it is asleep; "If an APC is queued to the thread (QueueUserAPC), the function returns when either
 * the time-out period has elapsed or when the APC function is called" (Microsoft Learn, SleepEx): the routine runs and
 * the sleep answers WAIT_IO_COMPLETION (192) well before its 5000 ms, here under 1000 by QueryPerformanceCounter. */
static volatile LONG c_asleep, c_calls;
static volatile DWORD c_ret = 7, c_early;
static void CALLBACK c_note(ULONG_PTR data) {
    (void)data;
    c_calls++;
}
static DWORD WINAPI c_worker(LPVOID p) {
    (void)p;
    LARGE_INTEGER f, a, b;
    QueryPerformanceFrequency(&f);
    QueryPerformanceCounter(&a);
    c_asleep = 1;
    c_ret = SleepEx(5000, TRUE);
    QueryPerformanceCounter(&b);
    c_early = (b.QuadPart - a.QuadPart) * 1000 / f.QuadPart < 1000;
    return 0;
}

/* Part B */
static volatile LONG b_delivered, b_out_of_order, b_not_192, b_waits;
static void CALLBACK b_note(ULONG_PTR data) {
    if ((LONG)data != b_delivered) b_out_of_order++;
    b_delivered++;
}
static DWORD WINAPI b_worker(LPVOID p) {
    (void)p;
    while (b_delivered < FLOOD) {
        if (WaitForSingleObjectEx(never, INFINITE, TRUE) != WAIT_IO_COMPLETION) b_not_192++;
        b_waits++;
    }
    return 0;
}

void start(void) {
    never = CreateEventA(NULL, TRUE, FALSE, NULL);
    char out[256], *p = out;

    HANDLE w = CreateThread(NULL, 0, a_worker, NULL, 0, NULL);
    while (!a_parked) Sleep(0);
    Sleep(50);                                     /* the worker parked in its wait */
    QueueUserAPC(a_first, w, 1);
    WaitForSingleObject(w, INFINITE);
    CloseHandle(w);
    p = text(p, "end: order ");
    p = put(p, (unsigned long)a_order);
    p = text(p, " inner ");
    p = put(p, a_inner);
    p = text(p, " wait ");
    p = put(p, a_wait);
    p = text(p, " calls ");
    p = put(p, a_calls_at_return);
    p = text(p, "\n");
    *p = 0;
    line(out);                                     /* part A's line now: a fault in B leaves it printed */
    p = out;

    w = CreateThread(NULL, 0, c_worker, NULL, 0, NULL);
    while (!c_asleep) Sleep(0);
    Sleep(50);                                     /* the worker asleep, nothing queued to it */
    QueueUserAPC(c_note, w, 1);
    WaitForSingleObject(w, INFINITE);
    CloseHandle(w);
    p = text(p, "sleep: ");
    p = put(p, c_ret);
    p = text(p, " calls ");
    p = put(p, (unsigned long)c_calls);
    p = text(p, " early ");
    p = put(p, c_early);
    p = text(p, "\n");
    *p = 0;
    line(out);
    p = out;

    w = CreateThread(NULL, 0, b_worker, NULL, 0, NULL);
    LONG failed = 0;
    for (LONG i = 0; i < FLOOD; i++) {
        while (i - b_delivered >= WINDOW) Sleep(0);
        if (!QueueUserAPC(b_note, w, (ULONG_PTR)i)) failed++;
    }
    WaitForSingleObject(w, INFINITE);
    CloseHandle(w);
    p = text(p, "flood: delivered ");
    p = put(p, (unsigned long)b_delivered);
    p = text(p, " out_of_order ");
    p = put(p, (unsigned long)b_out_of_order);
    p = text(p, " not_192 ");
    p = put(p, (unsigned long)b_not_192);
    p = text(p, " queue_failed ");
    p = put(p, (unsigned long)failed);
    p = text(p, "\n");
    *p = 0;
    line(out);
    ExitProcess(0);
}
