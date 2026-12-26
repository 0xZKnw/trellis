#pragma once
// Portable one-shot expert preload core shared by the Metal shim
// (shim/metal_shim.m) and the standalone CPU benchmark (bench/preload_bench.c).
//
// A call reads N tensors that lie in one contiguous byte span of a shard file
// with a single bounded pread into a reusable scratch buffer, validates the
// EXL3 Mul1 marker tensors while the span is still private, and only then
// copy-scatters the payload tensors into caller-provided destinations.
// No Metal, Objective-C or Blood headers are needed here.
//
// Threading: no global mutable state; scratch is supplied by the caller, so
// several threads can each use their own scratch concurrently.

#ifndef _DARWIN_C_SOURCE
#define _DARWIN_C_SOURCE 1
#endif

#include <errno.h>
#include <limits.h>
#include <stdint.h>
#include <stddef.h>
#include <stdlib.h>
#include <string.h>
#include <pthread.h>
#include <sys/uio.h>
#include <unistd.h>

#define BM_PRELOAD_OK 0
#define BM_PRELOAD_E_ARG 1     // invalid count/pointer/range/overflow/marker flag
#define BM_PRELOAD_E_LAYOUT 2  // tensors do not cover one contiguous span
#define BM_PRELOAD_E_NOMEM 3   // scratch allocation failed
#define BM_PRELOAD_E_IO 4      // pread failed (errno set by the kernel)
#define BM_PRELOAD_E_EOF 5     // short read / unexpected end of file
#define BM_PRELOAD_E_MARKER 6  // invalid EXL3 Mul1 marker

#define BM_PRELOAD_MAX_TENSORS 32u
#define BM_PRELOAD_MAX_SPAN (16u * 1024u * 1024u)
#define BM_PRELOAD_SCRATCH_FLOOR (2u * 1024u * 1024u)
#define BM_PRELOAD_MUL1_MARKER 0x83dcd12du

typedef struct BmPreloadTensor {
    uint64_t file_off; // absolute byte offset in the shard file
    uint64_t len;      // byte length of this tensor payload
    uint8_t *dst;      // destination for payload tensors, NULL for marker-only
    uint64_t dst_len;  // capacity at dst (must be >= len for payload tensors)
    uint8_t marker;    // 1 = EXL3 Mul1 marker tensor: verify first 4 bytes, no copy
} BmPreloadTensor;

static inline uint32_t bm_preload_u32_le(const uint8_t *p) {
    return (uint32_t)p[0] | ((uint32_t)p[1] << 8) | ((uint32_t)p[2] << 16) | ((uint32_t)p[3] << 24);
}

static inline const char *bm_preload_status_name(int st) {
    switch (st) {
        case BM_PRELOAD_OK: return "ok";
        case BM_PRELOAD_E_ARG: return "invalid preload arguments";
        case BM_PRELOAD_E_LAYOUT: return "tensors are not one contiguous in-bounds span";
        case BM_PRELOAD_E_NOMEM: return "cannot allocate preload scratch";
        case BM_PRELOAD_E_IO: return "pread failed";
        case BM_PRELOAD_E_EOF: return "unexpected end of file";
        case BM_PRELOAD_E_MARKER: return "invalid EXL3 Mul1 marker";
        default: return "unknown preload error";
    }
}

