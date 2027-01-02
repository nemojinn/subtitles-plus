// Stand-in for ViceHook.dll: the calls Subtitles Plus makes, on top of a copy of the
// game's subtitle box (three places, a timer each, new lines push out old ones).
#include <windows.h>
#include <stdint.h>
#include <string.h>
#include <stdio.h>
#define API __declspec(dllexport)
typedef struct { const char *text; uint32_t pad, id; int32_t left; uint32_t more; } Place; // 0x18 bytes
static uint8_t queue[0x100];
static Place *place = (Place *)(queue + 0x30); // id at 0x3c, 0x54, 0x6c
static char texts[4096][512]; static uint32_t next_id = 1;
static void (*script)(void); static void *main_fiber, *script_fiber; static int in_script;
static uint32_t add(const char *t, int ms) {
    if (place[2].id) memmove(place, place + 1, 2 * sizeof *place), memset(place + 2, 0, sizeof *place);
    int i = 0; while (place[i].id) i++;
    uint32_t id = next_id++; strcpy(texts[id & 4095], t);
    place[i].text = texts[id & 4095]; place[i].id = id; place[i].left = ms; return id; }
static void drop(int i) { for (; i < 2; i++) place[i] = place[i + 1]; memset(place + 2, 0, sizeof *place); }
#ifndef OLD
API uint32_t hudSubtitle(const char *t, int ms) {
#ifdef REFUSE
    static int calls; if (calls++ >= 2) return 0; // as VISE does after a fault
#endif
    size_t n = t ? strlen(t) : 0; if (!in_script || !n || n > 511 || ms < 1 || ms > 30000) return 0;
    for (size_t i = 0; i < n; i++) if ((uint8_t)t[i] < 0x20 || t[i] == 0x7f) return 0;
    if (!MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, t, -1, 0, 0)) return 0;
    return add(t, ms); }
API int hudSubtitleClear(uint32_t id) { if (in_script && id) for (int i = 0; i < 3; i++) if (place[i].id == id) { drop(i); return 1; } return 0; }
#endif
API void showNotification(const char *t) { printf("        note: %s\n", t); }
#ifndef OLD
API int createTextureFromPixels(const uint32_t *pixels, int w, int h) { // and keeps it, to look at
    static int made; char name[32]; sprintf(name, "card-%d.ppm", ++made); FILE *f = fopen(name, "wb"); if (f) { fprintf(f, "P6 %d %d 255\n", w, h);
        for (int i = 0; i < w * h; i++) { uint32_t p = pixels[i], a = 255 - (p >> 24), back[3] = {70, 100, 120}; for (int c = 0; c < 3; c++) fputc((p >> (16 - 8 * c) & 255) + back[c] * a / 255, f); } fclose(f); }
    printf("        card %d: %d x %d\n", made, w, h); return made; }
API void drawImage(int id, float x, float y, float w, float h, float opacity) { static float last; if (in_script && opacity != last) printf("        card %d at %.4f %.3f, %.4f x %.3f, opacity %.2f\n", id, x, y, w, h, opacity); last = opacity; }
API void releaseTexture(int id) { printf("        card %d is gone\n", id); }
#endif
API void scriptWait(uint32_t ms) { (void)ms; in_script = 0; SwitchToFiber(main_fiber); in_script = 1; }
static void CALLBACK run(void *x) { (void)x; in_script = 1; script(); for (;;) scriptWait(0); }
API void scriptRegister(HMODULE m, void (*f)(void)) { (void)m; script = f; }
static uint32_t language = 0x8659ed8; static uint64_t cells[16], asked; // the hash of "en"
API void nativeInit(uint64_t id) { asked = in_script ? id : 0; }
API uint64_t *nativeCall(void) { memset(cells, 0, sizeof cells); cells[0] = asked == 0x397ca033246e825aull ? 0xabcd00000000ull | language : 0; return cells; }
// For the fake game only.
API void testLanguage(uint32_t hash) { language = hash; }
API void *testQueue(void) { return queue; }
API uint32_t testLine(const char *t, int ms) { return add(t, ms); }
API void testFrame(int ms) { // one frame of the game's thread
    if (!main_fiber) main_fiber = ConvertThreadToFiber(0);
    if (script && !script_fiber) script_fiber = CreateFiber(0x10000, run, 0);
    if (script_fiber) SwitchToFiber(script_fiber);
    for (int i = 0; i < 3; i++) if (place[i].id && (place[i].left -= ms) <= 0) drop(i--); }
