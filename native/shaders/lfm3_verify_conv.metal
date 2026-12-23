// Each output is independent. A negative source -j names the jth most
// recent committed input. Keep both half roundings of lfm3_short_conv.
uint c = thread_position_in_grid.x, row = thread_position_in_grid.y;
float sum = 0.0f;
for (uint tap = 0; tap < 7; ++tap) {
    int src = ancestors[row * 7 + tap];
    half x;
    if (src < 0) {
        x = state[uint(src + 6) * DIM + c];
    } else {
        uint at = uint(src) * 3 * DIM + c;
        x = bcx[at] * bcx[at + 2 * DIM];
    }
    if (tap > 0) next_state[(row * 6 + tap - 1) * DIM + c] = x;
    sum += float(x) * float(weight[c * 7 + tap]);
}
y[row * DIM + c] = bcx[(row * 3 + 1) * DIM + c] * half(sum);