// Validate descriptors, compute the covering span [lo, hi) and check that
// the tensors exactly tile it without holes or overlap.
static inline int bm_preload_span(
    const BmPreloadTensor *t, size_t n, uint64_t *out_lo, uint64_t *out_hi) {
    if (t == NULL || n == 0 || n > BM_PRELOAD_MAX_TENSORS || out_lo == NULL || out_hi == NULL) {
        return BM_PRELOAD_E_ARG;
    }
    uint64_t lo = UINT64_MAX;
    uint64_t hi = 0;
    uint64_t sum = 0;
    for (size_t i = 0; i < n; ++i) {
        if (t[i].marker > 1) return BM_PRELOAD_E_ARG;
        if (t[i].len == 0) return BM_PRELOAD_E_ARG;
        if (t[i].file_off > (uint64_t)INT64_MAX || t[i].len > (uint64_t)INT64_MAX - t[i].file_off) {
            return BM_PRELOAD_E_ARG;
        }
        if (t[i].marker) {
            if (t[i].len < 4) return BM_PRELOAD_E_ARG;
        } else {
            if (t[i].dst == NULL || t[i].dst_len < t[i].len) return BM_PRELOAD_E_ARG;
        }
        uint64_t end = t[i].file_off + t[i].len;
        if (t[i].file_off < lo) lo = t[i].file_off;
        if (end > hi) hi = end;
        if (sum > UINT64_MAX - t[i].len) return BM_PRELOAD_E_ARG;
        sum += t[i].len;
    }
    if (hi < lo || hi - lo != sum) return BM_PRELOAD_E_LAYOUT;
    if (hi - lo > (uint64_t)BM_PRELOAD_MAX_SPAN) return BM_PRELOAD_E_LAYOUT;
    *out_lo = lo;
    *out_hi = hi;
    return BM_PRELOAD_OK;
}

// One bounded pread loop over the whole span: retries EINTR, treats a short
// read (0 bytes) as EOF and never reads outside [lo, hi).
static inline int bm_preload_pread_span(int fd, uint64_t lo, uint64_t len, uint8_t *scratch) {
    uint64_t done = 0;
    while (done < len) {
        ssize_t got = pread(fd, scratch + done, (size_t)(len - done), (off_t)(lo + done));
        if (got < 0) {
            if (errno == EINTR) continue;
            return BM_PRELOAD_E_IO;
        }
        if (got == 0) return BM_PRELOAD_E_EOF;
        done += (uint64_t)got;
    }
    return BM_PRELOAD_OK;
}

// Verify every marker tensor from the private scratch span (before any
// destination byte is touched), then copy the payload ranges. Returns the
// 0-based index of a bad marker tensor through *bad_index when non-NULL.
static inline int bm_preload_validate_and_scatter(
    const BmPreloadTensor *t, size_t n, const uint8_t *span, uint64_t lo, size_t *bad_index) {
    for (size_t i = 0; i < n; ++i) {
        if (!t[i].marker) continue;
        uint64_t rel = t[i].file_off - lo;
        if (rel > UINT64_MAX - t[i].len || rel + t[i].len > UINT64_MAX) return BM_PRELOAD_E_ARG;
        if (bm_preload_u32_le(span + (size_t)rel) != BM_PRELOAD_MUL1_MARKER) {
            if (bad_index != NULL) *bad_index = i;
            return BM_PRELOAD_E_MARKER;
        }
    }
    for (size_t i = 0; i < n; ++i) {
        if (t[i].marker) continue;
        uint64_t rel = t[i].file_off - lo;
        memcpy(t[i].dst, span + (size_t)rel, (size_t)t[i].len);
    }
    return BM_PRELOAD_OK;
}

// Ensure *scratch has room for at least need bytes. The caller owns the
// buffer (Thread-local cache, or a worker's scratch freed when it exits).
static inline int bm_preload_scratch_reserve(uint8_t **scratch, size_t *cap, size_t need) {
    if (*scratch != NULL && *cap >= need) return BM_PRELOAD_OK;
    size_t want = need > (size_t)BM_PRELOAD_SCRATCH_FLOOR ? need : (size_t)BM_PRELOAD_SCRATCH_FLOOR;
    uint8_t *grown = (uint8_t *)realloc(*scratch, want);
    if (grown == NULL) return BM_PRELOAD_E_NOMEM;
    *scratch = grown;
    *cap = want;
    return BM_PRELOAD_OK;
}

