// Rotate normalized time-major Q and K together, writing head-major rows.
// Materialize the four float products just like the separate MLX operations.
uint pair = thread_position_in_grid.x;
uint head = thread_position_in_grid.y;
uint row = thread_position_in_grid.z;
uint rows = uint(q_shape[1]);
bool key = head >= 16;
uint h = key ? head - 16 : head;
uint src = (row * (key ? 4 : 16) + h) * 128 + pair;
uint dst = (h * rows + row) * 128 + pair;
float a = float(key ? k[src] : q[src]);
float b = float(key ? k[src + 64] : q[src + 64]);
float c = cosines[row * 64 + pair], s = sines[row * 64 + pair];
volatile float ac = a * c, bs = b * s, bc = b * c, as = a * s;
device half* out = key ? keys : queries;
out[dst] = half(ac - bs);
out[dst + 64] = half(bc + as);
