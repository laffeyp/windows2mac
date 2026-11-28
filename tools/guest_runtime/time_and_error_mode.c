// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright (C) 2026 Peter Laffey
/* time_and_error_mode.c — local time, time conversions, the error mode (Sprint 046, family "time and error
 * mode").
 *
 * contracts/windows.time.local_and_error_mode 0.4.0 records the laptop (Sprint 384; 0.3.0 the runners, which keep
 * UTC and answer TIME_ZONE_ID_UNKNOWN with every bias zero):
 *   - the zone Pacific: GetLocalTime seven or eight hours behind GetSystemTime; GetTimeZoneInformation answers bias
 *     480, daylight bias -60, standard from November and daylight from March, "Pacific Standard Time" and "Pacific
 *     Daylight Time", standard (1) or daylight (2) by the date, and sets the last error to 0
 *   - SystemTimeToFileTime and FileTimeToSystemTime convert exactly (2026-10-10 13:45:30.125 is
 *     134361135301250000; FILETIME 0 is 1601-01-01, a Monday); a month of 13, February 31, or a FILETIME of
 *     2^63 or more: FALSE, ERROR_INVALID_PARAMETER; success leaves the last error
 *   - the error mode a process starts with is its parent's: 0x8003 under the job's cmd, 0 for a child
 *     whose parent set 0 (the Steam-like start); SetErrorMode returns the old mode and sets the new
 * w2m keeps the laptop's zone by the rule below, on its own clock (the instruction clock's 2026-10-12 in the batch run
 * on one vCPU, daylight; the wall clock elsewhere). The start mode decides the first error mode: 0x8003 for the
 * console start, 0 for the GUI start.
 */
#include "runtime.h"

typedef unsigned short u16;

#define ERROR_INVALID_PARAMETER 87u
#define TICKS_PER_DAY 864000000000ull           /* 100 ns units */

static void set_error(u32 code) { w2m_teb()->last_error_value = code; }

static int leap(u32 y) { return (y % 4 == 0 && y % 100 != 0) || y % 400 == 0; }

static u32 month_days(u32 y, u32 m) {
    static const u8 days[12] = {31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31};
    return days[m - 1] + (m == 2 && leap(y));
}

/* Days from 1601-01-01 to y-m-d. */
static u64 days_since_1601(u32 y, u32 m, u32 d) {
    u64 days = 0;
    u32 years = y - 1601;
    days += (u64)years * 365 + years / 4 - years / 100 + years / 400;
    for (u32 i = 1; i < m; i++) days += month_days(y, i);
    return days + d - 1;
}

static void to_systemtime(u64 t, u16 *st) {
    u64 days = t / TICKS_PER_DAY, rest = t % TICKS_PER_DAY;
    u32 y = 1601;
    for (;;) {
        u32 n = 365 + leap(y);
        if (days < n) break;
        days -= n;
        y++;
    }
    u32 m = 1;
    while (days >= month_days(y, m)) days -= month_days(y, m++);
    st[0] = (u16)y;
    st[1] = (u16)m;
    st[2] = (u16)((days_since_1601(y, m, (u32)days + 1) + 1) % 7);   /* 1601-01-01 was a Monday */
    st[3] = (u16)(days + 1);
    st[4] = (u16)(rest / 36000000000ull);
    st[5] = (u16)(rest / 600000000ull % 60);
    st[6] = (u16)(rest / 10000000ull % 60);
    st[7] = (u16)(rest / 10000ull % 1000);
}

static void now_systemtime(u64 out) { to_systemtime(w2m_filetime_now(), (u16 *)out); }

W2M_VOID u64 k32_GetSystemTime(u64 out) { now_systemtime(out); return w2m_logged(W2M_API_GetSystemTime, out, 0); }

/* The laptop's zone, Pacific (Sprint 384; contracts/windows.time.local_and_error_mode 0.4.0, the rows time_zone and
 * time_zone.names of lap-20261013T231059422Z-136bec80-180 and -181): Bias 480 minutes, StandardBias 0, DaylightBias
 * -60, StandardDate in November and DaylightDate in March, the names "Pacific Standard Time" and "Pacific Daylight
 * Time". The rows give the months; the day and the hour are the United States' rule, 15 U.S.C. 260a(a): daylight time
 * from 2 a.m. on the second Sunday of March to 2 a.m. on the first Sunday of November, local time. Written in
 * TIME_ZONE_INFORMATION's day-in-month form (Microsoft Learn, TIME_ZONE_INFORMATION): wYear 0, wDayOfWeek 0 (Sunday),
 * wDay the occurrence (2 in March, 1 in November), wHour 2. */
