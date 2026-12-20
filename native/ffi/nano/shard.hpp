// SPDX-License-Identifier: GPL-3.0-or-later
#pragma once
#include <stdint.h>

struct Expert { uint32_t up, down, in1, out1, in2, out2, k, pad; };

// SC contains two complete [scales, MUL1 marker, words] projections.
// File offsets may be unaligned and >4 GiB. Each staged slot starts at
// an 8-byte boundary; the second scale vector is only 4-byte aligned.
inline uint32_t nanoScStride(uint32_t width) {
    return width == 32 || width == 40 ? 2 * (9732 + width * 24576) : 0;
}

inline bool nanoScExpert(uint32_t width, uint32_t id, uint64_t src, uint64_t bytes, Expert& e) {
    uint32_t stride = nanoScStride(width);
    // Keep INT64_MAX apart from src < 16: CBMC 6.11 misparses the glibc expansion.
    if (!stride || id >= 512 || bytes > INT64_MAX) return false;
    if (src < 16 || src > bytes || stride > bytes-src) return false;
    uint32_t first = id * stride, second = first + stride/2;
    e.up = first+9732;
    e.down = second+9732;
    e.in1 = first;
    e.out1 = first+1536;
    e.in2 = second;
    e.out2 = second+8192;
    e.k = 2;
    e.pad = 0;
    return true;
}

// Two direct reads into one slot. The shader uses the same MUL1 codebook;
// its offsets address only the four vectors and the two matrices.
inline uint32_t nanoQadScales() { return 2 * (1536 + 8192); }
inline uint32_t nanoQadWords() { return 2 * 786432; }
inline uint32_t nanoQadStride() { return nanoQadScales() + nanoQadWords(); }
inline bool nanoQadExpert(uint32_t width, uint32_t id, uint64_t words, uint64_t scales,
                          uint64_t bytes, Expert& e) {
    if (width != 32 || id >= 512 || bytes > INT64_MAX || scales < 16 ||
        scales > words || words - scales < nanoQadScales() ||
        words > bytes || bytes - words < nanoQadWords()) return false;
    e.in1 = id * nanoQadStride();
    e.out1 = e.in1 + 1536;
    e.in2 = e.out1 + 8192;
    e.out2 = e.in2 + 8192;
    e.up = e.in1 + nanoQadScales();
    e.down = e.up + 786432;
    e.k = 2;
    e.pad = 0;
    return true;
}

inline bool nanoSpanFits(uint32_t bytes, uint32_t off, uint32_t len) {
    return off % 8 == 0 && off >= 16 && off <= bytes && len <= bytes - off;
}

// Rust checks the complete safetensors layout and rejects aliases. Bound
// every range again at the ABI before launching any parallel file reads.
inline bool validExpert(const Expert& e, uint32_t bytes) {
    return (e.k == 1 || e.k == 2) && e.pad == 0 &&
           nanoSpanFits(bytes, e.up, 786432) && nanoSpanFits(bytes, e.down, 393216 * e.k) &&
           nanoSpanFits(bytes, e.in1, 1536) && nanoSpanFits(bytes, e.out1, 8192) &&
           nanoSpanFits(bytes, e.in2, 8192) && nanoSpanFits(bytes, e.out2, 1536);
}

// Byte offsets into the layer-wide Metal buffers. Only the scratch, plan
// and dispatch geometry remain local to each 128-token block.
struct NanoOffsets { uint32_t input, routing, output; };

inline bool nanoOffsets(uint32_t start, uint32_t count, NanoOffsets& offsets) {
    if (start >= 2048 || start % 128 || !count || count > 128) return false;
    offsets.input = start * 768 * 2;
    offsets.routing = start * 10 * 4;
    offsets.output = start * 768 * 4;
    return true;
}