// Full requested path: one pread of the contiguous span into scratch,
// validate markers, then 6 (or any number of) memcpy scatters.
// On any error no destination byte is modified.
static inline int bm_preload_one(
    int fd,
    const BmPreloadTensor *t,
    size_t n,
    uint8_t **scratch,
    size_t *scratch_cap,
    size_t *bad_index) {
    if (bad_index != NULL) *bad_index = SIZE_MAX;
    if (fd < 0 || scratch == NULL || scratch_cap == NULL) return BM_PRELOAD_E_ARG;
    uint64_t lo = 0, hi = 0;
    int st = bm_preload_span(t, n, &lo, &hi);
    if (st != BM_PRELOAD_OK) return st;
    size_t span_len = (size_t)(hi - lo);
    st = bm_preload_scratch_reserve(scratch, scratch_cap, span_len);
    if (st != BM_PRELOAD_OK) return st;
    st = bm_preload_pread_span(fd, lo, (uint64_t)span_len, *scratch);
    if (st != BM_PRELOAD_OK) return st;
    return bm_preload_validate_and_scatter(t, n, *scratch, lo, bad_index);
}

// Experimental alternative: one preadv scatters straight into the payload
// destinations and into small stack slots for the marker tensors, skipping
// the scratch copy entirely. Payload bytes may already be written when a
// marker fails (callers publish slots only after success).
static inline int bm_preload_preadv_exact(int fd, uint64_t lo, const struct iovec *iov, size_t niov) {
#ifdef __APPLE__
    // preadv is available through <sys/uio.h> when _DARWIN_C_SOURCE is set by
    // the translation unit; see bench/Makefile and metal_shim.m.
#endif
    uint64_t total = 0;
    for (size_t i = 0; i < niov; ++i) total += (uint64_t)iov[i].iov_len;
    if (total > (uint64_t)BM_PRELOAD_MAX_SPAN) return BM_PRELOAD_E_LAYOUT;
    struct iovec cur[BM_PRELOAD_MAX_TENSORS];
    if (niov == 0 || niov > BM_PRELOAD_MAX_TENSORS) return BM_PRELOAD_E_ARG;
    for (size_t i = 0; i < niov; ++i) cur[i] = iov[i];
    size_t first = 0;
    uint64_t done = 0;
    while (done < total) {
        ssize_t got = preadv(fd, cur + first, (int)(niov - first), (off_t)(lo + done));
        if (got < 0) {
            if (errno == EINTR) continue;
            return BM_PRELOAD_E_IO;
        }
        if (got == 0) return BM_PRELOAD_E_EOF;
        done += (uint64_t)got;
        size_t remaining = (size_t)got;
        while (first < niov && remaining >= cur[first].iov_len) {
            remaining -= cur[first].iov_len;
            cur[first].iov_base = (uint8_t *)cur[first].iov_base + cur[first].iov_len;
            cur[first].iov_len = 0;
            ++first;
        }
        if (first < niov && remaining > 0) {
            cur[first].iov_base = (uint8_t *)cur[first].iov_base + remaining;
            cur[first].iov_len -= remaining;
        }
    }
    return BM_PRELOAD_OK;
}

