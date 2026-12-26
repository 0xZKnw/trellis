// Adapt Blood (pointer, length) slices to Accelerate's ILP64 entry points.
// Matrices are dense row-major except for the LAPACK calls (column-major).
#define ACCELERATE_NEW_LAPACK
#define ACCELERATE_LAPACK_ILP64
#include <Accelerate/Accelerate.h>
#include <stdint.h>

int32_t bm_qc_product(uint64_t m, uint64_t k, uint64_t n, uint64_t lda,
                      const float *a, size_t na, const float *b, size_t nb,
                      float *c, size_t nc) {
    if (!m || !k || !n || m > INT32_MAX || n > INT32_MAX || k > lda ||
        lda > INT32_MAX || (m - 1) * lda + k > na || k * n > nb || m * n > nc)
        return -1;
    cblas_sgemm(CblasRowMajor, CblasNoTrans, CblasNoTrans, m, n, k,
                1.0f, a, lda, b, n, 0.0f, c, n);
    return 0;
}

int32_t bm_qc_gram(uint64_t rows, uint64_t n, const float *x, size_t nx,
                   float *h, size_t nh) {
    if (!rows || !n || rows > INT32_MAX || n > INT32_MAX ||
        rows * n != nx || n * n != nh)
        return -1;
    cblas_ssyrk(CblasRowMajor, CblasUpper, CblasTrans, n, rows, 1.0f, x, n, 0.0f, h, n);
    return 0;
}

int32_t bm_qc_potrf(uint64_t size, double *a, size_t na) {
    if (!size || size > INT32_MAX || size * size != na) return -1;
    __LAPACK_int n = size, info = 0;
    char lower = 'L';
    dpotrf_(&lower, &n, a, &n, &info);
    return (int32_t)info;
}

int32_t bm_qc_solve16(double *a, size_t na, double *b, size_t nb) {
    if (na != 256 || nb != 256) return -1;
    __LAPACK_int n = 16, info = 0, pivot[16];
    dgesv_(&n, &n, a, &n, pivot, b, &n, &info);
    return (int32_t)info;
}

int32_t bm_qc_transposed(uint64_t m, uint64_t k, uint64_t n,
                         const float *a, size_t na, const float *b, size_t nb,
                         float *c, size_t nc) {
    if (!m || !k || !n || m > INT32_MAX || n > INT32_MAX || k > INT32_MAX ||
        m * k != na || k * n != nb || m * n != nc)
        return -1;
    cblas_sgemm(CblasRowMajor, CblasNoTrans, CblasTrans, m, n, k,
                1.0f, a, k, b, k, 0.0f, c, n);
    return 0;
}