#define ZONE_BIAS 480                                           /* minutes: UTC = local + bias */
#define DAYLIGHT_BIAS (-60)
#define TICKS_PER_MINUTE 600000000ull
static const char STANDARD_NAME[] = "Pacific Standard Time";
static const char DAYLIGHT_NAME[] = "Pacific Daylight Time";

/* The day of month of month m's n-th Sunday in year y (1601-01-01, day 0, a Monday). */
static u32 nth_sunday(u32 y, u32 m, u32 n) {
    u32 first = (u32)((days_since_1601(y, m, 1) + 1) % 7);     /* 0 Sunday */
    return 1 + (7 - first) % 7 + 7 * (n - 1);
}

/* Whether daylight time is in effect at the UTC instant t: from 2:00 standard time, 10:00 UTC, on the second Sunday of
 * March of t's year to 2:00 daylight time, 09:00 UTC, on its first Sunday of November. */
static int daylight_at(u64 t) {
    u16 st[8];
    to_systemtime(t, st);
    u32 y = st[0];
    u64 start = days_since_1601(y, 3, nth_sunday(y, 3, 2)) * TICKS_PER_DAY + (u64)(2 * 60 + ZONE_BIAS) * TICKS_PER_MINUTE;
    u64 end = days_since_1601(y, 11, nth_sunday(y, 11, 1)) * TICKS_PER_DAY +
              (u64)(2 * 60 + ZONE_BIAS + DAYLIGHT_BIAS) * TICKS_PER_MINUTE;
    return t >= start && t < end;
}

/* The minutes UTC is ahead of local time at the UTC instant t. */
static u64 bias_at(u64 t) { return (u64)(ZONE_BIAS + (daylight_at(t) ? DAYLIGHT_BIAS : 0)); }

/* The local time, the system time less the bias in effect (the laptop's row local_time: not within a second of the
 * system time). */
W2M_VOID u64 k32_GetLocalTime(u64 out) {
    u64 now = w2m_filetime_now();
    to_systemtime(now - bias_at(now) * TICKS_PER_MINUTE, (u16 *)out);
    return w2m_logged(W2M_API_GetLocalTime, out, 0);
}

static void put_date(u8 *p, u16 month, u16 occurrence) {        /* a SYSTEMTIME in day-in-month form, at 02:00 */
    u16 *d = (u16 *)p;
    d[1] = month;
    d[3] = occurrence;
    d[4] = 2;
}

/* TIME_ZONE_ID_DAYLIGHT (2) when w2m's clock is in the daylight range, else TIME_ZONE_ID_STANDARD (1) (Microsoft Learn,
 * GetTimeZoneInformation: "The system is operating in the range covered by the DaylightDate member"); the laptop's
 * runs of 2026-10-14 answer 2, those of 2026-11-28 1. The last error 0, as both machines set it. */
u64 k32_GetTimeZoneInformation(u64 tz) {
    u8 *p = (u8 *)tz;
    for (int i = 0; i < 172; i++) p[i] = 0;                    /* TIME_ZONE_INFORMATION: 172 bytes */
    *(u32 *)p = ZONE_BIAS;                                      /* Bias at 0 */
    for (int i = 0; STANDARD_NAME[i]; i++) ((u16 *)(p + 4))[i] = (u16)STANDARD_NAME[i];   /* StandardName at 4 */
    put_date(p + 68, 11, 1);                                    /* StandardDate at 68; StandardBias at 84, 0 */
    for (int i = 0; DAYLIGHT_NAME[i]; i++) ((u16 *)(p + 88))[i] = (u16)DAYLIGHT_NAME[i];  /* DaylightName at 88 */
    put_date(p + 152, 3, 2);                                    /* DaylightDate at 152 */
    *(u32 *)(p + 168) = (u32)DAYLIGHT_BIAS;                     /* DaylightBias at 168 */
    set_error(0);
    return w2m_logged(W2M_API_GetTimeZoneInformation, tz, daylight_at(w2m_filetime_now()) ? 2 : 1);
}