// preadv variant: tensors must be supplied in ascending file-offset order;
// every descriptor needs a valid destination (markers write into a 4-byte
// slot supplied by the caller in t[i].dst).
static inline int bm_preload_one_preadv(
    int fd, const BmPreloadTensor *t, size_t n, size_t *bad_index) {
    if (bad_index != NULL) *bad_index = SIZE_MAX;
    if (fd < 0) return BM_PRELOAD_E_ARG;
    uint64_t lo = 0, hi = 0;
    int st = bm_preload_span(t, n, &lo, &hi);
    if (st != BM_PRELOAD_OK) return st;
    for (size_t i = 1; i < n; ++i) {
        if (t[i].file_off <= t[i - 1].file_off) return BM_PRELOAD_E_ARG;
    }
    struct iovec iov[BM_PRELOAD_MAX_TENSORS];
    for (size_t i = 0; i < n; ++i) {
        if (t[i].dst == NULL || t[i].dst_len < t[i].len) return BM_PRELOAD_E_ARG;
        iov[i].iov_base = t[i].dst;
        iov[i].iov_len = (size_t)t[i].len;
    }
    st = bm_preload_preadv_exact(fd, lo, iov, n);
    if (st != BM_PRELOAD_OK) return st;
    for (size_t i = 0; i < n; ++i) {
        if (!t[i].marker) continue;
        if (bm_preload_u32_le(t[i].dst) != BM_PRELOAD_MUL1_MARKER) {
            if (bad_index != NULL) *bad_index = i;
            return BM_PRELOAD_E_MARKER;
        }
    }
    return BM_PRELOAD_OK;
}

// ---------------------------------------------------------------------------
// Batched preload shared by the Metal shim and the CPU benchmark.
// ---------------------------------------------------------------------------
//
// Persistent worker pool: up to BM_PRELOAD_MAX_THREADS slots. Slot 0 is the
// calling thread; slots 1..n-1 are lazily created pthreads kept for the
// lifetime of the process. Each slot owns a reusable scratch buffer (grown on
// demand), so a batch call neither creates threads nor allocates scratch in
// the steady state. Calls are serialized by a call mutex: concurrent callers
// are safe and simply execute their batches one after another.

#define BM_PRELOAD_MAX_GROUPS 64u
#define BM_PRELOAD_MAX_THREADS 8u

// Nano expert record template (NemoChonk 2.12 bpw shards): one contiguous
// 1,592,328-byte span per (layer, expert). File offsets are relative to the
// span start; payloads are scattered to six destinations ordered
// [w1.trellis, w1.suh, w1.svh, w2.trellis, w2.suh, w2.svh].
#define BM_PRELOAD_NANO_SPAN 1592328u
#define BM_PRELOAD_NANO_MARK0 9728u
#define BM_PRELOAD_NANO_MARK1 805892u

static const uint64_t bm_preload_nano_src_off[6] = {9732u, 0u, 1536u, 805896u, 796164u, 804356u};
static const uint64_t bm_preload_nano_len[6] = {786432u, 1536u, 8192u, 786432u, 8192u, 1536u};
static const uint64_t bm_preload_nano_stride[6] = {786432u, 1536u, 8192u, 786432u, 8192u, 1536u};

typedef struct BmPreloadPoolJob {
    int mode; // 0 = generic tensor groups, 1 = nano record groups
    int fd;
    const BmPreloadTensor *flat;
    const uint32_t *counts;
    const size_t *offsets;
    const uint64_t *nano_off;
    const uint64_t *nano_slots;
    const uint64_t *nano_dst;
    size_t ngroups;
    size_t nthreads;
    int use_preadv;
} BmPreloadPoolJob;

typedef struct BmPreloadPoolSlot {
    int status;
    size_t bad_group;
    size_t bad_index;
    uint8_t *scratch;
    size_t scratch_cap;
} BmPreloadPoolSlot;

typedef struct BmPreloadPool {
    pthread_mutex_t call_mu;
    pthread_mutex_t mu;
    pthread_cond_t work_cv;
    pthread_cond_t done_cv;
    pthread_t threads[BM_PRELOAD_MAX_THREADS];
    int thread_ok[BM_PRELOAD_MAX_THREADS]; // 0 = not created, 1 = running, -1 = failed
    uint64_t generation;
    size_t remaining;
    BmPreloadPoolJob job;
    BmPreloadPoolSlot slots[BM_PRELOAD_MAX_THREADS];
} BmPreloadPool;

static BmPreloadPool bm_preload_pool_storage;
static pthread_once_t bm_preload_pool_once = PTHREAD_ONCE_INIT;

