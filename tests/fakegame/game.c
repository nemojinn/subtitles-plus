// Stand-in for Vodka and GTA VI 1.0.2.1: an image with the right stamp and the
// few globals the mod reads, a radio and people who send made-up packets through
// the import slot, videos that open and close through three more, and a script
// of things to do while they play.
#include <windows.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#pragma pack(push, 1)
typedef struct { uint32_t kind, stream, seq, opt; uint64_t ctx; float r, p; uint32_t ff, fc, ilen; const uint8_t *in; uint32_t olen; uint8_t *out; } Cmd;
#pragma pack(pop)
typedef int(WINAPI *Enqueue)(void *, const void *, uint32_t *);
enum { IMAGE = 0x0b06d000, SLOT = 0x06794158 };
static uint8_t *img; static volatile LONG calls, sent, changed;
__declspec(noinline) int WINAPI real_enqueue(void *h, const void *c, uint32_t *t) { (void)h; (void)c; InterlockedIncrement(&calls); if (t) *t = 77; return 0x1234; }
// Tequila's native version instead: four jumps in the game's code to functions of its own, and nobody should use the slot.
typedef struct { const uint8_t *packet; uint64_t bytes; uint32_t _10; int32_t stream; uint32_t _18[2], drop; uint8_t channels; } Request;
static int native; static uint8_t *object; static const uint32_t OPUS[4] = {0x04ee9920, 0x00048390, 0x04f20900, 0x04f20ad0};
__declspec(noinline) int WINAPI not_native(void *h, const void *c, uint32_t *t) { (void)h; (void)c; (void)t; puts("XApuEnqueueCommand, WHICH NOBODY SHOULD CALL"); return 1; }
__declspec(noinline) uint8_t WINAPI native_begin(uint8_t *o, uint32_t format, uint32_t channels, uint32_t rate) { *(int32_t *)(o + 0x5b58) = (int32_t)format; if (channels != 2 || rate != 48000) changed++; InterlockedIncrement(&calls); return 1; }
__declspec(noinline) void WINAPI native_stream(uint8_t *o) { if (o != object) changed++; InterlockedIncrement(&calls); }
__declspec(noinline) void WINAPI native_decode(const Request *r) { if (r->bytes != 14 || r->drop != 9 || r->channels != 2) changed++; InterlockedIncrement(&calls); }
static void make_native(void) { // two sections more, and the jumps by way of a page nearby
    *(uint16_t *)(img + 0x86) = 1; *(uint16_t *)(img + 0x94) = 0xf0; if (*getenv("NATIVE") == '1') memcpy(img + 0x188, ".pcdata", 8); if (*getenv("NATIVE") != '3') *(uint32_t *)(img + 0xd0) += 0x6000; object = calloc(1, 0x6000);
    void *ours[4] = {native_begin, native_stream, native_stream, native_decode}; DWORD old;
    for (int i = 0; i < 4; i++) { uint8_t *relay = img + 0x2000 + i * 16, *at = img + OPUS[i]; memcpy(relay, "\xff\x25\0\0\0\0", 6); memcpy(relay + 6, &ours[i], 8);
        memset(at, 0xcc, 10); *at = 0xe9; *(int32_t *)(at + 1) = (int32_t)(relay - (at + 5)); }
    for (int i = 0; i < 4; i++) VirtualProtect(img + OPUS[i], 10, PAGE_EXECUTE_READ, &old); // two share a page
    VirtualProtect(img + 0x2000, 64, PAGE_EXECUTE_READ, &old); }
static uint32_t begin(const char *s, size_t n) { uint32_t h = 0; for (; n--; s++) { h += (uint8_t)*s; h += h << 10; h ^= h >> 6; } return h; }
static uint32_t joaat(const char *s) { uint32_t h = begin(s, strlen(s)); h += h << 3; h ^= h >> 11; return h + (h << 15); }
#define G64(rva) (*(volatile uint64_t *)(img + (rva)))
static uint8_t *manager, *tracks[2]; static uint64_t list[2]; static double t0;
static double now(void) { LARGE_INTEGER c, f; QueryPerformanceCounter(&c); QueryPerformanceFrequency(&f); return (double)c.QuadPart / f.QuadPart; }

static uint8_t *station(const char *name) { // one object per station, like the game
    static uint8_t *all[32]; static char names[32][40]; int i = 0;
    for (; all[i]; i++) if (!strcmp(names[i], name)) return all[i];
    all[i] = calloc(1, 0x800); strcpy(names[i], name); uint8_t *info = calloc(1, 64);
    *(uint32_t *)(info + 8) = joaat(name); *(uint8_t **)(all[i] + 0x360) = info;
    *(uint64_t **)(all[i] + 0x18) = list; return all[i]; }
static uint8_t *taxi, *taxi_radio; // laid out the way 0x144fd45c0 looks up a vehicle's radio
static void tune(const char *name) { /* at the wheel */ *(uint8_t **)(manager + 0xf60) = name ? station(name) : 0; *(uint8_t **)(manager + 0xf90) = name ? taxi : 0; manager[0x1000] = name != 0; }

static void build_taxi(void) {
    enum { NUMBER = 0x123, WORDS = 0x14, ROW = 7, ROW_SIZE = 0x90, PLACE = 5, ITEM = 0x18 };
    taxi = calloc(1, 0x100); *(uint32_t *)(taxi + 0x9c) = 2 << 17 | NUMBER;
    uint16_t *rows = calloc(NUMBER + 1, WORDS * 2); rows[NUMBER * WORDS + 9] = ROW; G64(0x0abbdff0) = (uint64_t)rows; *(uint32_t *)(img + 0x0abbdfe4) = WORDS;
    uint8_t *table = calloc(1, 0x100), *data = calloc(ROW + 1, ROW_SIZE), *parts = calloc(1, 0x200);
    G64(0x0abbe000) = (uint64_t)table; *(uint8_t **)(table + 0x90) = data; *(uint64_t *)(table + 0x98) = ROW_SIZE; *(uint8_t **)(data + ROW * ROW_SIZE + 0x28) = parts;
    uint8_t **methods = calloc(1, 0x200); *(uint8_t ***)parts = methods; methods[0x160 / 8] = img + 0x04e6da50;
    static uint32_t extras[] = {0x11111111, 1, 0x6e24e5b7, PLACE, 0x7fffffff, 2}; uint8_t *l = parts + 0x1b0; l[0x46] = 8; *(uint16_t *)(l + 0x20) = 3; *(uint32_t **)(l + 0x18) = extras;
    uint8_t *pool = calloc(1, 0x40), *items = calloc(PLACE + 1, ITEM), *extra = calloc(1, 0x500); uint32_t *states = calloc(PLACE + 1, 4); states[PLACE] = 0x40000001;
    G64(0x0758fc30) = (uint64_t)pool; *(uint8_t **)pool = items; *(uint32_t *)(pool + 8) = ITEM; *(uint32_t **)(pool + 0x28) = states; *(uint32_t *)(pool + 0x30) = 0x40000000;
    *(uint8_t **)(items + PLACE * ITEM) = extra; taxi_radio = extra + 0x70; }
static void (*own_lookup)(uint32_t *); // the game's own, if we were given an image to take it from
static void ride(const char *name, int on) { // the tuned station stays empty for a passenger
    tune(0); *(uint8_t **)(manager + 0xf90) = name ? taxi : 0; *(uint8_t **)(taxi_radio + 0x1c0) = name ? station(name) : 0; manager[0x1000] = on;
    if (own_lookup) { uint32_t h = 0, want = name && *(uint32_t *)(taxi + 0x9c) ? joaat(name) : 0; own_lookup(&h); printf("%7.2f the game's own code finds %#010x, %s\n", now() - t0, h, h == want ? "right" : "WRONG"); } }
static void borrow_code(const char *exe) { // .text holds nothing we read, and the lookup is the same at any address
    FILE *f = fopen(exe, "rb"); uint8_t head[0x1000]; if (!f || fread(head, 1, sizeof head, f) != sizeof head) { puts("no image"); exit(4); }
    uint8_t *pe = head + *(uint32_t *)(head + 0x3c), *text = pe + 24 + *(uint16_t *)(pe + 20); uint32_t *t = (uint32_t *)(text + 8), old;
    fseek(f, t[3], SEEK_SET); if (memcmp(text, ".text", 5) || fread(img + t[1], 1, t[2], f) != t[2]) { puts("odd image"); exit(4); }
    fclose(f); VirtualProtect(img + t[1], t[2], PAGE_EXECUTE_READWRITE, (DWORD *)&old); own_lookup = (void *)(img + 0x04c07ee0); }

static void playing(const char *name, double seconds, uint32_t hash) { // the station's own idea of its track
    uint8_t *s = station(name), *t = tracks[0]; *(uint32_t *)(s + 0x14) = seconds > 0; *(uint32_t *)(t + 0x54) = 5; *(double *)(t + 0x350) = seconds;
    static uint8_t info[2][64]; *(uint32_t *)(info[1] + 8) = hash; *(uint8_t **)(t + 0x2f0) = info[0]; *(uint8_t **)(t + 0x2f8) = info[1]; }

