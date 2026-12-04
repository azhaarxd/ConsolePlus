// ConsolePlusBlackWindow.asi: gives GTA III and Vice City a black window background.
//
// Both games register their main window class with no background brush. Under Wine
// that window shows white from the moment it opens until the game draws its first
// frame (forever, if the intro movie never finishes). This plugin is loaded by the
// Ultimate ASI Loader before the window class is registered and changes the class's
// background brush from none to the stock black brush. It only patches when the
// instruction bytes are exactly the ones expected for the 1.0 executables, and does
// nothing otherwise.
//
// Build (no CRT):
//   llvm-dlltool -m i386 -d kernel32.def -l kernel32.lib -k
//   llvm-dlltool -m i386 -d gdi32.def -l gdi32.lib -k
//   clang --target=i686-pc-windows-msvc -O2 -fno-builtin -ffreestanding -c ConsolePlusBlackWindow.c
//   lld-link /dll /nodefaultlib /entry:DllMain /safeseh:no /out:ConsolePlusBlackWindow.asi \
//     ConsolePlusBlackWindow.o kernel32.lib gdi32.lib

typedef int BOOL;
typedef unsigned long DWORD;
typedef void *HANDLE;

__declspec(dllimport) BOOL __stdcall VirtualProtect(void *address, unsigned long size, DWORD protect, DWORD *old);
__declspec(dllimport) HANDLE __stdcall GetStockObject(int object);
__declspec(dllimport) BOOL __stdcall FlushInstructionCache(HANDLE process, const void *address, unsigned long size);
__declspec(dllimport) HANDLE __stdcall GetCurrentProcess(void);

#define BLACK_BRUSH 4
#define PAGE_EXECUTE_READWRITE 0x40

struct site {
  unsigned long address; // start of the "mov dword ptr [esp+N], 0" that sets hbrBackground
  unsigned char length;  // instruction length; the imm32 is its last four bytes
  unsigned char bytes[11];
};

static const struct site sites[] = {
  // gta3.exe 1.0: mov dword ptr [esp+0x20], 0
  {0x580e91, 8, {0xc7, 0x44, 0x24, 0x20, 0, 0, 0, 0}},
  // gta-vc.exe 1.0: mov dword ptr [esp+0xb8], 0
  {0x5ffb84, 11, {0xc7, 0x84, 0x24, 0xb8, 0x00, 0x00, 0x00, 0, 0, 0, 0}},
};

static int readable_text(unsigned long address) {
  // Both addresses lie inside the .text section of their own game; the PE header at
  // 0x400000 tells us whether this process is one of those games.
  const unsigned char *mz = (const unsigned char *)0x400000;
  if (mz[0] != 'M' || mz[1] != 'Z') return 0;
  unsigned long pe = *(const unsigned long *)(0x400000 + 0x3c);
  const unsigned char *header = (const unsigned char *)(0x400000 + pe);
  if (header[0] != 'P' || header[1] != 'E') return 0;
  unsigned long image_size = *(const unsigned long *)(header + 24 + 56);
  return address + 16 < 0x400000 + image_size;
}

static void patch(void) {
  for (unsigned i = 0; i < sizeof(sites) / sizeof(sites[0]); i++) {
    const struct site *s = &sites[i];
    if (!readable_text(s->address)) continue;
    volatile unsigned char *code = (volatile unsigned char *)s->address;
    int match = 1;
    for (unsigned k = 0; k < s->length; k++) {
      if (code[k] != s->bytes[k]) { match = 0; break; }
    }
    if (!match) continue;
    DWORD old;
    if (!VirtualProtect((void *)s->address, s->length, PAGE_EXECUTE_READWRITE, &old)) continue;
    *(volatile unsigned long *)(s->address + s->length - 4) = (unsigned long)GetStockObject(BLACK_BRUSH);
    VirtualProtect((void *)s->address, s->length, old, &old);
    FlushInstructionCache(GetCurrentProcess(), (const void *)s->address, s->length);
    return;
  }
}

BOOL __stdcall DllMain(HANDLE instance, DWORD reason, void *reserved) {
  (void)instance;
  (void)reserved;
  if (reason == 1) patch(); // DLL_PROCESS_ATTACH
  return 1;
}
