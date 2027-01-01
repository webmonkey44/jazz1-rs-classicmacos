/* glue.c -- what macstd needs from C: calls that return records, or
 * that only C can make simply. Only 32-bit values cross to Rust. */
#include <Timer.h>
#include <OSUtils.h>
#include <Events.h>

void macstd_microseconds(unsigned long *hi, unsigned long *lo)
{
    UnsignedWide t;

    Microseconds(&t);
    *hi = t.hi;
    *lo = t.lo;
}

unsigned long macstd_datetime(void)
{
    unsigned long s;

    GetDateTime(&s);
    return s;
}

/* Let other programs run for a moment (used while the game waits). */
void macstd_yield(void)
{
    EventRecord ev;

    EventAvail(0, &ev);
}