/* A SYSTEMTIME as 100 ns ticks since 1601; 0 for a date or time out of range (wDayOfWeek is not read). */
static int ticks_of(const u16 *t, u64 *v) {
    u32 y = t[0], m = t[1], d = t[3];
    if (y < 1601 || y > 30827 || m < 1 || m > 12 || d < 1 || d > month_days(y, m) || t[4] > 23 || t[5] > 59 ||
        t[6] > 59 || t[7] > 999)
        return 0;
    *v = days_since_1601(y, m, d) * TICKS_PER_DAY + (u64)t[4] * 36000000000ull + (u64)t[5] * 600000000ull +
         (u64)t[6] * 10000000ull + (u64)t[7] * 10000ull;
    return 1;
}

u64 k32_SystemTimeToFileTime(u64 st, u64 ft) {
    u64 v;
    if (!ticks_of((const u16 *)st, &v)) {
        set_error(ERROR_INVALID_PARAMETER);
        return w2m_logged(W2M_API_SystemTimeToFileTime, st, 0);
    }
    *(u32 *)ft = (u32)v;
    *(u32 *)(ft + 4) = (u32)(v >> 32);
    return w2m_logged(W2M_API_SystemTimeToFileTime, st, 1);
}

u64 k32_FileTimeToSystemTime(u64 ft, u64 st) {
    u64 v = (u64)*(u32 *)ft | (u64)*(u32 *)(ft + 4) << 32;
    if (v >> 63) {
        set_error(ERROR_INVALID_PARAMETER);
        return w2m_logged(W2M_API_FileTimeToSystemTime, ft, 0);
    }
    to_systemtime(v, (u16 *)st);
    return w2m_logged(W2M_API_FileTimeToSystemTime, ft, 1);
}

static u32 error_mode;
static int error_mode_ready;

static u32 current_error_mode(void) {
    if (!error_mode_ready) {
        error_mode_ready = 1;
        const u64 *inherit = (const u64 *)W2M_INHERIT_VA;  /* a child inherits its parent's (Sprint 055) */
        if (inherit[511] == 1 && inherit[510]) error_mode = (u32)(inherit[510] - 1);
        else error_mode = *(const volatile u64 *)(W2M_MONITOR_DATA_VA + W2M_START_MODE_OFF) == 1 ? 0 : 0x8003;
    }
    return error_mode;
}

u32 w2m_error_mode(void) { return current_error_mode(); }

u64 k32_GetErrorMode(void) { return w2m_logged(W2M_API_GetErrorMode, 0, current_error_mode()); }

u64 k32_SetErrorMode(u64 mode) {
    u32 old = current_error_mode();
    error_mode = (u32)mode;
    return w2m_logged(W2M_API_SetErrorMode, (u32)mode, old);
}

/* SystemTimeToTzSpecificLocalTime(lpTimeZoneInformation, lpUniversalTime, lpLocalTime) for the active zone (NULL, the
 * game's only form; contracts/windows.locale.locale, Sprint 049): the universal time less the bias in effect at that
 * time, with wDayOfWeek computed (Microsoft Learn: NULL uses "the currently active time zone", and the function "takes
 * into account whether daylight saving time (DST) is in effect for the local time to which the system time is to be
 * converted"; the laptop's rows, Sprint 384: 2026-10-11 06:51 UTC to 2026-10-10 23:51, 2024-02-29 12:00 to 04:00). A
 * time out of range, or one whose local time falls before 1601 (row local.first_day), is ERROR_INVALID_PARAMETER with
 * nothing written; success leaves the last error. The current rule serves every year, as the rows show it for 2024,
 * 2026 and 30827; an explicit zone is not in the rows. */
u64 k32_SystemTimeToTzSpecificLocalTime(u64 tz, u64 in, u64 out) {
    if (tz) w2m_unimplemented(W2M_API_SystemTimeToTzSpecificLocalTime, tz);
    u64 v;
    if (!ticks_of((const u16 *)in, &v) || v < bias_at(v) * TICKS_PER_MINUTE) {
        set_error(ERROR_INVALID_PARAMETER);
        return w2m_logged(W2M_API_SystemTimeToTzSpecificLocalTime, in, 0);
    }
    to_systemtime(v - bias_at(v) * TICKS_PER_MINUTE, (u16 *)out);
    return w2m_logged(W2M_API_SystemTimeToTzSpecificLocalTime, in, 1);
}