enum { WHEN = 0x0abbef40, GROUP_WHEN = 0x0aa31a7c, OUR_GROUP = 3, WAITS = 0x0ab45d40 }; // the game's clocks, in ms: for its texts, and for each group of sounds
static double played, due; // they stand still with the pause menu; and when something last began that has a text
static uint32_t clock_ms(void) { return 5000 + (uint32_t)(played * 1000); }
static double song; static float *song_clock; // how far along a song is, if the game says so
static void clocks(double passed) { played += passed; song += passed; if (song_clock) *song_clock = song; *(uint32_t *)(img + WHEN) = clock_ms(); *(uint32_t *)(img + GROUP_WHEN + OUR_GROUP * 0x20) = clock_ms() + 90000; }

static void letters(uint8_t *at, const char *text) { // up to 15 of them are kept in place
    size_t n = strlen(text); memset(at, 0, 16); if (n < 16) { memcpy(at, text, n); at[15] = 0x80 | n; } else { *(const char **)at = text; *(uint16_t *)(at + 8) = n; } }
enum { ENTRY = 0x70, BIN = 0x10 + 16 * ENTRY, BINS = 2, WISHES = 16 * BINS, SPEECH = 0x5bee, VIDEO = 0xb5ee7624, NOTHING = 0x1ffff, HELD_BACK = 50 };
static uint32_t (*line)(const char *, int); static uint8_t bins[BINS * BIN]; static const char *boxes[WISHES]; static uint32_t texts_asked = 8000, numbers[8];
static struct { void *vtable; struct { uint32_t fit, count, *numbers; } lists[5]; uint32_t bins, count; uint8_t *table; } up = {.lists[3] = {8, 0, numbers}, .bins = BINS, .table = bins}; // what is on screen, by how much it matters, and what it would like to have there
static uint8_t *full(int i) { return bins + i / 16 * BIN + i % 16; } // 0x80 if there's nothing
static uint8_t *wish(int i) { return bins + i / 16 * BIN + 0x10 + i % 16 * ENTRY; }
static uint32_t ask(const char *text, uint32_t kind, uint32_t from, uint32_t length, const char *box) { // 0x141419460; box is what it looks like on screen, or nothing if it's too quiet for that
    int i = texts_asked % WISHES; while (*full(i) != 0x80) i = (i + 7) % WISHES; *full(i) = i; boxes[i] = box; uint8_t *w = wish(i); memset(w, 0, ENTRY); letters(w + 0x20, text);
    *(uint32_t *)w = *(uint32_t *)(w + 0x44) = ++texts_asked; *(uint32_t *)(w + 0x38) = kind; *(uint32_t *)(w + 0x3c) = from; *(uint32_t *)(w + 0x58) = length; *(uint32_t *)(w + 0x64) = clock_ms(); return texts_asked; }
static uint8_t *queue;
static void show_wishes(void) { // 0x145211fd0 and 0x142aac040, once per frame
    for (int i = 0; i < WISHES; i++) { uint8_t *w = wish(i); uint32_t since = clock_ms() - *(uint32_t *)(w + 0x64), length = *(uint32_t *)(w + 0x58), *n = &up.lists[3].count; if (*full(i) == 0x80) continue;
        if (since >= length) { *full(i) = 0x80; for (uint32_t k = 0; k < *n; k++) if (numbers[k] == *(uint32_t *)w) numbers[k] = numbers[--*n]; }
        else if (boxes[i] && since > HELD_BACK) { numbers[(*n)++] = *(uint32_t *)w; line(boxes[i], length - since); *(uint32_t *)(w + 0x48) = ((uint32_t *)queue)[15]; for (int k = 1; k < 3; k++) if (((uint32_t *)queue)[15 + 6 * k]) *(uint32_t *)(w + 0x48) = ((uint32_t *)queue)[15 + 6 * k]; boxes[i] = 0; } } }

enum { RADIOS = 4, PEOPLE = 40, STREAMS = RADIOS + PEOPLE };
typedef struct { int clip, at, on; double next; uint32_t seq; int end; } Radio; static Radio radios[STREAMS];
static void send_packet(int i) { Radio *r = &radios[i]; uint8_t p[12] = {r->clip == 373 ? 0xf8 : 0xfc}; /* mono or stereo */ *(uint32_t *)(p + 1) = r->at++; *(uint32_t *)(p + 5) = r->clip;
    if (native) { uint8_t with[14] = {12}; memcpy(with + 2, p, 12); Request q = {with, 14, 0, 40 + i, {0}, 9, 2}; r->seq++; ((void(WINAPI *)(const Request *))(img + OPUS[3]))(&q); sent++; r->next += r->clip > 3000 ? .03 : .02; return; }
    Cmd c = {0}; c.kind = 3; c.stream = 40 + i; c.seq = r->seq++; c.in = p; c.ilen = sizeof p; uint32_t t = 0;
    int v = ((Enqueue)G64(SLOT))((void *)0x77, &c, &t); sent++; if (v != 0x1234 || t != 77) changed++; r->next += r->clip > 3000 ? .03 : .02; /* the police radio is slower */ }
static void command(int i, int kind) {
    if (native) { sent += 2; if (((uint8_t(WINAPI *)(void *, uint32_t, uint32_t, uint32_t))(img + OPUS[0]))(object, 40 + i, 2, 48000) != 1) changed++; ((void(WINAPI *)(void *))(img + OPUS[kind == 5 ? 1 : 2]))(object); return; }
    Cmd c = {0}; c.kind = kind; c.stream = 40 + i; uint32_t t; ((Enqueue)G64(SLOT))((void *)0x77, &c, &t); sent++; }
static void play(int i, int clip, double from) { command(i, 5); radios[i] = (Radio){clip, (int)(from * 50), clip != 0, now(), 0, 0}; }

static const struct { int clip, packets; const char *name; } lines[] = {
#include "street.h"
}; // the lines of the street, from run.py
enum { PART = 0x2b8, SOUNDS = 3, CALLS = 3, MALE = 8, OFFICER = 1, MAN = 0, WOMAN = 1, COP = 2, LOOKS = 0x50, SOUND = 0x2c0, ALL_SOUNDS = PEOPLE * SOUNDS + CALLS };
static uint8_t *new_sound(uint8_t *voice) { // 0x14142d960: all of them come from one pool, whoever they are for
    static uint8_t items[(ALL_SOUNDS + 1) * SOUND]; static uint32_t states[ALL_SOUNDS + 1], used;
    if (!used) { uint8_t *pool = calloc(1, 0x40); G64(0x07bc85c8) = (uint64_t)pool; *(uint8_t **)pool = items; *(uint32_t *)(pool + 8) = SOUND; *(uint32_t *)(pool + 0xc) = ALL_SOUNDS + 1; *(uint32_t **)(pool + 0x28) = states; *(uint32_t *)(pool + 0x30) = 0x40000000; }
    used++; states[used] = 0x40000000 | used; uint8_t *sound = items + used * SOUND; *(uint8_t **)(sound + 0x1a8) = voice; return sound; }
enum { ROWS = 0x60 }; static uint8_t *law, *player;
static uint8_t *people, *peds[PEOPLE]; static uint32_t *there; // 0x145009180: the part of everybody that talks
static void build_people(void) {
    uint8_t *pool = calloc(1, 0x40); people = calloc(PEOPLE, PART); there = calloc(PEOPLE, 4); G64(0x099fb640) = (uint64_t)pool;
    *(uint8_t **)pool = people; *(uint32_t *)(pool + 8) = PART; *(uint32_t *)(pool + 0xc) = PEOPLE; *(uint32_t **)(pool + 0x28) = there; *(uint32_t *)(pool + 0x30) = 0x40000000;
    static uint16_t rows[(PEOPLE + 1) * ROWS]; static uint8_t looks[3 * LOOKS], table[0x4b0]; looks[MAN * LOOKS + 0x2b] = looks[COP * LOOKS + 0x2b] = MALE | 0x41; looks[WOMAN * LOOKS + 0x2b] = 0x41; looks[COP * LOOKS + 0x3c] = OFFICER;
    G64(0x0abbeed8) = (uint64_t)rows; *(uint32_t *)(img + 0x0abbeecc) = ROWS; G64(0x0abbeee8) = (uint64_t)table; *(uint8_t **)(table + 0x120) = looks; *(uint64_t *)(table + 0x128) = LOOKS;
    *(uint32_t *)(player + 0x9c) = 3 << 17 | PEOPLE; rows[PEOPLE * ROWS + 0x4a] = 1; law = calloc(2, 0xcd00); *(uint8_t **)(table + 0x4a0) = law; *(uint64_t *)(table + 0x4a8) = 0xcd00; // 0x144f68b80
    for (int i = 0; i < PEOPLE; i++) { peds[i] = calloc(1, 0x100); *(uint32_t *)(peds[i] + 0x9c) = 3 << 17 | i; rows[i * ROWS + 0x12] = i % 3; uint8_t *part = people + i * PART; *(uint8_t **)part = img + 0x065aa730;
        uint64_t *sounds = calloc(SOUNDS, 8); for (int k = 0; k < SOUNDS; k++) sounds[k] = (uint64_t)new_sound(part + 0x68); *(uint64_t **)(part + 0x78) = sounds; *(uint16_t *)(part + 0x80) = SOUNDS; *(uint8_t **)(part + 0xa8) = peds[i]; } }
