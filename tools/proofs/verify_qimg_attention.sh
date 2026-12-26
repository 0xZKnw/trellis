#!/bin/sh
# Model the production vector offsets and final writes. Metal arithmetic and
# SIMD reduction order are exercised separately by qimg_attention_tests.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/tb-qimg-attn.XXXXXXXX")
trap 'rm -r "$work"' EXIT
python3 - "$work/addresses.c" <<'PY'
import re
import sys
from pathlib import Path

src = Path("engine/src/models/qwen_image/qimg_dit.blood").read_text()
k = src.split("kernel void qd_img_attn(", 1)[1].split("\n}", 1)[0]
assert "pub const QD_HEADS: u64 = 32u64" in src and "pub const QD_HD: u64 = 128u64" in src
assert "enc.dispatch(QD_HEADS, (n_img + 3u64) / 4u64, 1u64, 32u64, 1u64, 1u64)?" in src
assert "uint T_text = cfg.x, N_img = cfg.y, heads = cfg.z;" in k
assert "if (row >= N_img) return;" in k
assert k.index("t < T_text;") < k.index("t < N_img;")
assert "float4 kv = float4(kt[kb]), vv = float4(vt[kb]);" in k
assert "float4 kv = ki[kb], vv = vi[kb];" in k
for i, (name, dtype) in enumerate(zip(("q", "kt", "vt", "ki", "vi", "out"),
                                       ("float4", "half4", "half4", "float4", "float4", "float4"))):
    assert f"{dtype} *{name} [[buffer({i})]]" in k
assert re.findall(r"qd_img_step\(r(\d), kv, vv\);", k) == list("0123") * 2
assert k.count("out[") == 4


def expr(var):
    text, = re.findall(r"\b" + var + " = ([^;]+);", k)
    return text


offsets = re.findall(r"ulong kb = ([^;]+);", k)
assert len(offsets) == 2 and offsets[0] == offsets[1]
# Choose any scalar of any live query row. Recover its unique dispatched
# group/lane and check all four reads and conditional writes in the group.
body = f"""
#include <stdint.h>
#include <assert.h>
typedef uint32_t uint;
typedef uint64_t ulong;
#define ulong(x) ((ulong)(x))
#define min(a,b) ((a)<(b)?(a):(b))
extern uint nondet_uint(void);
int main(void) {{
    uint heads=32u, N_img=nondet_uint(), target=nondet_uint(), channel=nondet_uint();
    uint h=nondet_uint(), t=nondet_uint(), T_text=nondet_uint();
    __CPROVER_assume(N_img>0 && N_img<=16384u && target<N_img);
    __CPROVER_assume(h<heads && channel<128u);
    struct {{ uint x,y; }} tgid = {{h,target/4u}}, tid2 = {{channel/4u,0}};
    uint row={expr("row")}, stride={expr("stride")}, base={expr("base")};
    assert(tgid.y<(N_img+3u)/4u && row<N_img);
    assert(row==tgid.y*4u && row<=target && target<row+4u);
    uint hits=0;
"""
for i, idx in enumerate("abcd"):
    assert f"QdImageRow r{i} = {{q[{idx}], float4(0.0f), -INFINITY, 0.0f}};" in k
    guard, = re.findall(r"^    (.*?)out\[" + idx + r"\] = qd_img_result\(r" + str(i) + r"\);$", k, re.M)
    body += f"""
    ulong {idx}={expr(idx)};
    assert({idx}*4u+3u<ulong(N_img)*heads*128u);
    {guard}{{
        assert(row+{i}u<N_img);
        assert({idx}*4u+channel%4u==(ulong(row+{i}u)*heads+h)*128u+channel);
        hits += (row+{i}u==target);
    }}
"""
body += f"""
    assert(hits==1u);
    ulong kb={offsets[0]};
    if(t<T_text || t<N_img) {{
        assert(kb*4u+channel%4u==(ulong(t)*heads+h)*128u+channel);
        if(t<T_text) assert(kb*4u+3u<ulong(T_text)*heads*128u);
        if(t<N_img) assert(kb*4u+3u<ulong(N_img)*heads*128u);
    }}
#ifdef COVER
    __CPROVER_cover(N_img==1u && T_text==0u && t==0u);
    __CPROVER_cover(N_img==6u && target==5u && t==0u && T_text==1u);
    __CPROVER_cover(N_img==7u && target==6u && t==6u && channel==127u);
    __CPROVER_cover(N_img==16384u && target==16383u && h==31u && channel==127u && t==16383u);
    __CPROVER_cover(T_text==UINT32_MAX && t==UINT32_MAX-1u && N_img==1024u);
#endif
}}
"""
Path(sys.argv[1]).write_text(body)
PY
"${CBMC:-cbmc}" "$work/addresses.c" --unwinding-assertions --unsigned-overflow-check
"${CBMC:-cbmc}" "$work/addresses.c" -DCOVER --cover cover
