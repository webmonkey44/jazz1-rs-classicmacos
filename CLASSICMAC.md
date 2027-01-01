# Classic Mac OS port (jazz1-rs-classicmacos)

This fork runs the JJ1 Rust port on Mac OS 7 to 9: 68k, PowerPC and
Carbon. It is also the test load for the Rust support in Retro68
(webmonkey44/Retro68, branch rust). The game's behaviour is known to
the last frame, so a fault in the compiler or the runtime shows up
quickly.

## Building

The Mac build needs the Rust-enabled Retro68
(https://github.com/webmonkey44/Retro68, branch rust), checked out and
built next to this repository as ../Retro68. The desktop build
(cargo build --release) needs nothing extra and is the same as
upstream's.

Configure src/classicmac/app with a Retro68 toolchain file, e.g.

    cmake src/classicmac/app -DCMAKE_TOOLCHAIN_FILE=<toolchain>/m68k-apple-macos/cmake/retro68.toolchain.cmake
    make

Put Jazz.bin (MacBinary) in the folder with the game files. The
game writes "jazz log" there (set TRACE in front.rs for keys and
speed).

## Status

Checked against the desktop build frame by frame (test mode, below):

| Build   | Tested on                              | Frames equal | Speed      |
|---------|----------------------------------------|--------------|------------|
| 68k     | Basilisk II, Quadra 650 ROM, OS 7.6    | 4550         | too slow   |
| PowerPC | SheepShaver, 9500 ROM, OS 7.6          | 7349         | full speed |
| Carbon  | QEMU mac99, OS 9.1 with CarbonLib      | 7000         | full speed |

68k is too slow to use on most Macs: the intro keeps up on a 68040,
menus and gameplay do not. No sound yet on any of them.

Test mode: put an empty file "jazz test" in the game folder. The DOS
clock then starts as in the desktop's headless runs, and every frame's
hash goes to "jazz frames", in the format of the desktop's
--frame-hashes. With `start_at = 1 1` in Saves/jazz.cfg on both sides
the files must be equal.

It found three Retro68 bugs so far (far branches, Elf2Mac data
alignment, __sync_* argument sizes); see Rust/HISTORY.md in Retro68.

## Plan

1. Measure what the game really needs. The emulated PC RAM is 64 MB
   today; the Mac build gets only what the game touches.
2. Split out SDL2. baseline gets an `sdl` feature (on by default);
   the Mac build turns it off, together with libloading, threads and
   the debug tools.
3. A small `macstd` crate stands in for std on the Mac: fs on the
   File Manager, time on TickCount/Microseconds, env always empty,
   HashMap from hashbrown, println to a log file. The game code keeps
   its `std::` paths (`extern crate macstd as std`).
4. A native frontend, in place of SDL2:
   - video: 320x200 8-bit GWorld, Palette Manager colours, CopyBits
     into the window, 2x when the screen is large enough;
   - sound: Sound Manager double buffer fed from the SB model;
   - input: Event Manager key events turned into PC scancodes;
   - pacing: Microseconds, where present, else TickCount.
5. Build all three ways (68k, PPC, Carbon) with Retro68's
   rust_staticlib. Test in Basilisk II, SheepShaver and the OS 9 VM
   against the Linux build (logic-frame hashes).

## Memory

The Mac build must fit a normal partition. Steps, in order:

- RAM_SIZE from the measured peak, not 64 MB.
- No read map, coverage or trace buffers in the Mac build.
- Game data read on demand where the original did.
- Audio at 11 or 22 kHz mono on slow machines.

## Rules

- Game files (JAZZ.EXE and data) come from the user's own copy, as on
  the other platforms. Nothing of the game ships.
- Changes outside the Mac parts stay small, so the fork can merge
  back.
