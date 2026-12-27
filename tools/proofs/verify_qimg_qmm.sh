#!/bin/sh
# One arbitrary wide image tile and packed word, using the constants of
# qd_exl3_qmm_impl. The FP16 device result is checked in qimg_qmm_tests.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/tb-qimg-qmm.XXXXXXXX")
trap 'rm -r "$work"' EXIT
python3 - "$work/qmm.c" <<'PY'
from pathlib import Path
import re
import sys
src = Path("engine/src/models/qwen_image/qimg_dit.blood").read_text()
body = src.split("static inline void qd_exl3_qmm_impl(",1)[1].split("\n}",1)[0]
for token in (
    "qd_exl3_qmm_impl<64u, 4u, 4u, 128u>(",
    "threadgroup half shared_buf[2u * 128u * 32u];",
    "constexpr uint STEP_TILES = OP_K == 128u ? 8u : 2u;",
    "input > 0 && output > 0 && input % 128u64 == 0 && output % 128u64 == 0",
    "!qd_aligned_projection(inf, outf)", "part += OP_K / BK",
    "tile_k += STEP_TILES", "(tile_k + part) * 16u", "tile + part * 16u * BN",
    "(step & 1u) * (STEP_TILES * BK * BN)",
    "tile[slot + 9u * BN]", "ulong(tile_k) * tiles_n * PACKED_U32",
    "enc.dispatch(layer.out_dim / 32u64, row_groups, 1u64, 32u64 * rg",
    "uint row_block = tgpos.y * ROW_GROUP + simdgroup;",
    "if (active)", "if (tile_k + part < depth_tiles)",
):
    assert token in src, token
start = body.index("uint window =")
end = body.index(";",body.index("slots[n] ="))+1
calc = body[start:end].replace("[n]","")
calc = re.sub(r"\b(int|uint)\(", r"(\1)(", calc)
calc = re.sub(r"\b(word[01]|shifts|depth_tile|slots|decodes) =",r"uint \1 =",calc)
assert "uint word0 =" in calc and "uint slots =" in calc
program = """
#include <assert.h>
typedef unsigned int uint;
uint nondet_uint(void);
int main(void) {
    const uint BN=32, BK=16, STEP_TILES=8, PACKED_U32=32, K_BITS=4;
    const uint TILE_WINDOWS=128, WINDOWS=1024, THREADS=128, BM=64;
    uint group_thread=nondet_uint(), n=nondet_uint(), step=nondet_uint();
    uint M=nondet_uint(), K=nondet_uint(), N=nondet_uint(), row_group=nondet_uint();
    uint column_block=nondet_uint();
    __CPROVER_assume(M>=64 && M<=16384 && M%64==0);
    __CPROVER_assume((K==128 || K==4096 || K==12288) && (N==128 || N==4096 || N==12288));
    __CPROVER_assume(group_thread<128 && n<8 && step<K/128);
    __CPROVER_assume(column_block<N/32 && row_group<(M+255)/256);
    uint tiles_n=N/16;
    @CALC@
    assert(decodes && window < 1024 && k_tile == n);
    assert(column_tile < 2 && tile_n < tiles_n);
    assert(lane < 32 && group < 2 && first <= 252);
    assert(shifts == 0 || shifts == 16);
    assert(word0/32 == n*tiles_n + tile_n && word1/32 == word0/32);
    assert(word1%32 == lane && word0%32 == ((lane+31)%32));
    assert(slots/BN/16 == n && slots%BN/16 == column_tile);
    assert(slots%BN%16 == lane/4 + 8*group && slots/BN%16 == 2*(lane%4));
    assert(slots+9*BN < 4096);
    uint bank=(step&1u)*STEP_TILES*BK*BN;
    assert(bank+slots+9*BN < 8192);
    uint tile_k=step*8;
    assert(tile_k+depth_tile < K/16);
    uint base=tile_k*tiles_n*PACKED_U32;
    assert(base+word0 < K*N/8 && base+word1 < K*N/8);
    uint row_block=row_group*4 + group_thread/32;
    if (row_block<M/BM) {
        uint last=row_block*BM + 63;
        assert(last < M);
        assert(last*K+tile_k*16+127 < M*K);
        assert(last*N+column_block*BN+31 < M*N);
    }
#ifdef COVER
    __CPROVER_cover(group_thread==0 && step==0 && n==0 && K==128 && M==64);
    __CPROVER_cover(step==95 && K==12288 && group_thread==127 && n==7 && N==4096);
    __CPROVER_cover(step==31 && K==4096 && N==12288 && column_block==383);
    __CPROVER_cover(M==320 && row_block==7);
    __CPROVER_cover(M==1024 && row_block==15 && N==4096 && n==1);
    __CPROVER_cover(M==16384 && row_block==255 && N==12288 && K==4096 && n==7);
#endif
}
"""
Path(sys.argv[1]).write_text(program.replace("@CALC@",calc))
PY
"${CBMC:-cbmc}" "$work/qmm.c" --unsigned-overflow-check
"${CBMC:-cbmc}" "$work/qmm.c" -DCOVER --cover cover
