// CBMC checks the integer functions used by the SC Metal kernels. The
// verified inputs are one dispatched GDP strip and one K2 or K2.5 tile packet.
typedef unsigned int uint;
#include "../shaders/nemo_sc_index.h"

extern "C" uint nondet_uint();
extern "C" void __CPROVER_assume(bool);
extern "C" void __CPROVER_assert(bool, const char*);

int main() {
    uint job = nondet_uint(), n = nondet_uint(), k = nondet_uint();
    __CPROVER_assume(job < 13u && n < 96u);
    __CPROVER_assume(k < (job >= 11u ? 96u : 192u));
    NemoGdpJob p = nemo_gdp_job(job);
    uint out = job * 1536u + n * 16u;
    uint width = out < 3072u ? 3072u : out < 12288u ? 9216u : out < 16896u ? 4608u : 1536u;
    uint start = out < 3072u ? 0u : out < 12288u ? 3072u : out < 16896u ? 12288u : 16896u;
    uint group = width == 3072u ? 0u : width == 9216u ? 1u : width == 4608u ? 2u : 3u;
    uint col = out - start;
    uint row = k * 16u;
    if (out >= 18432u) {
        row += 1536u;
        col -= 1536u;
    }
    __CPROVER_assert(p.group == group && p.length * 16u == (group < 3u ? 3072u : 1536u),
                     "each strip selects its own projection and input extent");
    __CPROVER_assert(p.input + k * 16u == group * 3072u + row && row + 15u < 3072u,
                     "transformed input belongs to the correct group");
    uint pos = p.words + (k * p.pitch + n) * 48u;
    __CPROVER_assert(pos == (row / 16u * (width / 16u) + col / 16u) * 48u &&
                     pos + 47u < 192u * (width / 16u) * 48u,
                     "all K6 words select the intended tile and stay within the matrix");

    uint packet = nondet_uint(), j = nondet_uint();
    __CPROVER_assume(packet < 32u && j < 8u);
    uint words[20];
    for (uint i = 0; i < 20u; ++i) words[i] = nondet_uint();
    NemoPacket idx = nemo_packet(packet);
    NemoStates states = nemo_states(words[idx.previous], words[idx.last], idx.shift);
    // Independent scalar reference: compute the bit end of this single
    // state, then extract its window from a 64-bit circular word pair.
    uint end = (packet * 8u + j + 1u) * 5u / 2u;
    uint last = (end - 1u) / 32u;
    unsigned long long pair = (static_cast<unsigned long long>(words[(last + 19u) % 20u]) << 32)
                            | words[last];
    __CPROVER_assert((states.code[j] & 65535u) == ((pair >> ((640u - end) % 32u)) & 65535u),
                     "every packed K2.5 state equals its scalar window");

    uint a = nemo_k2_half(packet + 31u), b = nemo_k2_half(packet);
    __CPROVER_assert(a < 32u && b < 32u, "halfword reads stay inside the K2 tile");
    uint previous = (words[a / 2u] >> (16u * (a & 1u))) & 65535u;
    uint current = (words[b / 2u] >> (16u * (b & 1u))) & 65535u;
    uint bit = (packet * 8u + j + 1u) * 2u;
    uint wi = (bit - 1u) / 32u;
    unsigned long long k2 = (static_cast<unsigned long long>(words[(wi + 15u) % 16u]) << 32)
                            | words[wi];
    __CPROVER_assert(nemo_k2_code(previous, current, j) == ((k2 >> ((512u - bit) % 32u)) & 65535u),
                     "every K2 state equals the scalar circular window");
}
