#!/bin/sh
# Address proof for the two 8192-byte banks used by the eight-tile R4S1 loop.
# The QMM differential exercises the Metal input layout and floating point.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/tb-lfm-bank.XXXXXXXX")
trap 'rm -r "$work"' EXIT
python3 -B - "$work/addresses.c" <<'PY'
from pathlib import Path
import re
import sys
src = Path("engine/patches/exl3/mpp.blood").read_text()
k = src.split("inline void qmm_mpp_block_body(", 1)[1].split("\n}", 1)[0]
assert "constexpr uint CHUNK = R == 4u && S == 1u ? 8u : 1u;" in k
assert "for (uint step = 0; step < steps; step += CHUNK)" in k
assert k.count("for (uint u = 0u; u < CHUNK; ++u)")==1
assert k.count("uint k_tile = split + (step + u) * S;")==1
assert k.count("threadgroup half* tile = bank + u * BK * BN;")==1
assert "BM, BN, BK * CHUNK, false, false, false," in k
assert k.count("int(BK * CHUNK)")==2
assert "uint k_tile = split + step * S;" in k
assert "threadgroup half* tile = bank;" in k
assert "row_base * m.rows + k_tile * BK," in k
assert "constexpr uint BN = 32;" in k and "constexpr uint BK = 16;" in k
assert "uint w = tid + n * NTHREADS;" in k and "uint lane_w = (w >> 1) & 31u;" in k
assert "uint ct = (w >> 6) % (BN / 16);" in k and "uint grp = w & 1u;" in k
assert "uint rr = lane_w & 3u;" in k and "uint c = lane_w >> 2;" in k
assert "threadgroup_barrier(mem_flags::mem_threadgroup);" in k
assert "m.rows % 128u64 != 0" in src and "const uint steps = (m.rows >> 4) / S;" in k
assert src.count(", 4, 1, 4096)")==5
assert "slots[n] = (2u * rr) * BN + ct * 16u + c + grp * 8u;" in k
assert re.findall(r"tile\[([^\]]+)\] =",k)==["slot", "slot + BN", "slot + 8u * BN", "slot + 9u * BN"]
def expr(needle):
    return k.split(needle,1)[1].split(";",1)[0]
Path(sys.argv[1]).write_text(f"""
#include <assert.h>
typedef unsigned int uint;
extern uint nondet_uint(void);
int main(void) {{
    enum {{ BN=32, BK=16, S=1, split=0, CHUNK=8 }};
    uint rows=nondet_uint(), tid=nondet_uint(), step=nondet_uint(), u=nondet_uint();
    __CPROVER_assume(rows>=128 && rows<=7680 && !(rows%128));
    __CPROVER_assume(tid<128 && step<rows/16 && !(step%CHUNK) && u<CHUNK);
    uint k_tile={expr("uint k_tile = ")};
    uint bank={expr("threadgroup half* bank = tiles + ")};
    uint tile=bank+({expr("threadgroup half* tile = bank + ")});
    uint ct=tid/64, grp=tid%2, c=tid/8%8, rr=tid/2%4;
    uint slot={expr("slots[n] = ")};
    assert(k_tile==step+u && k_tile<rows/16 && k_tile*BK+15<rows);
    assert(step*BK+CHUNK*BK<=rows);
    assert(tile+slot+9*BN<2*CHUNK*BK*BN && slot+9*BN<BK*BN);
    assert((tile+slot-bank)/(BK*BN)==u);
    assert((tile+slot+9*BN-bank)/(BK*BN)==u);
    assert(slot/BN==2*rr && slot%BN==ct*16+c+grp*8);
    assert(ct*64+c*8+rr*2+grp==tid);
    assert(slot/BN+9<16 && (slot/BN)%2==0);
    uint nextstep=step+CHUNK;
    uint next={expr("threadgroup half* bank = tiles + ").replace("step","nextstep")};
    assert((next>bank?next-bank:bank-next)==CHUNK*BK*BN);
#ifdef COVER
    __CPROVER_cover(step==0 && tid==0 && u==0 && tile==0);
    __CPROVER_cover(rows==7680 && step+CHUNK==480 && tid==127 && u==CHUNK-1 && tile+slot+9*BN==2*CHUNK*BK*BN-1);
    __CPROVER_cover(k_tile==CHUNK && bank==CHUNK*BK*BN);
#endif
}}
""")
PY
"${CBMC:-cbmc}" "$work/addresses.c" --unsigned-overflow-check --unwinding-assertions
"${CBMC:-cbmc}" "$work/addresses.c" -DCOVER --cover cover
