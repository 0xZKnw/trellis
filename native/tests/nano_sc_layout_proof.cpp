#include "../ffi/nano_sc_layout.h"

extern unsigned long long nondet_size();
extern bool nondet_bool();
extern "C" void __CPROVER_assert(bool, const char*);

int main() {
  // CBMC 6.11 treats auto in this declaration as a signed 32-bit integer.
  const unsigned long long n = nondet_size(), i = nondet_size(), bytes = nondet_size();
  const bool separate = nondet_bool(), words = nondet_bool(), scales = nondet_bool();
  const bool ok = mlxl3::sc_source_valid(separate, n, i, words, scales, bytes);
  const unsigned data = 2 * 768 * 4096 / 4;
  const unsigned factors = 4 * (768 + 4096);
  const bool split = n % 2 == 0 && n / 2 <= 10 &&
      ((i % 2 == 0 && words && bytes == data) ||
       (i % 2 != 0 && scales && bytes == factors));
  const bool combined = n <= 10 && words && bytes == data + factors + 8;
  __CPROVER_assert(ok == (i < n && (separate ? split : combined)), "complete SC record");
}
