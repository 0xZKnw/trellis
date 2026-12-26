#!/bin/sh
# CBMC checks one lane of the actual MSL rounding helper. Clang exercises
# the same helper on vectors in a CPU model of the 128-point output FWHT.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/tb-muse-down.XXXXXXXX")
trap 'rm -r "$work"' EXIT
sed -n '/^inline float4 muse_down_round(/,/^}/p' \
    engine/src/models/muse/muse_qmm_shader.blood > "$work/round.h"
test -s "$work/round.h"

cat > "$work/lane.c" <<'C'
#include <assert.h>
#include <stdbool.h>
typedef __CPROVER_floatbv[16][10] half;
typedef float float4;
#define float4(x) ((float)(x))
#define half4(x) ((half)(x))
#define select(a,b,m) ((m) ? (b) : (a))
#define isinf(x) (__builtin_isinf_sign(x) != 0)
#include "round.h"

int main(void) {
    // At most 128 finite halves summed, normalized by sqrt(128), then
    // multiplied by another half. This includes all intermediate roundings.
    float x;
    __CPROVER_havoc_object(&x);
    __CPROVER_assume(x >= -0x1p36f && x <= 0x1p36f);
    float h = muse_down_round(x, false);
    float y = muse_down_round(x, true);
    assert(y >= -0x1p36f && y <= 0x1p36f);
    assert(isinf(h) || h == y);
    assert(!isinf(h) || (x>=65520.f && y>=65536.f) || (x<=-65520.f && y<=-65536.f));
    // Independent nearest-even oracle for the 13 discarded significand bits.
    union { float value; unsigned bits; } xb={x}, yb={y}, hb={h};
    unsigned want = (xb.bits + 4095u + ((xb.bits >> 13u) & 1u)) & ~8191u;
    assert((x > -65520.f && x < 65520.f) ? yb.bits == hb.bits : yb.bits == want);
    assert(isinf(h) == (x >= 65520.f || x <= -65520.f));
#ifdef COVERAGE
    __CPROVER_cover(x==0.f && y==0.f);
    __CPROVER_cover(x==-65504.f && y==x);
    __CPROVER_cover(x==65520.f && y==65536.f);
    __CPROVER_cover(x==-65520.f && y==-65536.f);
    __CPROVER_cover(x==65568.f && y==65536.f);
    __CPROVER_cover(x==65632.f && y==65664.f);
    __CPROVER_cover(x==-0x1p36f && y==x);
    __CPROVER_cover(x==0x1p36f && y==x);
#endif
}
C
proof() {
    "${CBMC:-cbmc}" --arch arm64 --os macos --slice-formula --unwind 1 "$@"
}
proof --unwinding-assertions "$work/lane.c"
proof -DCOVERAGE --cover cover "$work/lane.c" > "$work/coverage"
cat "$work/coverage"
grep -q '8 of 8 covered' "$work/coverage"

