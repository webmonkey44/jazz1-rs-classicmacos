/* main.c -- Toolbox start-up, then the game (src/lib.rs). */
#include <Quickdraw.h>
#include <Fonts.h>
#include <Windows.h>
#include <Menus.h>
#include <TextEdit.h>
#include <Dialogs.h>
#include <MacMemory.h>

int rust_main(void);


int main(void)
{
#if !TARGET_API_MAC_CARBON
    /* a big stack for the game's call chains, then the whole heap */
    SetApplLimit((Ptr)((char *)GetApplLimit() - 512 * 1024));
    MaxApplZone();
    InitGraf(&qd.thePort);
    InitFonts();
    InitWindows();
    InitMenus();
    TEInit();
    InitDialogs(NULL);
#endif
    InitCursor();
    return rust_main();
}