static inline void bm_preload_pool_init_once(void) {
    BmPreloadPool *p = &bm_preload_pool_storage;
    pthread_mutex_init(&p->call_mu, NULL);
    pthread_mutex_init(&p->mu, NULL);
    pthread_cond_init(&p->work_cv, NULL);
    pthread_cond_init(&p->done_cv, NULL);
    p->generation = 0;
    p->remaining = 0;
    for (size_t i = 0; i < BM_PRELOAD_MAX_THREADS; ++i) {
        p->thread_ok[i] = 0;
        p->slots[i].status = BM_PRELOAD_OK;
        p->slots[i].bad_group = SIZE_MAX;
        p->slots[i].bad_index = SIZE_MAX;
        p->slots[i].scratch = NULL;
        p->slots[i].scratch_cap = 0;
    }
}

static inline BmPreloadPool *bm_preload_pool(void) {
    pthread_once(&bm_preload_pool_once, bm_preload_pool_init_once);
    return &bm_preload_pool_storage;
}

// Generic group runner (existing semantics: one contiguous 8-tenor span per
// group, optional preadv variant, first failing group reported).
static inline void bm_preload_pool_run_generic(
    const BmPreloadPoolJob *job, size_t tid, BmPreloadPoolSlot *slot) {
    slot->status = BM_PRELOAD_OK;
    slot->bad_group = SIZE_MAX;
    slot->bad_index = SIZE_MAX;
    for (size_t g = tid; g < job->ngroups; g += job->nthreads) {
        size_t cnt = (size_t)job->counts[g];
        const BmPreloadTensor *t = job->flat + job->offsets[g];
        size_t bad = SIZE_MAX;
        int st;
        if (job->use_preadv) {
            BmPreloadTensor local[BM_PRELOAD_MAX_TENSORS];
            BmPreloadTensor sorted[BM_PRELOAD_MAX_TENSORS];
            uint32_t markers[BM_PRELOAD_MAX_TENSORS];
            if (cnt > BM_PRELOAD_MAX_TENSORS) {
                slot->status = BM_PRELOAD_E_ARG;
                slot->bad_group = g;
                return;
            }
            for (size_t i = 0; i < cnt; ++i) {
                local[i] = t[i];
                if (local[i].marker) {
                    if (local[i].len != 4) {
                        slot->status = BM_PRELOAD_E_ARG;
                        slot->bad_group = g;
                        slot->bad_index = i;
                        return;
                    }
                    markers[i] = 0;
                    local[i].dst = (uint8_t *)&markers[i];
                    local[i].dst_len = 4;
                }
            }
            for (size_t i = 0; i < cnt; ++i) {
                size_t pos = i;
                while (pos > 0 && sorted[pos - 1].file_off > local[i].file_off) {
                    sorted[pos] = sorted[pos - 1];
                    --pos;
                }
                sorted[pos] = local[i];
            }
            st = bm_preload_one_preadv(job->fd, sorted, cnt, &bad);
        } else {
            st = bm_preload_one(job->fd, t, cnt, &slot->scratch, &slot->scratch_cap, &bad);
        }
        if (st != BM_PRELOAD_OK) {
            slot->status = st;
            slot->bad_group = g;
            slot->bad_index = bad;
            return;
        }
    }
}

