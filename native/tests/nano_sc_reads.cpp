#include "nano_sc_reads.h"
#include <array>
#include <cassert>
#include <cstdio>

namespace {
using namespace mlxl3;
struct Probe {
  unsigned signals = 0;
  std::vector<std::vector<unsigned char>> data;
  std::vector<unsigned char> expected;
  static void notify(void* arg) noexcept {
    auto& p = *static_cast<Probe*>(arg);
    for (const auto& b : p.data) assert(b == p.expected);
    p.signals++;
  }
};

template<typename F> void rejects(F f) {
  try { f(); } catch (const std::exception&) { return; }
  assert(false);
}
}

int main() {
  const size_t size = 31753;
  std::vector<unsigned char> source(size);
  for (size_t i = 0; i < size; ++i) source[i] = (i * 177u + 17u) & 255u;
  auto* file = std::tmpfile();
  assert(file && fwrite(source.data(), 1, size, file) == size && fflush(file) == 0);
  auto schedule = DiskSchedule::Dynamic;
  for (unsigned n = 1; n <= 10; ++n) {
    for (unsigned err = 0; err < 3; ++err) {
      for (unsigned abandon = 0; abandon < 2; ++abandon) {
        Probe probe;
        probe.data.assign(n, std::vector<unsigned char>(size, 0xa5));
        probe.expected = err ? std::vector<unsigned char>(size) : source;
        std::vector<DiskRead> reads;
        for (unsigned i = 0; i < n; ++i) {
          reads.push_back({err == 1 && i + 1 == n ? -1 : fileno(file),
                           err == 2 && i == n / 2 ? 1u : 0u,
                           {{probe.data[i].data(), size}}});
        }
        {
          ScReads batch(std::move(reads), schedule, Probe::notify, &probe, 1000);
          if (!abandon) {
            if (err) rejects([&] { batch.finish(); });
            else batch.finish();
            assert(!batch.pending());
          }
        }
        assert(probe.signals == 1);
      }
    }
  }
  auto reject = [schedule](std::vector<DiskRead> reads) {
    rejects([&] { ScReads batch(std::move(reads), schedule, nullptr, nullptr); });
  };
  DiskRead r{fileno(file), 0, {{source.data(), size}}};
  reject({});
  reject({r,r});
  reject(std::vector<DiskRead>(11,r));
  reject({{fileno(file), UINT64_MAX, r.destinations}});
  reject({{fileno(file), 0, {{nullptr, size}}}});
  reject({{fileno(file), 0, {{source.data(), 10},{source.data()+10, 10}}}});
  reject({{fileno(file), 0, {{source.data(), 0}}}});
  assert(fclose(file) == 0);
  std::puts("SC reads: 60 completions, 20 valid, 40 failed+cleared, 30 dropped, 7 rejected");
}
