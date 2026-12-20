// SPDX-License-Identifier: GPL-3.0-or-later
#include "nano/shard.hpp"
#include <assert.h>

static void checkSc(uint32_t width, uint32_t id, uint64_t start, uint64_t bytes) {
    Expert e;
    bool ok = nanoScExpert(width, id, start, bytes, e);
    uint64_t len = width == 32 ? 1592328 : 1985544;
    assert(ok == ((width == 32 || width == 40) && id < 512 && start >= 16 &&
                  bytes <= INT64_MAX && bytes >= len && start <= bytes-len));
    if (ok) {
        assert(e.in1 == id*len && e.out1 == e.in1+1536 && e.up == e.out1+8196);
        assert(e.in2 == e.up+len/2-9732 && e.out2 == e.in2+8192 && e.down == e.out2+1540);
        assert(e.down+len/2-9732 == (id+1)*len && 512*len < UINT32_MAX);
        assert(!(e.up%4 || e.down%4 || e.in2%4 || e.out2%4 || e.in1%8 || e.out1%8));
    }
}

static void checkQad(uint32_t width, uint32_t id, uint64_t w, uint64_t s, uint64_t bytes) {
    Expert e;
    bool ok = nanoQadExpert(width,id,w,s,bytes,e);
    assert(ok == (width == 32 && id < 512 && bytes <= INT64_MAX &&
                  bytes >= 1572864 && w <= bytes-1572864 &&
                  w >= 19456 && s >= 16 && s <= w-19456));
    if (ok) {
        assert(e.in1 == id*1592320 && e.out1 == e.in1+1536);
        assert(e.in2 == e.in1+9728 && e.out2 == e.in1+17920);
        assert(e.up == e.out2+1536 && e.down == e.up+786432);
        assert(e.down+786432 == (id+1)*1592320 && e.down+786432 <= 512*nanoQadStride());
        assert(e.k == 2 && e.pad == 0 && e.up%8 == 0 && e.in1%8 == 0);
    }
}

static void checkBlock(uint32_t start, uint32_t count) {
    NanoOffsets block;
    bool ok = nanoOffsets(start, count, block);
    assert(ok == (start % 128 == 0 && start < 2048 && count >= 1 && count <= 128));
    if (ok) {
        assert(block.input % 256 == 0 && block.output % 256 == 0 && block.routing % 256 == 0);
        assert(block.input + count * 1536 == (start + count) * 1536 &&
               block.input + count * 1536 <= 2048 * 1536);
        assert(block.output + count * 3072 == (start + count) * 3072 &&
               block.output + count * 3072 <= 2048 * 3072);
        assert(block.routing + count * 40 == (start + count) * 40 &&
               block.routing + count * 40 <= 2048 * 40);
    }
}

#ifdef NANO_CBMC
extern unsigned nondet_uint();
extern uint64_t nondet_u64();
int main() {
    checkSc(nondet_uint(), nondet_uint(), nondet_u64(), nondet_u64());
    checkQad(nondet_uint(), nondet_uint(), nondet_u64(), nondet_u64(), nondet_u64());
    checkBlock(nondet_uint(), nondet_uint());
}
#else
int main() {
    // Both files contain the full record, but only one fits a signed file offset.
    for (uint64_t bytes = INT64_MAX; bytes <= uint64_t(INT64_MAX) + 1; ++bytes) {
        checkSc(32, 511, bytes - 1592328, bytes);
        checkSc(40, 511, bytes - 1985544, bytes);
        checkQad(32, 511, bytes - 1572864, bytes - 1592320, bytes);
    }
    for (unsigned w=31; w<=41; ++w) {
        for (unsigned id=0; id<=512; ++id) {
            uint64_t src = (uint64_t(1)<<32)+1;
            checkSc(w,id,src,src+nanoScStride(w));
            checkSc(w,id,src,src+nanoScStride(w)-1);
            checkSc(w,id,UINT64_MAX,UINT64_MAX);
            checkQad(w,id,src,src-19456,src+1572864);
            checkQad(w,id,src,src-19455,src+1572864);
            checkQad(w,id,src,16,src+1572863);
            checkQad(w,id,UINT64_MAX,16,UINT64_MAX);
        }
    }
    for (uint32_t start = 0; start <= 2048; ++start) {
        for (uint32_t count = 0; count <= 129; ++count) checkBlock(start, count);
        checkBlock(start, UINT32_MAX);
    }
    checkBlock(UINT32_MAX, 128);
}
#endif