// Nano record runner: one pread of the fixed record span into the persistent
// scratch, validate both 4-byte markers from the private scratch, then copy
// the six payloads straight into their slot destinations.
static inline void bm_preload_pool_run_nano(
    const BmPreloadPoolJob *job, size_t tid, BmPreloadPoolSlot *slot) {
    slot->status = BM_PRELOAD_OK;
    slot->bad_group = SIZE_MAX;
    slot->bad_index = SIZE_MAX;
    for (size_t g = tid; g < job->ngroups; g += job->nthreads) {
        uint64_t off = job->nano_off[g];
        uint64_t slot_index = job->nano_slots[g];
        int st = bm_preload_scratch_reserve(&slot->scratch, &slot->scratch_cap, (size_t)BM_PRELOAD_NANO_SPAN);
        if (st == BM_PRELOAD_OK) {
            st = bm_preload_pread_span(job->fd, off, (uint64_t)BM_PRELOAD_NANO_SPAN, slot->scratch);
        }
        if (st == BM_PRELOAD_OK) {
            if (bm_preload_u32_le(slot->scratch + BM_PRELOAD_NANO_MARK0) != BM_PRELOAD_MUL1_MARKER) {
                st = BM_PRELOAD_E_MARKER;
                slot->bad_index = 0;
            } else if (bm_preload_u32_le(slot->scratch + BM_PRELOAD_NANO_MARK1) != BM_PRELOAD_MUL1_MARKER) {
                st = BM_PRELOAD_E_MARKER;
                slot->bad_index = 4;
            }
        }
        if (st == BM_PRELOAD_OK) {
            for (size_t k = 0; k < 6; ++k) {
                uint8_t *dst = (uint8_t *)(uintptr_t)(job->nano_dst[k] + slot_index * bm_preload_nano_stride[k]);
                memcpy(dst, slot->scratch + bm_preload_nano_src_off[k], (size_t)bm_preload_nano_len[k]);
            }
        }
        if (st != BM_PRELOAD_OK) {
            slot->status = st;
            slot->bad_group = g;
            return;
        }
    }
}

static inline void bm_preload_pool_run_slot(
    const BmPreloadPoolJob *job, size_t tid, BmPreloadPoolSlot *slot) {
    if (job->mode == 1) {
        bm_preload_pool_run_nano(job, tid, slot);
    } else {
        bm_preload_pool_run_generic(job, tid, slot);
    }
}

static inline void *bm_preload_pool_worker_main(void *arg) {
    size_t tid = (size_t)(uintptr_t)arg;
    BmPreloadPool *p = &bm_preload_pool_storage;
    uint64_t seen = 0;
    pthread_mutex_lock(&p->mu);
    for (;;) {
        while (p->generation == seen) {
            pthread_cond_wait(&p->work_cv, &p->mu);
        }
        seen = p->generation;
        BmPreloadPoolJob job = p->job;
        int participated = tid < job.nthreads;
        pthread_mutex_unlock(&p->mu);
        if (participated) {
            bm_preload_pool_run_slot(&job, tid, &p->slots[tid]);
        }
        pthread_mutex_lock(&p->mu);
        if (participated) {
            p->remaining -= 1;
            if (p->remaining == 0) pthread_cond_signal(&p->done_cv);
        }
    }
    return NULL;
}