cat > "$work/walsh.cpp" <<'CPP'
#include <cassert>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <cstdio>
#include <random>
#include <cstddef>
using float4 = float __attribute__((ext_vector_type(4)));
using half4 = _Float16 __attribute__((ext_vector_type(4)));
using bool4 = int __attribute__((ext_vector_type(4)));
static inline float4 tf(half4 v) { return __builtin_convertvector(v, float4); }
static inline half4 th(float4 v) { return __builtin_convertvector(v, half4); }
static inline bool4 isinf(float4 h) {
    return bool4{int(std::isinf(h[0])),int(std::isinf(h[1])),int(std::isinf(h[2])),int(std::isinf(h[3]))};
}
static inline float4 select(float4 a,float4 b,bool4 m) { for(int i=0;i<4;i++) if(m[i]) a[i]=b[i]; return a; }
#define float4(x) tf(x)
#define half4(x) th(x)
#include "round.h"
#undef float4
#undef half4
static inline uint32_t bits(float v) { uint32_t x; std::memcpy(&x,&v,sizeof x); return x; }
static inline float val(uint32_t x) { float v; std::memcpy(&v,&x,sizeof v); return v; }
static inline float at(uint16_t x) { _Float16 g; std::memcpy(&g,&x,sizeof x); return float(g); }
static inline float gold(float v) {
    if(std::fabs(v)<65520.f) return float((_Float16)v);
    uint32_t x=bits(v);
    return val((x+4095u+((x>>13)&1u))&~8191u);
}
static void rotate(float *v,const float *s,bool extend) {
    for(int stage=1;stage<128;stage*=2) {
        for(int i=0;i<128;i++) if(!(i & stage)) {
            float a = v[i], b=v[i+stage];
            v[i] = a+b; v[i+stage] = a-b;
        }
        if(stage==8 || stage==64)
            for(int i=0;i<128;i+=4) {
                float4 in; std::memcpy(&in,v+i,sizeof in);
                float4 out=muse_down_round(in,extend);
                for(int j=0;j<4;j++) if(extend) assert(bits(out[j])==bits(gold(in[j])));
                std::memcpy(v+i,&out,sizeof out);
            }
    }
    for(int i=0;i<128;i+=4) {
        float4 in,scale;
        std::memcpy(&in,v+i,sizeof in);
        std::memcpy(&scale,s+i,sizeof scale);
        float4 h=muse_down_round(in*0.08838834764831845f,extend);
        float4 out=extend?muse_down_round(h*scale,true):tf(th(h)*th(scale));
        for(int j=0;j<4;j++) if(extend) {
            assert(bits(out[j])==bits(gold(gold(in[j]*0.08838834764831845f)*scale[j])));
            assert(std::isfinite(out[j]));
        }
        std::memcpy(v+i,&out,sizeof out);
    }
}
int main() {
    std::mt19937 engine(7109);
    size_t unchanged=0, fixed=0;
    for(int k=0;k<2048;k++) {
        float x[128]{},s[128]{},stock[128]{};
        for(int j=0;j<128;j++) {
            s[j]=1.f;
            if(k==0||k==1) {
                if(j==0)x[j]=k==0 ? 16384.f : 1.f;
                if(j==1)s[j]=128.f;
            } else if(k==2) x[j]=((j&1)==((j>>5)&1))?1024.f:-1024.f;
            else if(k==3) x[j]=-8192.f;
            else if(k==4) x[j]=s[j]=65504.f;
            else {
                const uint16_t limit=k%2 ? 0x7bff : 0x3fff;
                x[j]=at((engine()&limit)|(engine()&0x8000));
                s[j]=at((engine()&limit)|(engine()&0x8000));
            }
        }
        std::memcpy(stock,x,sizeof x);
        rotate(stock,s,false); rotate(x,s,true);
        for(int i=0;i<128;i++) {
            if(std::isfinite(stock[i])) { assert(bits(stock[i])==bits(x[i]));unchanged++; }
            else fixed++;
        }
        if(k==0) assert(!std::isfinite(stock[1])&&x[1]==185344.f);
        if(k==1) assert(x[0]==0.08837890625f);
        if(k==2) assert(!std::isfinite(stock[33])&&x[33]==11584.f);
        if(k==3) assert(!std::isfinite(stock[0])&&x[0]==-92672.f);
    }
    std::printf("2048 Walsh vectors: %zu finite unchanged, %zu non-finite repaired\n",unchanged,fixed);
    for(uint32_t u=0;u<65536;u++) {
        const float h=at(u);
        float4 v={h,65520.f,-65520.f,-h};
        float4 w=muse_down_round(v,true);
        if(std::isnan(h)) {assert(std::isnan(w[0]));assert(std::isnan(w[3]));}
        else {assert(bits(h)==bits(w[0]));assert(bits(-h)==bits(w[3]));}
        assert(w[1]==65536.f&&w[2]==-65536.f);
    }
    std::puts("65536 half patterns preserved, including NaN class");
}
CPP
"${CXX:-clang++}" -std=c++17 -O1 -fno-fast-math -Wall -Wextra -Werror \
    -fsanitize=address,undefined -fno-sanitize-recover=all "$work/walsh.cpp" -o "$work/walsh"
"$work/walsh"
