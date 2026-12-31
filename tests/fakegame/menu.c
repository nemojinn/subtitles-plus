// Stand-in for vise-menu.asi: the table that other mods add their pages with, as
// VISE 0.9.10 has it, for one page. And keys to press on it.
#include <windows.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#define API __declspec(dllexport)
typedef void (*Changed)(void *, int32_t);
enum { HEADING, SWITCH, NUMBER, LIST, MOST = 64 };
enum { OK, INVALID_ARG, OUT_OF_MEMORY = 5, NOT_FOUND };
typedef struct { int kind; int32_t value, min, max, step; Changed fn; void *user; char label[81], about[241]; } Row;
static uint64_t first; /* the page, with a number for each row behind it */ static Row rows[MOST]; static int count; static char page[65]; static uint64_t handles;
static int add(const char *id, const char *label, const char *about, Row r, uint64_t *out) {
    if (!label || !*label || !out || (r.kind && !r.fn) || r.min > r.max || (r.kind && r.step <= 0)) return INVALID_ARG;
    if (!*page || strcmp(id, page)) return NOT_FOUND;
    if (count == MOST) return OUT_OF_MEMORY;
    r.value = r.value < r.min ? r.min : r.value > r.max ? r.max : r.value; snprintf(r.label, sizeof r.label, "%s", label); snprintf(r.about, sizeof r.about, "%s", about);
    rows[count++] = r; *out = ++handles; return OK; }
static int submenu(const char *id, const char *title, const char *about, uint64_t *out) {
    if (!id || !title || !out) return INVALID_ARG;
    snprintf(page, sizeof page, "%s", id); count = 0; first = *out = ++handles; printf("        a page: %s. %s\n", title, about); return OK; }
static int toggle(const char *id, const char *label, const char *about, int32_t on, Changed fn, void *user, uint64_t *out) {
    return add(id, label, about, (Row){SWITCH, on != 0, 0, 1, 1, fn, user}, out); }
static int number(const char *id, const char *label, const char *about, int32_t value, int32_t min, int32_t max, int32_t step, Changed fn, void *user, uint64_t *out) {
    return add(id, label, about, (Row){NUMBER, value, min, max, step, fn, user}, out); }
static int list(const char *id, const char *label, const char *about, const char *const *names, uint32_t n, int32_t value, Changed fn, void *user, uint64_t *out) {
    if (!names || !n || n > 64) return INVALID_ARG;
    char all[241]; int at = snprintf(all, sizeof all, "%s", about); for (uint32_t i = 0; i < n; i++) at += snprintf(all + at, sizeof all - at, "%s%s", i ? ", " : " Choices: ", names[i]);
    return add(id, label, all, (Row){LIST, value, 0, n - 1, 1, fn, user}, out); }
static int heading(const char *id, const char *label, uint64_t *out) { return add(id, label, "", (Row){HEADING}, out); }
static int set(uint64_t row, int32_t value, int kind) { uint64_t i = row - first - 1; if (i >= (uint64_t)count || rows[i].kind != kind) return NOT_FOUND;
    rows[i].value = value; printf("        %s now shows %d\n", rows[i].label, value); return OK; }
static int set_toggle(uint64_t row, int32_t value) { return set(row, value, SWITCH); }
static int set_number(uint64_t row, int32_t value) { return set(row, value, NUMBER); }
static int set_list(uint64_t row, int32_t value) { return set(row, value, LIST); }
static struct { uint32_t size; uint16_t major, minor; void *f[19]; } table = {sizeof table, 1, 2, {submenu, 0, 0, toggle, 0, set_toggle, 0, number, 0, list, heading, set_number, 0, set_list}};
API const void *vise_menu_get_ext_v1(void) { return &table; }
// For the fake game only.
API void testPage(void) { for (Row *r = rows; r < rows + count; r++) {
    if (r->kind == HEADING) printf("        %s\n", r->label);
    else if (r->kind == SWITCH) printf("          [%c] %s. %s\n", r->value ? 'x' : ' ', r->label, r->about);
    else printf("          < %d > %s, %d to %d by %d. %s\n", r->value, r->label, r->min, r->max, r->step, r->about); } }
static DWORD WINAPI overlay(void *row) { Row *r = row; r->fn(r->user, r->value); return 0; } // the menu has a thread of its own
API void testPress(const char *label, int way) { // -1 is left, 1 is right
    Row *r = rows; while (r < rows + count && (r->kind == HEADING || strcmp(r->label, label))) r++;
    if (r == rows + count) { printf("NO ROW %s\n", label); return; }
    int32_t v = r->kind == SWITCH ? !r->value : r->value + way * r->step; r->value = v < r->min ? r->min : v > r->max ? r->max : v;
    HANDLE t = CreateThread(0, 0, overlay, r, 0, 0); WaitForSingleObject(t, INFINITE); CloseHandle(t); }
BOOL WINAPI DllMain(HINSTANCE m, DWORD why, LPVOID x) { (void)m; (void)x; if (why == DLL_PROCESS_ATTACH) setvbuf(stdout, 0, _IONBF, 0); return TRUE; }