// Run a validated job on nthreads slots (slot 0 caller + persistent workers).
// Returns the status of the lowest-numbered failing group (0 = OK).
static inline int bm_preload_pool_dispatch(
    BmPreloadPool *p, const BmPreloadPoolJob *job, size_t nthreads,
    size_t *out_bad_group, size_t *out_bad_index) {
    if (out_bad_group != NULL) *out_bad_group = SIZE_MAX;
    if (out_bad_index != NULL) *out_bad_index = SIZE_MAX;
    if (nthreads == 0) nthreads = 1;
    if (nthreads > BM_PRELOAD_MAX_THREADS) nthreads = BM_PRELOAD_MAX_THREADS;
    if (nthreads > job->ngroups) nthreads = job->ngroups;
    if (nthreads == 0) return BM_PRELOAD_OK;
    if (nthreads == 1) {
        // Fast path: single-thread groups run inline on the caller with the
        // persistent slot-0 scratch; no pool mutex or worker wakeups.
        BmPreloadPoolJob one = *job;
        one.nthreads = 1;
        bm_preload_pool_run_slot(&one, 0, &p->slots[0]);
        if (p->slots[0].status != BM_PRELOAD_OK) {
            if (out_bad_group != NULL) *out_bad_group = p->slots[0].bad_group;
            if (out_bad_index != NULL) *out_bad_index = p->slots[0].bad_index;
        }
        return p->slots[0].status;
    }
    for (size_t i = 1; i < nthreads; ++i) {
        if (p->thread_ok[i] == 1 || p->thread_ok[i] == -1) continue;
        if (pthread_create(&p->threads[i], NULL, bm_preload_pool_worker_main, (void *)(uintptr_t)i) == 0) {
            pthread_detach(p->threads[i]);
            p->thread_ok[i] = 1;
        } else {
            p->thread_ok[i] = -1;
        }
    }
    size_t active = 0;
    for (size_t i = 1; i < nthreads; ++i) {
        if (p->thread_ok[i] == 1) active += 1;
    }
    BmPreloadPoolJob run = *job;
    run.nthreads = nthreads;
    if (active == 0) {
        // No worker could be created: process every slot inline on caller.
        bm_preload_pool_run_slot(&run, 0, &p->slots[0]);
        for (size_t i = 1; i < nthreads; ++i) {
            bm_preload_pool_run_slot(&run, i, &p->slots[i]);
        }
    } else {
        pthread_mutex_lock(&p->mu);
        p->job = run;
        p->generation += 1;
        p->remaining = active;
        pthread_cond_broadcast(&p->work_cv);
        pthread_mutex_unlock(&p->mu);
        bm_preload_pool_run_slot(&run, 0, &p->slots[0]);
        for (size_t i = 1; i < nthreads; ++i) {
            if (p->thread_ok[i] != 1) bm_preload_pool_run_slot(&run, i, &p->slots[i]);
        }
        pthread_mutex_lock(&p->mu);
        while (p->remaining > 0) pthread_cond_wait(&p->done_cv, &p->mu);
        pthread_mutex_unlock(&p->mu);
    }
    int result = BM_PRELOAD_OK;
    size_t first_bad_group = SIZE_MAX;
    size_t first_bad_index = SIZE_MAX;
    for (size_t i = 0; i < nthreads; ++i) {
        if (p->slots[i].status != BM_PRELOAD_OK && p->slots[i].bad_group < first_bad_group) {
            first_bad_group = p->slots[i].bad_group;
            first_bad_index = p->slots[i].bad_index;
            result = p->slots[i].status;
        }
    }
    if (out_bad_group != NULL && first_bad_group != SIZE_MAX) *out_bad_group = first_bad_group;
    if (out_bad_index != NULL && first_bad_index != SIZE_MAX) *out_bad_index = first_bad_index;
    return result;
}

// Process ngroups groups of tensors (flat layout, counts[g] tensors per group)
// using up to 'threads' threads (1..BM_PRELOAD_MAX_THREADS). Groups are
// distributed round-robin; each worker keeps its scratch between calls.
static inline int bm_preload_batch(
    int fd,
    const BmPreloadTensor *flat,
    const uint32_t *counts,
    size_t ngroups,
    uint32_t threads,
    int use_preadv,
    size_t *bad_group,
    size_t *bad_index) {
    if (bad_group != NULL) *bad_group = SIZE_MAX;
    if (bad_index != NULL) *bad_index = SIZE_MAX;
    if (fd < 0 || flat == NULL || counts == NULL || ngroups == 0 || ngroups > BM_PRELOAD_MAX_GROUPS) {
        return BM_PRELOAD_E_ARG;
    }
    size_t offsets[BM_PRELOAD_MAX_GROUPS];
    size_t total = 0;
    for (size_t g = 0; g < ngroups; ++g) {
        if (counts[g] == 0 || counts[g] > BM_PRELOAD_MAX_TENSORS) return BM_PRELOAD_E_ARG;
        offsets[g] = total;
        total += (size_t)counts[g];
        if (total > BM_PRELOAD_MAX_GROUPS * BM_PRELOAD_MAX_TENSORS) return BM_PRELOAD_E_ARG;
    }
    if (threads == 0) threads = 1;
    if (threads > BM_PRELOAD_MAX_THREADS) threads = BM_PRELOAD_MAX_THREADS;
    size_t nthreads = threads < ngroups ? (size_t)threads : ngroups;
    BmPreloadPool *p = bm_preload_pool();
    BmPreloadPoolJob job;
    job.mode = 0;
    job.fd = fd;
    job.flat = flat;
    job.counts = counts;
    job.offsets = offsets;
    job.nano_off = NULL;
    job.nano_slots = NULL;
    job.nano_dst = NULL;
    job.ngroups = ngroups;
    job.nthreads = nthreads;
    job.use_preadv = use_preadv;
    pthread_mutex_lock(&p->call_mu);
    int st = bm_preload_pool_dispatch(p, &job, nthreads, bad_group, bad_index);
    pthread_mutex_unlock(&p->call_mu);
    return st;
}

