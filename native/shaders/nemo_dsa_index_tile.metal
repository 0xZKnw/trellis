// One SIMD group scores four consecutive keys for four queries. Keep the
// scalar kernel's lane mapping, dot products and head accumulation order.
uint lane = thread_position_in_grid.x % 32u;
uint base = thread_position_in_grid.x / 32u * 4u;
uint first = thread_position_in_grid.y * 4u;
uint width = keys_shape[0];
float4 k[4];
for (uint c = 0; c < 4; ++c) {
    uint col = base + c;
    k[c] = col < width ? nemo_unpack(keys[col*32 + lane]) * scales[col] : float4(0);
}
for (uint r = 0; r < 4; ++r) {
    uint row = first + r;
    if (row >= uint(query_shape[0])) break;
    float value[4] = {0, 0, 0, 0};
    for (uint h = 0; h < 4; ++h) {
        uint start = row*640 + h*128 + lane*4;
        float4 q = float4(query[start],query[start+1],query[start+2],query[start+3]);
        float w = weights[4*row+h];
        for (uint c = 0; c < 4; ++c) {
            float score = simd_sum(dot(k[c],q));
            value[c] += max(score,0.0f) * w;
        }
    }
    if (lane == 0) {
        for (uint c = 0; c < 4 && base+c < width; ++c) {
            costs[row*width + base+c] = int(base+c) > offset[0] + int(row)
                ? INFINITY : -value[c] * 0.04419417382415922f;
        }
    }
}