enum { CALL_STREAM = 1, OFFICER_RADIO = 0, CAR_RADIO = 1, IN_EARS = 0, FROM_RADIOS = 1, PLACE = 1, SOUND_ID = 0x77, GROUP = 0x8ad0, NO_TAG = 0xc0ffee };
static void wanted(int stars, int scanner) { *(int *)(law + 0xcd00 + 0x5f2c) = stars; img[0x0a9fbdd1] = scanner; }
static uint8_t *call_sounds[CALLS], *police_radios[2], *police_car, *all_sounds; // 0x140b99f80
static void build_police(void) {
    for (int k = 0; k < CALLS; k++) call_sounds[k] = new_sound(calloc(1, 0x80)); // of a voice without a body
    police_car = calloc(1, 0x100); G64(0x0ab73aa0) = (uint64_t)(all_sounds = calloc(16, GROUP)); static const uint32_t pools[2][2] = {{0x099fb0a0, 0x065aa3d0}, {0x09e2f3f0, 0x0662dc70}};
    for (int k = 0; k < 2; k++) { uint8_t *pool = calloc(1, 0x40), *items = calloc(PLACE + 1, 0xa8); uint32_t *states = calloc(PLACE + 1, 4); states[PLACE] = 0x40000000; G64(pools[k][0]) = (uint64_t)pool; *(uint8_t **)pool = items; *(uint32_t *)(pool + 8) = 0xa8;
        *(uint32_t *)(pool + 0xc) = PLACE + 1; *(uint32_t **)(pool + 0x28) = states; *(uint32_t *)(pool + 0x30) = 0x40000000; uint8_t *r = police_radios[k] = items + PLACE * 0xa8; *(uint8_t **)r = img + pools[k][1]; *(uint8_t **)(r + 0x70) = k ? police_car : peds[COP];
        *(uint32_t *)(r + 0x7c) = 0x7ff | 0xf << 16; *(uint32_t *)(r + 0x84) = 0x7ff | 0xf << 16; } }
static void radio_sounds(int which, int own, int on) { // the handle stays behind when the sound is over
    uint8_t *r = police_radios[which] + (own ? 0x80 : 0x78); uint32_t place = 5 + which * 2 + own, group = 2 + which; if (on) { *(uint32_t *)r = SOUND_ID + place; *(uint32_t *)(r + 4) = place | (group | (which ? 0x10 : 0)) << 16; }
    *(uint32_t *)(all_sounds + group * GROUP + (which ? 0x7608 : 0x6208) + place * 4) = on ? SOUND_ID + place : 0x999; }
static void put(uint8_t *thing, float x, float y, float z);
static uint8_t *sound_of(int who) { return (*(uint8_t ***)(people + who * PART + 0x78))[1]; }
static void sounds_from(int who, float x, float y) { float at[3] = {x, y, 10}; memcpy(sound_of(who), at, sizeof at); }
static void stand(int who, float x, float y) { put(peds[who], x, y, 10); sounds_from(who, x, y); there[who] = 0x40000000 | who << 17; }
static void leave(int who) { there[who] = 0; }
static double starts[PEOPLE], ahead = .06; // the game has every sound ready a moment before it plays it
static void quiet(int who) { starts[who] = 0; *(uint32_t *)(sound_of(who) + 0x214) = 6; command(RADIOS + who, 2); radios[RADIOS + who].on = 0; }
enum { SPOKEN, SHOUTED, MEGAPHONE, FRONT_END };
static uint32_t line_on(uint8_t *sound, int i, int loud) { const char *name = lines[i].name; uint32_t h = begin(name, strrchr(name, '_') - name);
    free(*(void **)(sound + 0x1c8)); uint8_t *what = *(uint8_t **)(sound + 0x1c8) = calloc(1, 0xb00); *(uint32_t *)(what + 0xa3c) = h; *(uint32_t *)(what + 0xa38) = joaat(name); *(uint32_t *)(sound + 0x1fc) = loud; *(uint32_t *)(sound + 0x214) = 4; memset(sound + 0xb0, 0, 0x68); *(uint32_t *)(sound + 0x288) = NO_TAG; *(uint32_t *)(sound + 0x298) = 1; return h; }
static void begins(uint8_t *sound) { // 0x142a935e0
    *(uint32_t *)(*(uint8_t **)(sound + 0x1c8) + 0xa84) = OUR_GROUP; *(uint32_t *)(sound + 0x248) = *(uint32_t *)(img + GROUP_WHEN + OUR_GROUP * 0x20); *(uint32_t *)(sound + 0x214) = 5; due = now(); }
enum { LOOKED_UP = 0x10, SHOWS = 0x43 };
static struct { uint8_t text[16]; uint32_t number, from, to; uint8_t more[3], asked; } texts[PEOPLE]; static struct { const char *text, *box; int state; } own[PEOPLE];
static void in_front(int who, const char *text) { // 0x142a91770: of whatever its subtitle says
    static uint8_t front[16]; letters(front, text); *(void **)(sound_of(who) + 0xc0) = front; *(uint32_t *)(sound_of(who) + 0xc8) = 0x10001; }
static void look_up(int who) { uint8_t *sound = sound_of(who); int there = own[who].text != 0;
    *(void **)(sound + 0xb0) = there ? &texts[who] : 0; *(uint32_t *)(sound + 0xb8) = 0x10000 | there; *(uint32_t *)(sound + 0x114) = own[who].state; }
static void subtitle_of(int who, const char *text, const char *box, int from, int state) { // what the game itself has to show for it, and how that looks if it does
    uint8_t *sound = sound_of(who); memset(&texts[who], 0, sizeof *texts); if (text) letters(texts[who].text, text); texts[who].from = from; *(uint32_t *)(sound + 0xdc) = 0x1234; *(uint32_t *)(sound + 0xf8) = 3;
    own[who].text = text; own[who].box = box; own[who].state = state; if (!starts[who]) look_up(who); }
static void sounds_go_on(void) { // 0x1408dd7e0, once per frame: it only looks for a text once the sound plays
    for (int who = 0; who < PEOPLE; who++) { uint8_t *sound = sound_of(who); if (starts[who] && now() >= starts[who]) { starts[who] = 0; begins(sound); radios[RADIOS + who].next = now(); look_up(who); }
        uint32_t since = *(uint32_t *)(img + GROUP_WHEN + OUR_GROUP * 0x20) - *(uint32_t *)(sound + 0x248); if (*(uint32_t *)(sound + 0x214) != 5 || !own[who].text || !(own[who].state & 1) || texts[who].asked || since < texts[who].from) continue;
        texts[who].number = ask(own[who].text, SPEECH, NOTHING, 1800, own[who].box); texts[who].asked = 1; } }
static int number(int clip) { int i = 0; while (lines[i].clip != clip) i++; return i; }
static void says_so(int who, int clip, int loud) { int i = number(clip); *(uint32_t *)(people + who * PART + 0xfc) = line_on(sound_of(who), i, loud);
    memset(&own[who], 0, sizeof *own); starts[who] = now() + ahead; play(RADIOS + who, clip, 0); radios[RADIOS + who].end = lines[i].packets; }
static void says(int who, int clip) { says_so(who, clip, SPOKEN); }
static void tag(uint8_t *sound, int mode) { *(uint32_t *)(sound + 0x288) = mode == IN_EARS ? 0xb6435a42 : 0xee81a1a1; *(uint32_t *)(sound + 0x28c) = NO_TAG; *(uint32_t *)(sound + 0x298) = 2; } // 0x142437ec0
static void calls_in(int who, int clip, int mode) { says(who, clip); tag(sound_of(who), mode); }
static void call(int k, int clip, int mode) { // the game has a take for these, and no name
    int i = number(clip); line_on(call_sounds[k], i, FRONT_END); tag(call_sounds[k], mode); *(uint32_t *)(*(uint8_t **)(call_sounds[k] + 0x1c8) + 0xa38) = 0xca110000 + i; *(uint32_t *)(*(uint8_t **)(call_sounds[k] + 0x1c8) + 0xa3c) = 0; begins(call_sounds[k]); play(CALL_STREAM + k, clip, 0); radios[CALL_STREAM + k].end = lines[i].packets; }
static void hang_up(int k) { *(uint32_t *)(call_sounds[k] + 0x214) = 6; command(CALL_STREAM + k, 2); radios[CALL_STREAM + k].on = 0; }

