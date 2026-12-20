#pragma once

namespace mlxl3 {
// A batch contains either one interleaved record per expert or alternating
// trellis/scale records. Every buffer has a single writer.
inline bool sc_source_valid(bool separate, unsigned long long count, unsigned long long slot,
                            bool u32, bool f16, unsigned long long bytes) {
  if (slot >= count || count > (separate ? 20u : 10u)) return false;
  if (!separate) return u32 && bytes == 1592328;
  if (count % 2) return false;
  return slot % 2 ? f16 && bytes == 19456 : u32 && bytes == 1572864;
}
}
