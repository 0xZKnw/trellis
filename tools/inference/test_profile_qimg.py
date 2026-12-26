import io
import json
from contextlib import redirect_stdout

import profile_qimg as q
from test_bench_media import MediaFixture

BODY = """
import os,sys,json,time
assert os.environ['TB_PROFILE_STAGES']=='1'
assert os.path.basename(os.environ['HOME'])=='home'
assert sys.argv[1]=='image'
assert sys.argv[sys.argv.index('--steps')+1]=='8'
assert sys.argv[sys.argv.index('--size')+1]=='512'
print(json.dumps(dict(event='loaded')),flush=True)
print('TBC 0 2 8 4 2 text text',file=sys.stderr)
print('TBP 0 text 12',file=sys.stderr)
for i in range(1,33):
    print(f'TBC {i} 2 8 4 29 qd_layernorm_mod qd_gated_res',file=sys.stderr)
    for key,count in dict(qd_exl3_qmm_w4=7,qd_had_in=7,qd_had_out=7,qd_layernorm_mod=2,qd_gated_res=2,qd_qknorm_rope=2,qd_img_attn=1,qd_silu_mul=1).items():
        for _ in range(count): print(f'TBP {i} {key} 50',file=sys.stderr)
    print(f'TBW {i} 7',file=sys.stderr,flush=True)
print(json.dumps(dict(event='progress',step=1,steps=8)),flush=True)
time.sleep(2)
"""


class Probe(MediaFixture):
    def test_mock(self):
        with redirect_stdout(io.StringIO()):
            q.main(self.args + self.engine("prof", BODY) + ["--aux", str(self.model)])
        row = json.loads(self.output.read_text())
        self.assertEqual(row["stages_ns"]["qd_exl3_qmm_w4"], 11200)
        self.assertEqual(row["stages_count"]["qd_img_attn"], 32)
        self.assertEqual(row["dispatches"], 928)
        self.assertEqual(row["excluded_dispatches"], 2)

    def test_partial_image_stage(self):
        for shortened in (
            BODY.replace("range(1,33)", "range(1,32)"),
            BODY.replace("qd_img_attn=1", "qd_img_attn=0"),
            BODY.replace("TBW ", "ignore "),
        ):
            with (
                self.assertRaisesRegex(ValueError, "image command"),
                redirect_stdout(io.StringIO()),
            ):
                q.main(
                    self.args
                    + self.engine("prof", shortened)
                    + ["--aux", str(self.model)]
                )
            self.output.unlink(missing_ok=True)

    def test_reject(self):
        for raw in ("", "TBC 0 2 3 4 1 x x\nTBP 0 x 1", "TBERR overflow"):
            with self.assertRaises(ValueError):
                q.parse(raw)