typedef struct { uint32_t width, height, frames, next, frame, rate, per; uint8_t more[0x200]; } Bink;
enum { OPEN_SLOT = 0x06794210, CLOSE_SLOT = 0x067941c0, VOLUME_SLOT = 0x06794248, MOVIES = 0x09165b98, MOVIE = 0x940, TV = 5, TV_KIND = 3, TV_AGE = 0x2a5 };
static Bink file; static struct { Bink *b; double from; } video; static volatile LONG bink_calls, bink_sent; static uint8_t *tv, *movie, movie_player[0x300];
__declspec(noinline) Bink *WINAPI real_open(void *name, void *options, uint32_t flags) { (void)name; bink_calls += options == (void *)0x55 && (flags == 7 || flags == 0x04000000); Bink *b = malloc(sizeof *b); *b = file; return b; }
__declspec(noinline) void WINAPI real_close(Bink *b) { bink_calls++; memset(b, 0xdd, sizeof *b); free(b); }
__declspec(noinline) void WINAPI real_volume(Bink *b, uint32_t track, int level) { bink_calls += b == video.b && track < 2 && level >= 0; }
static void put(uint8_t *thing, float x, float y, float z) { // a place is kept as a square of the map and what is left
    int sx = (int)(x / 32) - (x < 0), sy = (int)(y / 32) - (y < 0); *(float *)(thing + 0x70) = x - sx * 32; *(float *)(thing + 0x74) = y - sy * 32; *(float *)(thing + 0x78) = z;
    *(int16_t *)(thing + 0x7c) = sx; *(int16_t *)(thing + 0x7e) = sy; }
enum { CAR = 2, THING = 3, A_PLACE = 4, ZONE = 6 };
static uint8_t *world_radio(int sort, const char *name, float x, float y) { // a radio of the world's own, as 0x142433b00 puts it on a station's list
    uint8_t *s = station(name), *r = calloc(1, 0x500), **all = *(uint8_t ***)(s + 0x358); uint32_t *n = (uint32_t *)(s + 0x354), k = 0; if (!all) *(uint8_t ***)(s + 0x358) = all = calloc(8, 8); all[(*n)++] = r;
    uint32_t *known = (uint32_t *)(manager + 0x840); uint8_t **stations = (uint8_t **)(manager + 0x40); while (k < *known && stations[k] != s) k++; if (k == *known) { stations[k] = s; ++*known; }
    *(uint8_t **)(r + 0x1c0) = s; *(uint32_t *)(r + 0x388) = sort; *(float *)(r + 0x39c) = 1; r[0x3d7] = 1; float *place = (float *)(r + 0x3f0);
    if (sort == THING || sort == CAR) { uint8_t *owner = calloc(1, 0x100); put(owner, x, y, 10); *(uint8_t **)(r + 0x3e8) = owner; return r; }
    if (sort == ZONE) place = *(float **)place = calloc(3, 4);
    place[0] = x; place[1] = y; place[2] = 10; return r; }
static void build_tv(void) { // one of the world's 58 videos, and the thing in the pool that shows it
    uint8_t *pool = calloc(1, 0x40), *things = calloc(TV + 1, 0x100); uint32_t *states = calloc(TV + 1, 4); states[TV] = 0x40000000 | (TV_AGE & 0x3ff) << 17; tv = things + TV * 0x100;
    G64(0x0abbe7c0 + TV_KIND * 8) = (uint64_t)pool; *(uint8_t **)pool = things; *(uint32_t *)(pool + 8) = 0x100; *(uint32_t **)(pool + 0x28) = states; *(uint32_t *)(pool + 0x30) = 0x40000000;
    *(uint32_t *)(img + 0x09187418) = 58; movie = img + MOVIES + 33 * MOVIE; *(uint8_t **)(movie + 8) = movie_player;
    for (int i = 0; i < 32; i++) { uint32_t *p = (uint32_t *)(movie + 0x10 + i * 0x14); p[0] = 0x1ffff; p[2] = -1; *(float *)&p[3] = 3.4e38f; } }
static const char *tv_text = "~s~But this, ladies and gentlemen, could be the hardest role of his life."; static const char *tv_box; static int tv_first = 2; // how the game's own line for it looks on screen, and the first of the things that show the video
static void tv_shows(int on, float volume) { uint32_t *p = (uint32_t *)(movie + 0x10 + tv_first * 0x14); p[0] = on ? TV | TV_KIND << 17 | (uint32_t)TV_AGE << 22 : 0x1ffff; *(float *)&p[4] = volume; }
static void open_video(const char *dir, const char *name, uint32_t frames, uint32_t w, uint32_t h, double from) { // the path is gone right after the call, like in the game
    char *path = malloc(200); sprintf(path, "%s%s", dir, name); void *what[4] = {(void *)dir, 0, path, movie_player};
    file = (Bink){w, h, frames, 1, 1, 30, 1, {0}}; bink_sent++; video.b = ((Bink * (WINAPI *)(void *, void *, uint32_t)) G64(OPEN_SLOT))(what, (void *)0x55, 7); video.from = now() - from; memset(path, '?', 199); free(path); }
static void close_video(void) { *(void **)(movie_player + 0x50) = 0; Bink *b = video.b; video.b = 0; bink_sent++; ((void(WINAPI *)(Bink *))G64(CLOSE_SLOT))(b); }
static void volume(int level) { for (int i = 0; i < 2; i++) bink_sent++, ((void(WINAPI *)(Bink *, uint32_t, int))G64(VOLUME_SLOT))(video.b, i, level); }
static double video_time(void) { return (video.b->frame - 1) / 30.; }
static void movie_goes_on(void) { // 0x143a17450, once per frame
    int32_t *asked = (int32_t *)(movie + 0x53c); double at = video.b ? video_time() : 0; if (at < 4.5 || at >= 8 || *(uint32_t *)(movie + 0x528) != 3) { *asked = -1; return; }
    if (*asked != 1) { *asked = 1; due = now(); ask(tv_text, VIDEO, *(uint32_t *)(movie + 0x10), (uint32_t)((8 - at) * 1000), tv_box); } }
static void game_lines(int state) { // the game's own subtitles for a video: one from 4.5 s to 8 s, and something else
    static uint32_t data[3] = {0x1234, 0}; static struct { float at; int kind; uint64_t pad; void *data; } e[2] = {{0, 7}, {4.5f, 0x1e}}; static void *events[2] = {&e[0], &e[1]}; static uint8_t text[0x40];
    *(float *)&data[2] = 3.5f; e[1].data = data; *(void **)(text + 0x20) = events; *(uint16_t *)(text + 0x28) = 2; *(uint32_t *)(movie + 0x528) = state; *(void **)(movie + 0x530) = text; }

static Bink *channel; static double channel_from; static int channel_asked; // another channel of that TV: muted, but it runs on and still asks for its lines, one of them from 3 s to 7 s
static void other_channel(const char *dir, const char *name, double from) {
    static uint32_t data[3] = {0x1234, 0}; static struct { float at; int kind; uint64_t pad; void *data; } e = {3, 0x1e}; static void *events[1] = {&e}; static uint8_t text[0x40], its_player[0x300]; uint8_t *m = movie + MOVIE;
    Bink *b = video.b; double was = video.from; open_video(dir, name, 900, 1920, 1080, from); channel = video.b; channel_from = video.from; video.b = b; video.from = was; channel_asked = 0;
    memcpy(m, movie, 0x500); *(uint8_t **)(m + 8) = its_player; *(void **)(its_player + 0x50) = channel; for (int i = 0; i < 32; i++) *(float *)(m + 0x10 + i * 0x14 + 16) = -100;
    *(float *)&data[2] = 4; e.data = data; *(void **)(text + 0x20) = events; *(uint16_t *)(text + 0x28) = 1; *(uint32_t *)(m + 0x528) = 3; *(void **)(m + 0x530) = text; }
static void channel_goes_on(void) { double at = now() - channel_from; channel->frame = (uint32_t)(at * 30) + 1;
    if (at >= 3 && at < 7 && !channel_asked) { channel_asked = 1; ask("~s~This is what the other channel says.", VIDEO, *(uint32_t *)(movie + 0x10), (uint32_t)((7 - at) * 1000), 0); } }
static void close_channel(void) { Bink *b = channel; channel = 0; memset(movie + MOVIE, 0, MOVIE); bink_sent++; ((void(WINAPI *)(Bink *))G64(CLOSE_SLOT))(b); }

static void (*frame)(int); static int paused;
static void show(void) { static char last[2048] = "?"; char s[2048] = "", late[40] = ""; // with how long ago something began
    for (int i = 0; queue && i < 3; i++) { uint8_t *p = queue + 0x30 + 0x18 * i; if (*(uint32_t *)(p + 12)) { strcat(s, " | "); strcat(s, *(char **)p); } }
    if (!strcmp(s, last)) return;
    if (strlen(s) > strlen(last) && now() - due < 1) sprintf(late, "   [%d ms]", (int)((now() - due) * 1000));
    strcpy(last, s); printf("%7.2f%s%s\n", now() - t0, *s ? s : " | (empty)", late); }
static void wait(double seconds) { double end = now() + seconds, f = now(); MSG m;
    while (now() < end) {
        while (PeekMessageA(&m, 0, 0, 0, PM_REMOVE)) DispatchMessageA(&m);
        if (video.b && !paused) { uint32_t n = (uint32_t)((now() - video.from) * 30) + 1; video.b->frame = n < video.b->frames ? n : video.b->frames; }
        for (int i = 0; i < STREAMS; i++) while (radios[i].on && !paused && now() >= radios[i].next && !(i >= RADIOS && starts[i - RADIOS] && radios[i].at > 4)) { send_packet(i); if (radios[i].at == radios[i].end) i < RADIOS ? hang_up(i - CALL_STREAM) : quiet(i - RADIOS); }
        if (now() - f >= .016) { double passed = now() - f; f = now(); if (!paused) { clocks(passed); if (people) sounds_go_on(); if (movie) movie_goes_on(); if (channel) channel_goes_on(); if (line) show_wishes(); if (frame) frame((int)(passed * 1000 + .5)); } show(); }
        Sleep(1); } }
