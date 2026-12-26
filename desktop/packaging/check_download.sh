#!/bin/sh
# CPU only. The session's test URL protocol answers every request locally.
set -eu
cd "$(dirname "$0")"
work=$(mktemp -d "${TMPDIR:-/tmp}/trellis-download.XXXXXXXX")
trap 'rm -r "$work"' EXIT
mkdir "$work/home" "$work/temp"
clang -std=c23 -Wall -Wextra -Werror -Wno-nullability-completeness -fobjc-arc \
    -fsanitize=address,undefined -framework AppKit -framework WebKit -framework Carbon \
    -framework PDFKit -framework UniformTypeIdentifiers -framework UserNotifications -framework Vision -framework Speech \
    -framework AVFoundation check_download.m -o "$work/check"
HOME="$work/home" CFFIXED_USER_HOME="$work/home" TMPDIR="$work/temp" "$work/check"

if [ "${1:-}" = --cbmc ]; then
    # Extract the production C arithmetic only. NSURLSession, ARC and the
    # filesystem are exercised by the integration test above.
    {
        printf '#include <stdint.h>\n#include <stdbool.h>\n#include <assert.h>\n'
        sed -n '/^static bool trellis_chunk_fits(/,/^}/p' ../app/macos/preview_mac.m
        cat <<'PROOF'
extern uint64_t nondet_u64(void);
int main(void) {
    uint64_t r = nondet_u64(), n = nondet_u64(), limit = nondet_u64();
    bool ok = trellis_chunk_fits(r, n, limit);
    if (ok) { assert(r + n <= limit); }
    else if (UINT64_MAX - r >= n) { assert(r + n > limit); }
#ifdef COVER
    __CPROVER_cover(ok && n > 0 && r > 0 && r + n == limit);
    __CPROVER_cover(!ok && r > limit);
    __CPROVER_cover(!ok && n > UINT64_MAX - r);
#endif
}
PROOF
    } > "$work/chunk.c"
    "${CBMC:-cbmc}" "$work/chunk.c" --unwinding-assertions --unsigned-overflow-check
    "${CBMC:-cbmc}" "$work/chunk.c" -DCOVER --cover cover
fi
