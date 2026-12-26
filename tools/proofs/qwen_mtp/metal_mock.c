// A CPU-only device for checking handle ownership, including partial loads.
// The caller keeps its bank alive across retries. Never recycle a live ID.
#include "metal_shim.h"
#include <assert.h>
#include <string.h>

enum { CAP = 262144 };
static uint64_t sizes[CAP], ids, active, attempts, fault, fail_type, phase;
static uint64_t errors;

void bm_test_reset(uint64_t fail_at) {
    attempts = 0;
    fault = fail_at;
    fail_type = phase = 0;
    if (!active) ids = 0;
}

uint64_t bm_test_status(void) { return errors ? UINT64_MAX : active; }
uint64_t bm_test_attempts(void) { return attempts; }
uint64_t bm_test_failure(void) { return fail_type; }
void bm_test_phase(uint64_t value) { phase = value; }

static int blocked(uint64_t tag) {
    if (++attempts != fault) return 0;
    fail_type = phase ? phase : tag;
    return BM_ERR_API;
}

static uint64_t create(uint64_t size) {
    assert(ids + 1 < CAP && size > 0);
    uint64_t id = ++ids;
    sizes[id] = size;
    ++active;
    return id;
}

static uint64_t live(uint64_t id) {
    if (id >= CAP || !sizes[id]) {
        ++errors;
        return 0;
    }
    return sizes[id];
}

void bm_release(uint64_t id) {
    if (!id || !live(id)) return;
    sizes[id] = 0;
    --active;
}

uint64_t bm_last_error(uint8_t *buf, size_t len) {
    (void)buf;
    (void)len;
    return 0;
}

uint64_t bm_compile_options_new(void) { return create(1); }
void bm_compile_options_set_fast_math(uint64_t opts, int32_t enabled) {
    (void)enabled;
    live(opts);
}

static int32_t make_handle(uint64_t *out) {
    if (blocked(1)) return BM_ERR_API;
    *out = create(1);
    return 0;
}

int32_t bm_device_new_library_with_options(uint64_t dev, const uint8_t *src, size_t n,
                                           uint64_t opts, uint64_t *out) {
    (void)dev;
    (void)src;
    (void)n;
    live(opts);
    return make_handle(out);
}

int32_t bm_library_new_function(uint64_t lib, const uint8_t *src, size_t n, uint64_t *out) {
    (void)src;
    (void)n;
    live(lib);
    return make_handle(out);
}

int32_t bm_device_new_pipeline(uint64_t dev, uint64_t fn, uint64_t *out) {
    (void)dev;
    live(fn);
    return make_handle(out);
}

uint64_t bm_pipeline_max_threads(uint64_t p) { return live(p) ? 1024 : 0; }
uint64_t bm_pipeline_thread_execution_width(uint64_t p) { return live(p) ? 32 : 0; }
int32_t bm_device_new_queue(uint64_t dev, uint64_t *out) {
    (void)dev;
    return make_handle(out);
}

int32_t bm_device_new_buffer(uint64_t dev, uint64_t size, uint64_t *out) {
    (void)dev;
    if (blocked(2)) return BM_ERR_API;
    *out = create(size);
    return 0;
}

uint64_t bm_buffer_length(uint64_t id) { return live(id); }

int32_t bm_buffer_read_file_at(uint64_t id, uint64_t off, int32_t fd, uint64_t pos, uint64_t len) {
    (void)fd;
    (void)pos;
    assert(off == 0 && len == live(id));
    return blocked(3);
}

int32_t bm_buffer_read(uint64_t id, uint64_t off, uint8_t *dst, size_t len) {
    assert(off == 0 && len == live(id) && len == 4);
    if (blocked(3)) return BM_ERR_API;
    uint32_t marker = 0x83dcd12du;
    memcpy(dst, &marker, len);
    return 0;
}