static void pause(int on) { paused = on; img[0x0abbe2e0] = on; manager[0xff9] = on; for (int i = 0; i < STREAMS; i++) radios[i].next = now(); }
static LRESULT CALLBACK wp(HWND h, UINT m, WPARAM w, LPARAM l) { return DefWindowProcA(h, m, w, l); }

static void WINAPI gone(uint8_t *q, uint32_t *number) { for (int i = 0; i < 3; i++) { uint32_t *left = (uint32_t *)(q + 0x40 + 0x18 * i); if (left[-1] == *number && *number) *left = 1, printf("        the game's line goes\n"); } *number = 0; } // it goes with the next frame
static void build_take_down(void) { // 0x1427f7d40, as far as the mod looks at it
    uint8_t *at = img + 0x027f7d40; void *to = gone; DWORD old; memcpy(at, "\x44\x8b\x02\x45\x85\xc0\x0f\x84\x9b\0\0\0\x8b\x81\xc8\0\0\0\x48\xb8", 20); memcpy(at + 20, &to, 8); memcpy(at + 28, "\xff\xe0", 2); at[0xa7] = 0xc3; VirtualProtect(at, 0xa8, PAGE_EXECUTE_READ, &old); }

static void attach(const char *vicehook) {
    HMODULE v = LoadLibraryA(vicehook); if (!v) { puts("no ViceHook"); exit(2); }
    frame = (void *)GetProcAddress(v, "testFrame"); line = (void *)GetProcAddress(v, "testLine");
    queue = ((uint8_t * (*)(void)) GetProcAddress(v, "testQueue"))(); G64(0x0ab83dc8) = (uint64_t)queue; }

static void load_mod(const char *path) { if (!LoadLibraryA(path)) { printf("%s didn't load: %lu\n", path, GetLastError()); exit(3); } }

