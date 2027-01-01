/* prof.c -- a sampling profiler for the 68k build (JAZZ_MAC_PROFILE).
 *
 * A Time Manager task runs every millisecond. Mac programs on 68k run
 * in supervisor mode on one stack, so the interrupt's exception frame
 * is on the stack above the task's own frame; its PC is the sample
 * (68020 and up: the frame is found by its format/vector word). The
 * first code address above the frame is kept too, most often the
 * caller. prof_dump writes the pairs, as offsets from the start of
 * the code, to "jazz profile". Map them with nm.
 */
#include <Timer.h>
#include <Files.h>

#if defined(JAZZ_MAC_PROFILE) && !defined(__POWERPC__)

#define MAX_SAMPLES (256 * 1024)

extern char _stext[], _etext[];

static TMTask task;
static unsigned long samples[MAX_SAMPLES];
static volatile unsigned long count;
static volatile char running;

/* inlined into tick: its own return address would be the first hit */
static inline __attribute__((always_inline)) void take(void)
{
    unsigned short *w, *wend;
    unsigned long *sp, *end;
    unsigned long lo = (unsigned long)_stext, hi = (unsigned long)_etext;
    unsigned long pc = 0xFFFFFFFF, caller = 0xFFFFFFFF, v;

    if (count + 2 > MAX_SAMPLES)
        return;
    /* above tick's frame: past the saved A6 and the return address */
    w = (unsigned short *)__builtin_frame_address(0) + 4;
    /* the interrupt's exception frame (68020 and up, format 0): SR, PC,
       then the format/vector word of an autovector (0x64 to 0x7C) */
    for (wend = w + 256; w < wend; w++) {
        if (w[3] >= 0x0064 && w[3] <= 0x007C && !(w[3] & 3)) {
            v = (unsigned long)w[1] << 16 | w[2];
            if (v >= lo && v < hi && !(v & 1)) {
                pc = v - lo;
                break;
            }
        }
    }
    if (pc == 0xFFFFFFFF)
        return;
    /* the first code address above the frame: most often the caller */
    for (sp = (unsigned long *)(w + 4), end = sp + 1024; sp < end; sp = (unsigned long *)((unsigned short *)sp + 1)) {
        if (*sp >= lo && *sp < hi && !(*sp & 1)) {
            caller = *sp - lo;
            break;
        }
    }
    samples[count] = pc;
    samples[count + 1] = caller;
    count += 2;
}

/* Called by the Time Manager with A1 = the task. */
static pascal void tick(void)
{
    if (!running)
        return;
    take();
    PrimeTime((QElemPtr)&task, 1);
}

void prof_start(void)
{
    task.tmAddr = NewTimerUPP((TimerProcPtr)tick);
    task.tmWakeUp = 0;
    task.tmReserved = 0;
    InsXTime((QElemPtr)&task);
    running = 1;
    PrimeTime((QElemPtr)&task, 1);
}

void prof_stop(void)
{
    if (running) {
        running = 0;
        RmvTime((QElemPtr)&task);
    }
}

void prof_dump(void)
{
    FSSpec spec;
    short ref;
    long len = count * 4;

    FSMakeFSSpec(0, 0, "\p:jazz profile", &spec);
    FSpCreate(&spec, 'ttxt', 'BINA', 0);
    if (FSpOpenDF(&spec, fsRdWrPerm, &ref))
        return;
    SetEOF(ref, 0);
    FSWrite(ref, &len, (void *)samples);
    FSClose(ref);
    FlushVol(NULL, spec.vRefNum);
}

#else

void prof_start(void) {}
void prof_stop(void) {}
void prof_dump(void) {}

#endif