// Nano record batch: n experts (<=64) sharing one shard descriptor, each a
// contiguous BM_PRELOAD_NANO_SPAN record at file_offs[g], scattered to slot
// slots[g] of the six destination buffers whose host base addresses are
// dst_bases[0..5]. Marker validation happens in private scratch before any
// destination byte is written for that group.
static inline int bm_preload_nano_batch_core(
    int fd,
    const uint64_t *file_offs,
    const uint64_t *slots,
    size_t n,
    const uint64_t *dst_bases,
    size_t dst_bases_len,
    uint32_t threads,
    size_t *bad_group,
    size_t *bad_index) {
    if (bad_group != NULL) *bad_group = SIZE_MAX;
    if (bad_index != NULL) *bad_index = SIZE_MAX;
    if (fd < 0 || file_offs == NULL || slots == NULL || dst_bases == NULL
        || dst_bases_len != 6 || n == 0 || n > BM_PRELOAD_MAX_GROUPS) {
        return BM_PRELOAD_E_ARG;
    }
    for (size_t k = 0; k < 6; ++k) {
        if (dst_bases[k] == 0) return BM_PRELOAD_E_ARG;
        if (dst_bases[k] > UINT64_MAX - bm_preload_nano_stride[k]) return BM_PRELOAD_E_ARG;
    }
    for (size_t g = 0; g < n; ++g) {
        if (file_offs[g] > (uint64_t)INT64_MAX - (uint64_t)(BM_PRELOAD_NANO_SPAN - 1u)) {
            if (bad_group != NULL) *bad_group = g;
            return BM_PRELOAD_E_ARG;
        }
        for (size_t k = 0; k < 6; ++k) {
            // Check base + slot*stride cannot overflow uint64.
            if (slots[g] > (UINT64_MAX - dst_bases[k]) / bm_preload_nano_stride[k]) {
                if (bad_group != NULL) *bad_group = g;
                if (bad_index != NULL) *bad_index = k;
                return BM_PRELOAD_E_ARG;
            }
        }
    }
    if (threads == 0) threads = 1;
    if (threads > BM_PRELOAD_MAX_THREADS) threads = BM_PRELOAD_MAX_THREADS;
    size_t nthreads = threads < n ? (size_t)threads : n;
    BmPreloadPool *p = bm_preload_pool();
    BmPreloadPoolJob job;
    job.mode = 1;
    job.fd = fd;
    job.flat = NULL;
    job.counts = NULL;
    job.offsets = NULL;
    job.nano_off = file_offs;
    job.nano_slots = slots;
    job.nano_dst = dst_bases;
    job.ngroups = n;
    job.nthreads = nthreads;
    job.use_preadv = 0;
    pthread_mutex_lock(&p->call_mu);
    int st = bm_preload_pool_dispatch(p, &job, nthreads, bad_group, bad_index);
    pthread_mutex_unlock(&p->call_mu);
    return st;
}