int main(int argc, char **argv) { // game.exe <mod.asi> <lines|videos|street|chase|menu|pictures|late|load> <ViceHook.dll> [a copy to load first, or -] [one to load last, or -] [image of the real game]
    setvbuf(stdout, 0, _IONBF, 0); t0 = now();
    img = VirtualAlloc(0, IMAGE, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
    memcpy(img, "MZ", 2); *(uint32_t *)(img + 0x3c) = 0x80; memcpy(img + 0x80, "PE\0", 4); *(uint32_t *)(img + 0x88) = 0x6af783d4; *(uint32_t *)(img + 0xd0) = IMAGE;
    if ((native = getenv("NATIVE") != 0)) make_native();
    build_take_down();
    int pictures = !strcmp(argv[2], "pictures"), late = !strcmp(argv[2], "late");
    if (!late) attach(argv[3]);
    WNDCLASSA wc = {0}; wc.lpfnWndProc = wp; wc.lpszClassName = "fake"; wc.hInstance = GetModuleHandleA(0); wc.hbrBackground = CreateSolidBrush(RGB(70, 95, 110)); RegisterClassA(&wc);
    HWND w = CreateWindowExA(0, "fake", "fake game", WS_POPUP | WS_VISIBLE, 0, 0, 1920, 1080, 0, 0, wc.hInstance, 0); SetForegroundWindow(w); UpdateWindow(w);
    if (argc > 4 && *argv[4] != '-') { load_mod(argv[4]); wait(.2); }
    load_mod(argv[1]); if (argc > 5 && *argv[5] != '-') load_mod(argv[5]);
    wait(.5); G64(OPEN_SLOT) = (uint64_t)real_open; G64(CLOSE_SLOT) = (uint64_t)real_close; G64(VOLUME_SLOT) = (uint64_t)real_volume; G64(SLOT) = (uint64_t)(native ? not_native : real_enqueue); double t = now();
    if (native && *getenv("NATIVE") == '3') wait(1); // nothing tells that it's a native version
    else if (native) { uint64_t was = G64(OPUS[3]); wait(.5); printf("the jumps are %s before the sound begins\n", G64(OPUS[3]) == was ? "left alone" : "CHANGED"); G64(0x09ae8960) = 1; t = now(); while (G64(OPUS[3]) == was && now() - t < 20) wait(.02); }
    else while (G64(SLOT) == (uint64_t)real_enqueue && now() - t < 20) wait(.02);
    printf("%7.2f hooked after %.2f s\n", now() - t0, now() - t);
    // The game finishes loading.
    manager = calloc(1, 0x1100); G64(0x0ab5cdf8) = (uint64_t)manager; for (int i = 0; i < 2; i++) list[i] = (uint64_t)(tracks[i] = calloc(1, 0x400));
    player = calloc(1, 0x100); *(void **)(player + 0x20) = calloc(1, 0x80); G64(0x0ab56e38) = (uint64_t)player; build_taxi(); build_tv(); build_people(); build_police(); G64(0x0ab7eca0) = (uint64_t)&up; for (int i = 0; i < WISHES; i++) *full(i) = 0x80;
    float *waits = (float *)(img + WAITS); waits[0] = 10; waits[1] = HELD_BACK; waits[2] = 3000; img[WAITS + 12] = 1; if (argc > 6) borrow_code(argv[6]);
    uint64_t *q = calloc(1, 0x2000), *p = calloc(1, 64); p[1] = (uint64_t)q; q[0] = (uint64_t)(img + 0x06194cc0); uint8_t *o = (uint8_t *)q + 0x848;
    *(int *)(o + 0x2f8) = 1; *(int *)(o + 0x360) = 2; *(int *)(o + 0x368) = 3; o[0x370] = 1; G64(0x0aad3ce0) = (uint64_t)p;
    uint8_t *cm = calloc(1, 0x80); static uint32_t colors[][5] = {{0x111, 0xffffffff, 0, 0, 0}, {0x222, 0xff5db3fe, 0, 0, 0}, {0x333, 0xffc2f57f, 0, 0, 0}, {0x444, 0xffffc37a, 0, 0, 0}, {0x555, 0xffb88fff, 0, 0, 0}, {0x666, 0xff9b9b9b, 0, 0, 0}};
    *(void **)(cm + 0x28) = colors; *(uint16_t *)(cm + 0x30) = 6; G64(0x09e24db8) = (uint64_t)cm;
#define SAY(...) (printf("%7.2f == ", now() - t0), printf(__VA_ARGS__), puts(""))
    if (!strcmp(argv[2], "load")) return wait(2), puts("END"), 0;
    if (pictures || late) { // no box to use: give the mod time to notice, then take pictures
        tune("radio_media_player"); play(0, 1233, 18.4); wait(late ? 22 : 15); play(0, 1233, 18.4); wait(2.2); SAY("SHOT one"); wait(.9); SAY("SHOT two"); wait(1);
        *(int *)(o + 0x2f8) = 3; *(int *)(o + 0x364) = 1; wait(.7); SAY("SHOT large"); wait(1); pause(1); wait(.5); SAY("SHOT paused"); wait(1); pause(0); play(0, 1233, 25);
        if (late) { SAY("VISE comes in late"); attach(argv[3]); wait(4); SAY("SHOT box"); }
        tune(0); play(0, 0, 0); wait(1); SAY("SHOT off"); wait(1); SAY("END"); return 0; }
    wait(native && *getenv("NATIVE") == '3' ? 13 : 1);
    if (!strcmp(argv[2], "videos")) {
        for (t = now(); G64(CLOSE_SLOT) == (uint64_t)real_close && now() - t < 5;) wait(.02);
        const char *dir = "platform:/movies/tv/"; put(player, -31, 97, 10); put(tv, -61, 97, 10); tv_shows(1, 0);
        SAY("a TV 30 m away"); open_video(dir, "promo_time", 2350, 1920, 1080, 0); *(void **)(movie_player + 0x50) = video.b; wait(1.5);
        SAY("4 m away"); put(player, -61, 93, 10); wait(3);
        SAY("on foot past a car, whose radio isn't ours"); play(1, 601, 0); wait(3); play(1, 0, 0);
        SAY("the TV is muted"); tv_shows(1, -100); wait(1); SAY("and back"); tv_shows(1, 0); video.from = now() - 18; wait(3);
        SAY("pause menu"); double at = video_time(); pause(1); wait(2); SAY("back"); video.from = now() - at; pause(0); wait(3);
        SAY("somebody turns it off"); close_video(); wait(1);
        SAY("again, and this time the game has a line of its own from 4.5 s to 8 s"); open_video(dir, "PROMO_TIME.bk2", 2350, 1920, 1080, 2); *(void **)(movie_player + 0x50) = video.b; tv_box = "The game: But this, ladies and gentlemen, could be the hardest role of his life."; game_lines(1); wait(1); game_lines(3); wait(8.1);
        SAY("once more, but it leaves that line out"); tv_box = 0; video.from = now() - 3; wait(6.5);
        SAY("one in Spanish, which the game shows in grey"); tv_text = "~c~In Spanish: But this could be his hardest role. In Spanish: Yes!"; tv_box = "~c~In Spanish: But this could be his hardest role. In Spanish: Yes!"; video.from = now() - 3; wait(6.5);
        SAY("with somebody talking at the same time"); video.from = now() - 3; wait(1); line("~HC_0x00000333~Zach:~s~ Turn that off.", 1500); wait(5.5); tv_text = "~s~But this, ladies and gentlemen, could be the hardest role of his life."; tv_box = 0;
        SAY("the same with another first screen"); tv_shows(0, 0); tv_first = 0; tv_shows(1, 0); video.from = now() - 3; wait(6.5);
        SAY("the same after changing the channel, while the other one runs on"); other_channel(dir, "ad_eag", 1); video.from = now() - 3; wait(7); close_channel();
        SAY("somebody talks meanwhile"); video.from = now() - 3; wait(1); line("~HC_0x00000333~Zach:~s~ Turn that off.", 1500); wait(5.5);
        SAY("and if we can't find out what it wants"); up.bins = 1000; video.from = now() - 3; wait(4); up.bins = BINS;
        SAY("nothing shows it anymore"); tv_shows(0, 0); wait(1); close_video();
        SAY("a video on the phone, muted"); open_video("movies:/snapmatic/", "SM_V_GECO_SG58_VIDEO", 265, 720, 1280, 0); volume(0); wait(1.2);
        SAY("the sound comes on"); volume(0x10000); wait(6); SAY("over"); wait(2); close_video();
        SAY("one that we can tell by its length and size only"); open_video("movies:/", "x/unknown", 2350, 1920, 1080, 0); volume(0x10000); wait(2.5); close_video();
        SAY("one that we have no text for, then odd calls"); open_video("movies:/", "ui/logo", 115, 2560, 1440, 0); wait(1); close_video();
        Bink *(WINAPI *open)(void *, void *, uint32_t) = (void *)G64(OPEN_SLOT); void *odd[3] = {0, 0, (void *)0x123456789}; bink_sent += 4; video.b = open((void *)"KB2n", (void *)0x55, 0x04000000); wait(.3); Bink *b = video.b; video.b = 0;
        ((void(WINAPI *)(Bink *))G64(CLOSE_SLOT))(b); video.b = open(odd, (void *)0x55, 7); wait(.3); b = video.b; video.b = 0; ((void(WINAPI *)(Bink *))G64(CLOSE_SLOT))(b); wait(1);
        printf("%ld of %ld video calls passed on\nEND\n", bink_calls, bink_sent); return bink_calls != bink_sent; }
    if (!strcmp(argv[2], "street")) { // of everybody, the first is a man, the second a woman, the third with the police, and so on
        put(player, -31, 97, 10); stand(1, -27, 97); stand(0, -31, 67); wait(.5);
        SAY("a woman 4 m away, and a man 30 m away"); says(1, 2001); says(0, 2002); wait(3);
        SAY("he shouts"); says_so(0, 2002, SHOUTED); wait(2.5);
        SAY("the police 25 m away, and a helicopter that isn't in the list"); stand(2, -31, 122); says(2, 2003); play(1, 2004, 0); wait(2.5); play(1, 0, 0);
        SAY("Lucia next to us, in two pieces"); stand(4, -30, 97); says(4, 2005); wait(4.5);
        SAY("a man goes on and on while we walk away"); stand(3, -31, 100); says(3, 2006); wait(4); put(player, -31, 75, 10); wait(1.5); SAY("and come back"); put(player, -31, 97, 10); wait(3.5);
        SAY("somebody hits him in the middle of a word"); says(3, 2006); wait(1); quiet(3); wait(2);
        SAY("the game has a line of its own for this, in other words"); says(1, 2001); subtitle_of(1, "Move it, idiot!", "Woman: Move it, idiot!", 0, LOOKED_UP | SHOWS); wait(3.2);
        SAY("it comes up late"); says(1, 2001); subtitle_of(1, "Move it, idiot!", "Woman: Move it, idiot!", 700, LOOKED_UP | SHOWS); wait(3.7);
        SAY("it has one and leaves it out"); says(1, 2001); subtitle_of(1, "Get off of the hood,~n~you asshole!", 0, 0, LOOKED_UP); wait(3);
        SAY("it asks for one that never comes up"); says(1, 2001); subtitle_of(1, "Move it, idiot!", 0, 0, LOOKED_UP | SHOWS); in_front(1, "Unknown Language: "); wait(3);
        SAY("and now we only see that it has the same words up"); says(1, 2001); wait(.1); line("Woman: Hey! Get off the hood, asshole.", 1800); wait(3);
        SAY("it takes a moment to find that it has none"); says(1, 2001); subtitle_of(1, 0, 0, 0, 0); wait(.35); SAY("there"); subtitle_of(1, 0, 0, 0, LOOKED_UP); wait(2.5);
        SAY("it has this one ready 2 s before"); ahead = 2; says(1, 2001); wait(1.9); SAY("now it plays"); wait(3); SAY("it doesn't play this one after all"); says(1, 2001); wait(1); quiet(1); ahead = .06; wait(3);
        SAY("two people have the same line, each in their own words"); says(1, 2002); stand(9, -31, 94); says(9, 2014); wait(2.5); leave(9);
        SAY("a friend talks, and next to him two others do"); stand(6, -31, 93); line("~HC_0x00000333~Zach:~s~ Come on, we have to go.", 1500); wait(.3); says(1, 2001); says(6, 2002); wait(3.5);
        SAY("a woman who isn't in the list, 6 m away"); sounds_from(13, -31, 103); says(13, 2008); wait(2.5);
        SAY("a voice that nobody has, 6 m away and then 26 m"); sounds_from(12, -31, 91); *(uint64_t *)(people + 12 * PART + 0xa8) = 0; says(12, 2006); wait(1); sounds_from(12, -31, 71); wait(.5); quiet(12); wait(1);
        SAY("four people at once"); stand(5, -31, 91); stand(7, -31, 99); stand(10, -31, 102); says(5, 2002); says(6, 2007); says(7, 2001); says(10, 2008); wait(4);
        SAY("in a car, with Flash FM on"); tune("radio_flash_fm"); play(0, 601, 0); wait(.7); says(6, 2002); says(7, 2008); wait(3); tune(0); play(0, 0, 0); wait(1);
        SAY("pause menu"); says(3, 2006); wait(1); pause(1); wait(3); SAY("back"); pause(0); wait(3); SAY("they are gone, but not the words"); leave(3); wait(3);
        SAY("somebody we can't find"); play(2, 2007, 0); wait(2); play(2, 0, 0);
        SAY("subtitles off"); *(int *)(o + 0x360) = 0; says(7, 2001); wait(1); *(int *)(o + 0x360) = 2; wait(2.5);
        printf("%ld of %ld calls passed on, %ld changed on the way\nEND\n", calls, sent, changed); return calls != sent || changed; }
    if (!strcmp(argv[2], "chase")) { // the third of everybody is with the police
        put(player, -31, 97, 10); put(police_car, -31, 127, 10); wait(.5);
        SAY("a call about us"); call(0, 3001, IN_EARS); wait(4);
        SAY("an officer 25 m away, and a car's megaphone 80 m away"); stand(2, -31, 122); stand(0, -31, 17); says(2, 2003); says_so(0, 2009, MEGAPHONE); wait(3);
        SAY("the same words 80 m away without one"); says(0, 2009); wait(3);
        SAY("a megaphone that isn't in the list"); play(0, 2010, 0); wait(2.2); play(0, 0, 0); wait(1);
        SAY("headquarters and a helicopter, one after the other"); call(0, 3001, IN_EARS); wait(3); call(1, 3002, IN_EARS); wait(3);
        SAY("a long call"); call(0, 3003, IN_EARS); wait(8.5);
        SAY("an officer calls in from 285 m away, and a helicopter's crew from 700"); stand(2, -31, 382); stand(5, -31, 797); calls_in(2, 2011, IN_EARS); wait(.6); calls_in(5, 2012, IN_EARS); wait(3);
        SAY("the game has a subtitle for that, asks for it, and it never comes up"); calls_in(2, 2011, IN_EARS); subtitle_of(2, "Seven-two-six, headed towards erratic male suspect.", 0, 0, LOOKED_UP | SHOWS); wait(3);
        SAY("a voice that nobody has, without a place"); sounds_from(12, 0, 0); *(float *)(sound_of(12) + 8) = 0; *(uint64_t *)(people + 12 * PART + 0xa8) = 0; calls_in(12, 2011, IN_EARS); wait(3);
        SAY("the game doesn't say that it's on the radio, but they're 285 m away, or that is all this can be"); says(2, 2011); wait(.6); stand(5, -31, 145); says(5, 2013); wait(4.5);
        SAY("in person, 48 m away"); says(5, 2011); wait(3);
        SAY("a call to everybody, and no radio near"); calls_in(5, 2013, FROM_RADIOS); wait(5);
        SAY("the same with a police car 30 m away, and we walk past it"); calls_in(5, 2013, FROM_RADIOS); radio_sounds(CAR_RADIO, 0, 1); wait(1); SAY("9 m"); put(player, -31, 118, 10); wait(.5); SAY("25 m"); stand(5, -31, 300); put(player, -31, 152, 10); wait(3.5); radio_sounds(CAR_RADIO, 0, 0);
        SAY("an officer next to us has it on"); put(player, -31, 120, 10); stand(2, -31, 122); calls_in(5, 2013, FROM_RADIOS); radio_sounds(OFFICER_RADIO, 0, 1); wait(1); SAY("and turns it off"); radio_sounds(OFFICER_RADIO, 0, 0); wait(4);
        SAY("in a police car of our own"); put(player, -31, 127, 10); radio_sounds(CAR_RADIO, 1, 1); calls_in(5, 2013, FROM_RADIOS); wait(5); radio_sounds(CAR_RADIO, 1, 0);
        SAY("the game has a line of its own for this"); call(0, 3001, IN_EARS); wait(.1); line("Dispatch: Suspect is on foot near the Farm.", 2500); wait(4);
        SAY("Lucia talks meanwhile"); call(0, 3001, IN_EARS); wait(.1); line("~HC_0x00000333~Lucia:~s~ They're right behind us!", 2000); wait(4);
        SAY("headphones on: an officer right here, one on a radio, and a call about us"); tune("radio_flash_fm"); *(uint64_t *)(manager + 0xf90) = 0; play(0, 601, 0); wait(.7); stand(5, -31, 131); says(5, 2003); call(0, 3001, IN_EARS); wait(3.5); tune(0); play(0, 0, 0); wait(1);
        SAY("a talk show on, a call and two officers"); tune("radio_flash_fm"); play(0, 601, 0); wait(.7); stand(5, -31, 131); says(2, 2003); says(5, 2003); call(0, 3001, IN_EARS); wait(3.5); tune(0); play(0, 0, 0); wait(1);
        SAY("pause menu"); call(0, 3003, IN_EARS); wait(1); pause(1); wait(3); SAY("back"); pause(0); wait(8);
        SAY("subtitles off"); *(int *)(o + 0x360) = 0; call(0, 3001, IN_EARS); wait(1); *(int *)(o + 0x360) = 2; wait(3);
        printf("%ld of %ld calls passed on, %ld changed on the way\nEND\n", calls, sent, changed); return calls != sent || changed; }
    if (!strcmp(argv[2], "menu")) { // VISE's menu loads after the mod, and what is chosen there counts at once
        HMODULE m = LoadLibraryA("vise-menu.asi"); if (!m) { puts("no menu"); return 5; }
        void (*page)(void) = (void *)GetProcAddress(m, "testPage"), (*press)(const char *, int) = (void *)GetProcAddress(m, "testPress"); wait(1.2); if (!press) return puts("END"), 0; /* it's the real one */ SAY("the page"); page();
#define HOLD(label, way, times) for (int k = 0; k < times; k++) press(label, way), wait(.04)
        SAY("a podcast, and a man 6 m away"); put(player, -31, 97, 10); stand(0, -31, 91); tune("radio_media_player"); play(0, 1233, 18.4); says(0, 2006); wait(1.5);
        SAY("podcasts off"); press("Podcasts", 1); wait(.7); SAY("people off"); press("People in the street", 1); wait(.7); SAY("podcasts on"); press("Podcasts", 1); wait(1);
        SAY("colors off"); press("Name colors", 1); wait(.7); SAY("names off"); press("Speaker names", 1); wait(.7); SAY("both on"); press("Name colors", 1); press("Speaker names", 1); wait(1);
        SAY("the radio a second later"); HOLD("Radio delay, ms", 1, 10); wait(1.5); SAY("and back"); HOLD("Radio delay, ms", -1, 10); wait(1);
        SAY("a friend talks, and the radio steps aside"); line("~HC_0x00000333~Zach:~s~ Come on, we have to go.", 2500); wait(1); SAY("it doesn't have to"); press("Radio and TV step aside", 1); wait(2.5); tune(0); play(0, 0, 0); wait(.5);
        SAY("people on, and one 20 m away"); press("People in the street", 1); stand(0, -31, 117); says(0, 2006); wait(1); SAY("they may be that far"); HOLD("Street distance, meters", 1, 5); wait(1.5); quiet(0); wait(2);
        SAY("the police radio off, in the middle of a call"); call(0, 3003, IN_EARS); wait(1); press("Police chases", 1); wait(1); SAY("and on for the next"); press("Police chases", 1); call(0, 3001, IN_EARS); wait(4);
        SAY("no chatter: a call about somebody else, with the scanner"); wanted(2, 1); press("Police chatter", 1); call(0, 3004, FROM_RADIOS); wait(4); SAY("one about us"); call(0, 3001, IN_EARS); wait(4); SAY("without the scanner"); wanted(2, 0); call(0, 3001, FROM_RADIOS); wait(4); SAY("and no stars"); wanted(0, 0); call(0, 3004, FROM_RADIOS); wait(4); press("Police chatter", 1); SAY("chatter back on"); call(0, 3004, FROM_RADIOS); wait(4);
        SAY("somebody has SubtitlesPlus.ini open"); char ini[600]; snprintf(ini, sizeof ini, "%.*sSubtitlesPlus\\SubtitlesPlus.ini", (int)(strrchr(argv[1], '\\') + 1 - argv[1]), argv[1]);
        HANDLE f = CreateFileA(ini, GENERIC_READ, FILE_SHARE_READ, 0, OPEN_EXISTING, 0, 0); if (f == INVALID_HANDLE_VALUE) printf("%s: %lu\n", ini, GetLastError()); press("Ads", 1); wait(1);
        SAY("and closes it"); CloseHandle(f); press("Station jingles", 1); wait(1); page(); puts("END"); return 0; }
    if (!strcmp(argv[2], "style")) { // another look, which the game's box can't have
        HMODULE m = LoadLibraryA("vise-menu.asi"); if (!m) { puts("no menu"); return 5; }
        void (*press)(const char *, int) = (void *)GetProcAddress(m, "testPress"); wait(1.2); *(int *)(o + 0x2f8) = 2; *(int *)(o + 0x364) = 1;
        SAY("all auto"); tune("radio_media_player"); play(0, 1233, 18.4); wait(2); SAY("SHOT auto");
        SAY("no background"); press("Background", 1); wait(1.5); SAY("SHOT none"); SAY("dark, large"); HOLD("Background", 1, 2); HOLD("Size", 1, 3); play(0, 1233, 18.4); wait(1.5); SAY("SHOT dark");
        SAY("none, small, a shadow, higher"); HOLD("Background", -1, 2); HOLD("Size", -1, 2); HOLD("Edge", 1, 4); press("Position", 1); play(0, 1233, 18.4); wait(1.5); SAY("SHOT shadow");
        SAY("a thick edge, at the top"); press("Edge", -1); press("Position", 1); play(0, 1233, 18.4); wait(1.5); SAY("SHOT thick");
        SAY("at the bottom, with a line of the game's"); HOLD("Position", -1, 2); press("Radio and TV step aside", 1); play(0, 1233, 18.4); line("~HC_0x00000333~Zach:~s~ Come on, we have to go.", 3500); wait(1.5); SAY("SHOT above");
        SAY("all auto again"); HOLD("Edge", -1, 3); HOLD("Size", -1, 1); HOLD("Background", -1, 1); play(0, 1233, 18.4); wait(2.5); SAY("SHOT again");
        tune(0); play(0, 0, 0); wait(1); puts("END"); return 0; }
    if (!strcmp(argv[2], "language")) { // the game's language, which can change, and the one from the menu
        HMODULE m = LoadLibraryA("vise-menu.asi"); if (!m) { puts("no menu"); return 5; }
        void (*press)(const char *, int) = (void *)GetProcAddress(m, "testPress"); void (*speaks)(uint32_t) = (void *)GetProcAddress(GetModuleHandleA("ViceHook.dll"), "testLanguage");
        put(player, -31, 97, 10); stand(0, -31, 95); wait(2); tune("radio_media_player"); play(0, 1233, 18.4);
        const char *what[] = {"English", "the game goes over to Russian", "English from the menu", "the same as the game again", "Spanish, which isn't there", "a language nobody knows"};
        for (int i = 0; i < 6; i++) { SAY("%s", what[i]);
            uint32_t tongue[] = {0, 0xcf079985, 0, 0, SPANISH, 0x12345678};
            if (tongue[i]) speaks(tongue[i]);
            if (i == 2 || i == 3) press("Subtitle language", i == 2 ? 1 : -1);
            wait(3); says(0, 2006); wait(2.6); call(0, 3001, IN_EARS); wait(2.6); quiet(0); }
        speaks(0); play(0, 0, 0); wait(1); // a phone video of a show in Spanish, with each way to show it
        const char *way[] = {"Spanish in grey, and what it means", "only what they say", "only what it means", "both again", "both, and the game is in Russian, which has no text for it", "in our own window"};
        for (int i = 0; i < 6; i++) { SAY("%s", way[i]);
            open_video("movies:/", "x/spanish", 5182, 1920, 1080, 0); volume(0x10000); video.from = now() - 9.5;
            if (i == 1 || i == 2) press("Foreign languages", 1);
            if (i == 3) press("Foreign languages", -1), press("Foreign languages", -1);
            if (i == 4) speaks(0xcf079985);
            if (i == 5) press("Background", 1), press("Background", 1);
            wait(3); SAY("SHOT spanish%d", i); wait(1); close_video(); wait(.6); }
        // Another mod's menu writes into the file next to the .asi, and VISE's menu goes along; then the other way round.
        speaks(0); static char ini[600], text[9000]; snprintf(ini, sizeof ini, "%.*sSubtitlesPlus.ini", (int)(strrchr(argv[1], '\\') + 1 - argv[1]), argv[1]);
        play(0, 1233, 18.4); wait(1.5); SAY("podcasts off in another menu");
        FILE *f = fopen(ini, "rb"); text[fread(text, 1, sizeof text - 1, f)] = 0; fclose(f); char *at = strstr(text, "podcasts = yes"); if (!at) return puts("NO PODCASTS IN THE FILE"), 6;
        f = fopen(ini, "wb"); fprintf(f, "%.*spodcasts = no%s", (int)(at - text), text, at + 14); fclose(f); wait(4);
        SAY("and on again in VISE's"); press("Podcasts", 1); wait(2);
        f = fopen(ini, "rb"); text[fread(text, 1, sizeof text - 1, f)] = 0; fclose(f); SAY("the file says %s", strstr(text, "podcasts = yes") ? "yes, too" : "NO");
        puts("END"); return 0; }
    if (!strcmp(argv[2], "pause")) { // our page in the pause menu, next to the one in VISE's menu; and songs
        HMODULE m = LoadLibraryA("vise-menu.asi"), core = LoadLibraryA("vise_core.dll"); if (!m || !core) { puts("no menu"); return 5; }
        void (*press)(const char *, int) = (void *)GetProcAddress(m, "testPress");
        void (*init)(HMODULE) = (void *)GetProcAddress(core, "testInit"), (*select)(int) = (void *)GetProcAddress(core, "testSelect"), (*choose)(const char *, int) = (void *)GetProcAddress(core, "testChoose"), (*rows)(int) = (void *)GetProcAddress(core, "testRows");
        wait(1.5); SAY("VISE calls the mod"); init(GetModuleHandleA(argv[1])); wait(1.5); SAY("the pause menu"); pause(1); wait(.3); select(1); rows(99);
        SAY("news off there"); choose("News", 0); wait(.8); SAY("the calm preset in the other menu"); press("Preset", 1); wait(.8); SAY("everything"); choose("Preset", 3); wait(.8);
        SAY("Russian, while it's open"); choose("Subtitle language", 3); wait(2); rows(3); select(0); SAY("closed"); wait(1.5); rows(6); select(1); wait(.2); SAY("our own again"); choose("Набор настроек", 0); wait(.8); choose("Язык субтитров", 0); wait(.5); select(0); pause(0); wait(1.5); rows(3);
        SAY("a station, and 2 s later a song begins"); tune("radio_wktt"); playing("radio_wktt", 40, 0x11); wait(2.5); playing("radio_wktt", 100, SUZUKI); song = 0; song_clock = (float *)(tracks[0] + 0x120); wait(7);
        SAY("the pause menu for 3 s"); pause(1); wait(3); pause(0); SAY("back"); wait(5);
        SAY("out of the car and into the next, the song is at 20 s, and the game says so"); tune(0); wait(1); song = 20; tune("radio_wktt"); wait(8);
        SAY("the names of songs off"); choose("Song names", 0); wait(.3); playing("radio_wktt", 100, OTHER); song = 0; wait(3); SAY("on"); choose("Song names", 1); wait(4);
        SAY("the card somewhere else, smaller and without its box"); choose("Song position", 3); wait(.6); choose("Song size", 0); wait(.6); choose("Song background", 2); wait(1); choose("Song time, seconds", 2); wait(2.5); SAY("a DJ goes on over the next song"); tune(0); wait(.5); tune("radio_dirty_south_classics"); play(0, 373, 9); wait(2); playing("radio_dirty_south_classics", 100, THIRD); wait(14);
        tune(0); wait(.5); puts("END"); return 0; }
    if (!strcmp(argv[2], "lost")) { // the list of people isn't where it should be
        G64(0x099fb640) = 0; for (int i = 0; i < 12; i++) { SAY("line %d", i + 1); play(i % 4, i % 2 ? 2001 : 2002, 0); wait(.6); } wait(1.5);
        SAY("one more"); play(0, 2006, 0); wait(5); puts("END"); return 0; }
    SAY("on foot, a car with Flash FM drives by"); play(1, 601, 0); wait(4); play(1, 0, 0);
    SAY("into a car, Flash FM comes on by itself"); tune("radio_flash_fm"); play(0, 601, 0); wait(5);
    SAY("out of the car"); tune(0); play(0, 0, 0); wait(3);
    SAY("back into the car, the clip is further along"); tune("radio_flash_fm"); play(0, 601, 9); wait(4);
    SAY("over to a podcast, while the car next to ours has Flash FM on"); tune("radio_media_player"); play(1, 601, 0); play(0, 1233, 18.4); wait(8);
    SAY("a friend says something"); line("~HC_0x00000333~Zach:~s~ Get in!", 2000); wait(6);
    SAY("out of the car and back in, on the podcast"); tune(0); play(0, 0, 0); wait(2); tune("radio_media_player"); play(0, 1233, 38); wait(5);
    SAY("pause menu"); int at = radios[0].at; pause(1); play(0, 0, 0); wait(3); SAY("back, the sound returns 2 s later"); pause(0); wait(2); play(0, 1233, at / 50.); wait(4);
    SAY("to WKTT: an ad, but the game doesn't confirm it"); play(1, 0, 0); tune("radio_wktt"); playing("radio_wktt", 200, 0); play(0, 1400, 0); wait(3);
    SAY("now the game says that's what plays"); playing("radio_wktt", 40.4, 0); wait(4);
    SAY("then the news, confirmed by length"); playing("radio_wktt", 70.87, 0); play(0, 1110, 0); wait(8);
    SAY("a DJ between two songs, in mono"); tune("radio_dirty_south_classics"); playing("radio_dirty_south_classics", 19.44, 0); play(0, 373, 0); wait(8);
    SAY("out of the car, past one with Flash FM on"); tune(0); play(0, 0, 0); play(1, 601, 0); wait(3);
    SAY("into a RydeMe with a podcast on, the other car next to it"); ride("radio_media_player", 1); play(0, 1233, 18.4); wait(8);
    SAY("the driver goes over to Flash FM, the other car leaves"); ride("radio_flash_fm", 1); play(1, 0, 0); play(0, 601, 0); wait(5);
    SAY("the driver turns it off, a car with Flash FM comes by"); ride("radio_flash_fm", 0); play(0, 0, 0); play(1, 601, 0); wait(3);
    SAY("the news in a taxi, confirmed by length"); play(1, 0, 0); ride("radio_wktt", 1); playing("radio_wktt", 70.87, 0); play(0, 1110, 0); wait(5);
    SAY("a vehicle we can't read, with a podcast on"); uint32_t number = *(uint32_t *)(taxi + 0x9c); *(uint32_t *)(taxi + 0x9c) = 0; play(0, 0, 0); ride("radio_media_player", 1); play(0, 1233, 18.4); wait(4);
    SAY("out of the taxi"); *(uint32_t *)(taxi + 0x9c) = number; ride(0, 0); play(0, 0, 0); wait(2);
    SAY("the game plays a clip that doesn't sound like ours"); tune("radio_dirty_south_classics"); playing("radio_dirty_south_classics", 19.44, 0); wait(6);
    SAY("in the house, a radio on a shelf 5 m away, and the one in the car outside"); tune(0); play(0, 0, 0); put(player, -31, 97, 10); uint8_t *shelf = world_radio(THING, "radio_flash_fm", -31, 102); world_radio(CAR, "radio_media_player", -31, 98); play(0, 601, 0); play(1, 1233, 18.4); wait(4);
    SAY("9 m away, which it may be once it's up"); put(player, -31, 93, 10); wait(1.5); SAY("20 m"); put(player, -31, 82, 10); wait(3);
    SAY("back, and it's off"); put(player, -31, 97, 10); shelf[0x3d7] = 0; play(0, 601, 0); wait(3);
    SAY("one that is part of the room, with the news"); play(1, 0, 0); shelf = world_radio(A_PLACE, "radio_wktt", -28, 97); playing("radio_wktt", 70.87, 0); play(0, 1110, 0); wait(5); shelf[0x3d7] = 0;
    SAY("one whose place is kept elsewhere"); shelf = world_radio(ZONE, "radio_flash_fm", -31, 99); play(0, 601, 0); wait(4);
    SAY("our own comes on next to it"); tune("radio_media_player"); play(1, 601, 0); play(0, 1233, 18.4); wait(4); shelf[0x3d7] = 0; play(1, 0, 0);
    SAY("speaker names off, then subtitles off"); tune("radio_media_player"); o[0x370] = 0; play(0, 1233, 45); wait(3); *(int *)(o + 0x360) = 0; wait(7);
    SAY("radio off"); *(int *)(o + 0x360) = 2; o[0x370] = 1; wait(1.5); tune(0); play(0, 0, 0); wait(2);
    printf("%ld of %ld calls passed on, %ld changed on the way\nEND\n", calls, sent, changed); return calls != sent || changed; }
