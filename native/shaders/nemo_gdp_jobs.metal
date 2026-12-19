// Q, K, V and gate each have their own 3072-vector and matrix. Partition
// the launch in strips of 1536 outputs. Only the gate splits the input.
const uint job = threadgroup_position_in_grid.y;
const NemoGdpJob part = nemo_gdp_job(job);
const uint pitch = part.pitch;
const uint length = part.length;
device const uint* matrix = part.group == 0u ? qw : part.group == 1u ? kw : part.group == 2u ? vw : gw;
device const uint* trellis = matrix + part.words;
device const half* xhat = transformed + part.input;
device float* yhat = sums + job * 1536u;
