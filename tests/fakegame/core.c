// Stand-in for VISE 1.2's vise_core.dll: the functions for pages in the game's settings and
// for entries in the pause menu, as sdk/include/vise.h and docs/ui/pause-settings.md have them.
#include <windows.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#define API __declspec(dllexport)
enum { OK, INVALID_ARG, MOST = 128, TEXT = 256 };
typedef struct { uint32_t size, kind; const char *label, *help; int32_t value, min, max, step, normal; float floats[5]; const char *const *options; uint32_t count, flags; } Desc;
typedef struct { uint32_t id, page, kind; int32_t value, min, max; char label[TEXT], help[TEXT], options[TEXT]; } Row;
static Row rows[MOST]; static struct { uint32_t id, page; char label[TEXT]; } parts[MOST]; static int row_count, part_count; static uint32_t next = 100, open_page;
static CRITICAL_SECTION lock;
static int fits(const char *text) { return text && *text && strlen(text) < TEXT; }
static uint32_t part(uint32_t page, const char *label) { if (part_count == MOST) return 0; parts[part_count].id = ++next; parts[part_count].page = page ? page : next; strcpy(parts[part_count++].label, label); return next; }
static uint32_t page_of(uint32_t id) { for (int i = 0; i < part_count; i++) if (parts[i].id == id) return parts[i].page; return 0; }
static int create(void *ctx, const char *title, uint32_t *out) { EnterCriticalSection(&lock); *out = ctx && fits(title) ? part(0, title) : 0; if (*out) printf("        a page in the settings: %s\n", title); LeaveCriticalSection(&lock); return *out ? OK : INVALID_ARG; }
static int destroy(void *ctx, uint32_t page) { (void)ctx; EnterCriticalSection(&lock); int n = 0; for (int i = 0; i < row_count; i++) if (rows[i].page != page) rows[n++] = rows[i];
    row_count = n; n = 0; for (int i = 0; i < part_count; i++) if (parts[i].page != page) parts[n++] = parts[i]; part_count = n; if (open_page == page) puts("DESTROYED WHILE OPEN"); LeaveCriticalSection(&lock); return OK; }
static int add(void *ctx, uint32_t to, const char *label, uint32_t *out) { (void)ctx; EnterCriticalSection(&lock); uint32_t page = page_of(to); *out = page && fits(label) ? part(page, label) : 0; LeaveCriticalSection(&lock); return *out ? OK : INVALID_ARG; }
static int add_row(void *ctx, uint32_t to, const Desc *d, uint32_t *out) { (void)ctx; *out = 0; uint32_t page; EnterCriticalSection(&lock); int answer = INVALID_ARG;
    if (d->size >= sizeof *d && fits(d->label) && (!d->help || strlen(d->help) < TEXT) && !d->flags && (d->kind != 3 || (d->options && d->count)) && (page = page_of(to)) && row_count < MOST) {
        Row *r = rows + row_count++; *r = (Row){.id = *out = ++next, .page = page, .kind = d->kind, .value = d->value, .min = d->kind == 1 ? d->min : 0, .max = d->kind == 3 ? (int)d->count - 1 : d->kind ? d->max : 1};
        strcpy(r->label, d->label); strcpy(r->help, d->help ? d->help : ""); for (uint32_t i = 0, at = 0; i < d->count && at < TEXT - 60; i++) at += snprintf(r->options + at, TEXT - at, "%s%s", i ? ", " : "", d->options[i]);
        answer = OK; }
    LeaveCriticalSection(&lock); return answer; }
static Row *find(uint32_t id) { for (Row *r = rows; r < rows + row_count; r++) if (r->id == id) return r; return 0; }
static int set(void *ctx, uint32_t id, int32_t value) { (void)ctx; EnterCriticalSection(&lock); Row *r = find(id); if (r) r->value = value, printf("        pause menu: %s now shows %d\n", r->label, value); LeaveCriticalSection(&lock); return r ? OK : INVALID_ARG; }
static int poll(void *ctx, uint32_t id, int32_t *value, float *f, int32_t *changed) { (void)ctx; (void)f; EnterCriticalSection(&lock); Row *r = find(id); if (r) *value = r->value; *changed = 0; LeaveCriticalSection(&lock); return r ? OK : INVALID_ARG; }
static int open_it(void *ctx, uint32_t page) { (void)ctx; open_page = page_of(page); return open_page ? OK : INVALID_ARG; }
static int is_open(void *ctx, uint32_t page, int32_t *open) { (void)ctx; *open = page == open_page; return OK; }
API int vise_core_get_gameui_api(void *out, uint32_t size) { static uint64_t table[113]; table[0] = sizeof table; table[2] = 1;
    void *f[] = {create, destroy, add, add, add_row, set, 0, 0, poll, open_it, is_open}; memcpy(table + 99, f, sizeof f); memcpy(out, table, size < sizeof table ? size : sizeof table); return 1; }
typedef struct { const char *text; size_t length; } Str; typedef struct { uint32_t id, generation; } Handle;
typedef struct { uint32_t size, flags; Str label; int (*on_select)(void *, Handle); void *on_command, *user; } Entry; static Entry entry;
static int register_entry(void *ctx, const Entry *e, Handle *out) { if (!ctx || e->size < 48 || !e->on_select) return INVALID_ARG; entry = *e; *out = (Handle){7, 1}; printf("        %s in the pause menu: %.*s\n", e->flags == 2 ? "under VISE Plugins" : "SOMEWHERE", (int)e->label.length, e->label.text); return OK; }
// For the fake game only.
API void testInit(HMODULE mod) { static uint64_t host[36]; host[0] = sizeof host | 1ull << 32 | 11ull << 48; host[1] = 5; host[23] = (uint64_t)register_entry;
    struct { uint32_t size; uint16_t major, minor; Str name, version, author; } info = {0}; int (*init)(void *, void *) = (void *)GetProcAddress(mod, "vise_plugin_init");
    if (!init) { puts("NO vise_plugin_init"); return; } int answer = init(host, &info); printf("        VISE loads %.*s %.*s for %d.%d: %d\n", (int)info.name.length, info.name.text, (int)info.version.length, info.version.text, info.major, info.minor, answer); }
API void testSelect(int open) { if (!open) { open_page = 0; return; } int answer = entry.on_select(entry.user, (Handle){7, 1}); printf("        chosen: %d, open: %d\n", answer, open_page != 0); }
API void testChoose(const char *label, int32_t value) { EnterCriticalSection(&lock); int n = 0; for (Row *r = rows; r < rows + row_count; r++) if (!strcmp(r->label, label)) r->value = value, n++; LeaveCriticalSection(&lock); if (n != 1) printf("%d ROWS %s\n", n, label); }
API void testRows(int most) { EnterCriticalSection(&lock); for (int i = 0; i < part_count && i < most; i++) printf("          %s\n", parts[i].label); for (Row *r = rows; r < rows + row_count && r < rows + most; r++) printf("          < %d > %s, %d to %d. %s%s%s\n", r->value, r->label, r->min, r->max, r->help, *r->options ? " Choices: " : "", r->options); LeaveCriticalSection(&lock); }
BOOL WINAPI DllMain(HINSTANCE m, DWORD why, LPVOID x) { (void)m; (void)x; if (why == DLL_PROCESS_ATTACH) InitializeCriticalSection(&lock), setvbuf(stdout, 0, _IONBF, 0); return TRUE; }
