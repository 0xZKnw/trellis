#!/bin/sh
# CBMC 6.11.0, arm64 macOS. Check the real slice adapter with BLAS/LAPACK
# contracts, then the scalar addressing expressions extracted from the MSL.
# Numerical behavior and Metal scheduling are covered by separate Blood tests.
set -eu
cd "$(dirname "$0")/../.."
cbmc=${CBMC:-cbmc}
"$cbmc" --version
mkdir -p .bench
work=$(mktemp -d .bench/qconvert-proof.XXXXXX)
echo "Reports in $PWD/$work"
mkdir "$work/Accelerate"
cat > "$work/Accelerate/Accelerate.h" <<'HEADER'
#include <stdint.h>
#include <stddef.h>
#include <assert.h>
typedef int64_t __LAPACK_int;
enum { CblasRowMajor, CblasNoTrans, CblasUpper, CblasTrans };
static void cblas_sgemm(int fmt, int ta, int tb, int64_t m, int64_t n, int64_t k,
    float alpha, const float *a, int64_t lda, const float *b, int64_t ldb,
    float beta, float *c, int64_t ldc) {
    assert(fmt == CblasRowMajor && ta == CblasNoTrans);
    assert(m > 0 && n > 0 && k > 0 && lda >= k && ldc == n);
    assert((tb == CblasNoTrans && ldb == n) || (tb == CblasTrans && ldb == k));
    assert(alpha == 1.0f && beta == 0.0f);
}
static void cblas_ssyrk(int fmt, int uplo, int trans, int64_t n, int64_t k,
    float alpha, const float *a, int64_t lda, float beta, float *c, int64_t ldc) {
    assert(fmt == CblasRowMajor && uplo == CblasUpper && trans == CblasTrans);
    assert(n > 0 && k > 0 && lda == n && ldc == n);
    assert(alpha == 1.0f && beta == 0.0f);
}
static void dpotrf_(char *uplo, int64_t *n, double *a, int64_t *lda, int64_t *info) {
    assert(*uplo == 'L' && *n > 0 && *n == *lda);
    *info = 0;
}
static void dgesv_(int64_t *n, int64_t *nrhs, double *a, int64_t *lda,
    int64_t *pivots, double *b, int64_t *ldb, int64_t *info) {
    assert(*n == 16 && *nrhs == 16 && *lda == 16 && *ldb == 16);
    assert(__CPROVER_w_ok(pivots, 16 * sizeof(*pivots)));
    *info = 0;
}
HEADER
cat > "$work/shim.c" <<'SHIM'
#include "qconvert_codec_accel.m"
extern uint64_t nondet_u64(void);
int main(void) {
    // Product call sites, arbitrary slice lengths. Mock functions
    // check the shape and ABI and never dereference matrix storage.
    uint64_t width = ((nondet_u64() & 63) + 1) * 128;
    uint64_t m = width, k = 128, n = 128, lda = 128;
    uint64_t rows = nondet_u64() & 16383;
    __CPROVER_assume(rows >= 2 && rows <= 8192);
    switch (nondet_u64() & 3) {
        case 0: break;
        case 1: m = 128; n = width; break;
        case 2: m = rows; __CPROVER_assume(rows < 192); break;
        case 3: k = 16; n = 16; lda = width; break;
    }
    size_t na = nondet_u64(), nb = nondet_u64(), nc = nondet_u64();
    float a, b, c;
    double x, y;
    int product = bm_qc_product(m, k, n, lda, &a, na, &b, nb, &c, nc);
    int gram = bm_qc_gram(rows, width, &a, na, &c, nc);
    int potrf = bm_qc_potrf(width, &x, na);
    int solve = bm_qc_solve16(&x, na, &y, nb);
    uint64_t outputs = ((nondet_u64() & 63) + 1) * 128;
    uint64_t chunk = (nondet_u64() & 127) + 1;
    int dense = bm_qc_product(chunk, width, outputs, width, &a, na, &b, nb, &c, nc);
    int transposed = bm_qc_transposed(rows, width, outputs, &a, na, &b, nb, &c, nc);
    if (!product) {
        assert(m > 0 && k > 0 && n > 0 && lda >= k);
        assert((m - 1) * lda + k <= na && k * n <= nb && m * n <= nc);
    }
    if (!gram) assert(rows * width == na && width * width == nc);
    if (!potrf) assert(width * width == na);
    if (!solve) assert(na == 256 && nb == 256);
    if (!dense) assert((chunk - 1) * width + width <= na && width * outputs <= nb && chunk * outputs <= nc);
    if (!transposed) assert(rows * width == na && width * outputs == nb && rows * outputs == nc);
#ifdef CHECK_COVERAGE
    __CPROVER_cover(!product && k == 128 && n == 128 && m == 8192);
    __CPROVER_cover(!product && k == 128 && n == 8192 && m == 128);
    __CPROVER_cover(!product && k == 128 && n == 128 && m == 191);
    __CPROVER_cover(!product && k == 16 && n == 16 && m == 8192);
    __CPROVER_cover(!gram && rows == 8192 && width == 8192);
    __CPROVER_cover(!potrf && width == 8192);
    __CPROVER_cover(!solve);
    __CPROVER_cover(product != 0);
    __CPROVER_cover(gram != 0);
    __CPROVER_cover(potrf != 0);
    __CPROVER_cover(solve != 0);
    __CPROVER_cover(!dense && chunk == 128 && width == 8192 && outputs == 8192);
    __CPROVER_cover(!transposed && rows == 8192 && width == 8192 && outputs == 8192);
    __CPROVER_cover(dense != 0);
    __CPROVER_cover(transposed != 0);
#endif
    return 0;
}
SHIM

