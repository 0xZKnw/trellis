// Integer addressing shared with the host-side bounded checks.
// In little-endian memory the upper half of each K2 word comes second.
// The trellis consumes the upper bits first, wrapping at the tile boundary.
inline uint nemo_k2_half(uint packet) {
    return (packet & 31u) ^ 1u;
}

inline uint nemo_k2_code(uint previous, uint current, uint j) {
    return (((previous << 16u) | current) >> (14u - 2u * j)) & 65535u;
}

struct NemoGdpJob {
    uint group, pitch, length, words, input;
};

inline NemoGdpJob nemo_gdp_job(uint job) {
    uint group = job < 2u ? 0u : job < 8u ? 1u : job < 11u ? 2u : 3u;
    uint strip = job < 2u ? job : job < 8u ? job - 2u : job < 11u ? job - 8u : 0u;
    uint pitch = job < 2u ? 192u : job < 8u ? 576u : job < 11u ? 288u : 96u;
    uint begin = job == 12u ? 96u : 0u;
    NemoGdpJob result = {group, pitch, group == 3u ? 96u : 192u,
                         (strip * 96u + begin * pitch) * 48u, group * 3072u + begin * 16u};
    return result;
}

// A 16x16 K2.5 tile has 20 words. Eight consecutive states end in a
// 20-bit packet. Their 16-bit windows span at most 34 bits, including
// the wrap from the last word to the first one.
struct NemoPacket {
    uint previous, last, shift;
};

inline NemoPacket nemo_packet(uint packet) {
    uint end = 20u * (packet + 1u);
    uint last = (end - 1u) >> 5u;
    NemoPacket result = {last ? last - 1u : 19u, last, (32u - (end & 31u)) & 31u};
    return result;
}

struct NemoStates {
    uint code[8];
};

inline NemoStates nemo_states(uint a, uint b, uint shift) {
    uint hi = a >> shift;
    uint lo = (b >> shift) | (shift ? a << (32u - shift) : 0u);
    NemoStates result = {{(hi << 14u) | (lo >> 18u), lo >> 15u, lo >> 13u, lo >> 10u,
                          lo >> 8u, lo >> 5u, lo >> 3u, lo}};
    return result;
}