src=engine/src/conversion/qconvert_codec.blood
{
    echo '#include <assert.h>'
    echo 'typedef unsigned uint;'
    sed -n '/^inline uint qc_address(/,/^}/p' "$src" | sed '1s/^inline/static inline/'
    cat <<'ADDRESS'
extern unsigned nondet_uint(void);
int main(void) {
    uint t = nondet_uint() & 255, u = nondet_uint() & 255;
    uint stride = 128 * ((nondet_uint() & 63) + 1);
    uint a = qc_address(t, stride);
    assert(a < 16 * stride && a % stride < 16);
    if (t != u) assert(a != qc_address(u, stride));
    unsigned short states[256];
    __CPROVER_havoc_object(states);
    uint logical = nondet_uint();
    __CPROVER_assume(logical < 16 * RATE);
    uint bit = nondet_uint() & 15, word = nondet_uint();
ADDRESS
    sed -n '/uint at = logical /,/word = (word <</p' "$src"
    cat <<'PACK'
    assert(at / RATE == logical / RATE * 16 + (logical % RATE * 16 + bit) / RATE);
    assert(at % RATE == (logical % RATE * 16 + bit) % RATE);
    assert((logical ^ 1) < 16 * RATE);
    return 0;
}
PACK
} > "$work/metal.c"
grep -q 'word = (word <<' "$work/metal.c"

check_codec() {
    report=$1
    shift
    if ! "$cbmc" --arch arm64 --os macos --unwind 1 --slice-formula \
        --unsigned-overflow-check --unwinding-assertions "$@" > "$work/$report.log" 2>&1; then
        cat "$work/$report.log"
        exit 1
    fi
    echo "$report"
    tail -2 "$work/$report.log"
}
check_codec shim "$work/shim.c" -I "$work" -I engine/src/shim
"$cbmc" --arch arm64 --os macos --unwind 1 --cover cover -DCHECK_COVERAGE \
    "$work/shim.c" -I "$work" -I engine/src/shim > "$work/coverage.log" 2>&1
grep '15 of 15 covered' "$work/coverage.log"
for k in 2 3 4 5 6 7 8; do
    check_codec "metal-k$k" "$work/metal.c" "-DRATE=$k"
done
