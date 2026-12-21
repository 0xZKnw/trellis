use super::*;
use sha2::{Digest, Sha256};

fn transforms(body: &str, cases: &[Value]) -> Vec<Value> {
    let script = format!(
        r#"
import sys,json,numpy as np
sys.path.insert(0,'src')
import mlxl3_quantizer.transforms as m
{body}
for args in json.load(sys.stdin):
    try:
        with np.errstate(over='ignore',invalid='ignore'): result={{'ok':invoke(*args)}}
    except ValueError as e: result={{'error':str(e)}}
    print(json.dumps(result,allow_nan=False))
"#
    );
    memory::batch(&script, cases)
}

fn sign(i: usize, j: usize) -> f64 {
    if (i & j).count_ones().is_multiple_of(2) {
        1.
    } else {
        -1.
    }
}

#[test]
fn basis_and_strides() {
    let tmp = tempdir().unwrap();
    let cases = [
        (128, 128, 0),
        (128, 128, 1),
        (4, 256, 1),
        (256, 4, 0),
        (256, 384, 1),
        (256, 384, 0),
    ];
    let args: Vec<_> = cases
        .iter()
        .enumerate()
        .map(|(i, &(h, w, axis))| json!([tmp.path().join(i.to_string()), h, w, axis, i < 2]))
        .collect();
    let results = transforms(
        r#"
def invoke(path,h,w,axis,basis):
    x=np.eye(128,dtype=np.float32) if basis else np.random.default_rng(75).normal(size=(h,w)).astype(np.float32)[:,::-1]
    with open(path,'wb') as f:
        f.write(x.tobytes())
        y=m.hadamard128(x,axis=axis)
        f.write(y.tobytes())
    return [y.shape,str(y.dtype)]
"#,
        &args,
    );
    for (i, (h, w, axis)) in cases.into_iter().enumerate() {
        assert_eq!(results[i]["ok"], json!([[h, w], "float32"]));
        let bytes = fs::read(tmp.path().join(i.to_string())).unwrap();
        assert_eq!(bytes.len(), 8 * h * w);
        let values: Vec<_> = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&v| f32::from_le_bytes(v))
            .collect();
        let (x, y) = values.split_at(h * w);
        let scale = 128f64.sqrt().recip();
        for (index, &actual) in y.iter().enumerate() {
            let (r, c) = (index / w, index % w);
            if i < 2 {
                assert_eq!(actual, (sign(r, c) * scale) as f32);
            } else {
                let (stride, k) = if axis == 0 {
                    (w, r % 128)
                } else {
                    (1, c % 128)
                };
                let start = index - k * stride;
                let expected = (0..128)
                    .map(|j| f64::from(x[start + j * stride]) * sign(k, j))
                    .sum::<f64>()
                    * scale;
                assert!(
                    (f64::from(actual) - expected).abs() <= 1e-6 + 2e-5 * expected.abs(),
                    "{i}:{index}"
                );
            }
        }
    }
}

#[test]
fn scale_order_and_flush() {
    let rows = transforms(
        r#"
def invoke(kind):
    if kind=='matrix':
        return m.public_matrix_to_inner_native(np.eye(128,dtype=np.float32),suh=np.full(128,-4.),svh=np.full(128,2.)).tolist()
    if kind=='activation':
        return m.public_activations_to_inner_native(np.full((1,128),np.finfo(np.float32).tiny/4,dtype=np.float32),np.full(128,2**20)).tolist()
    x=np.repeat(np.array([1,0x80000001,0x200000,0x80200000],dtype=np.uint32)[:,None],128,axis=1).view(np.float32)
    return [m.hadamard128(x).view(np.uint32).tolist(),int(x.view(np.uint32)[0,0])]
"#,
        &[
            json!(["matrix"]),
            json!(["activation"]),
            json!(["subnormal"]),
        ],
    );
    let matrix: Vec<Vec<f32>> = serde_json::from_value(rows[0]["ok"].clone()).unwrap();
    assert_eq!(matrix.len(), 128);
    for (i, row) in matrix.iter().enumerate() {
        assert_eq!(row.len(), 128);
        for (j, &x) in row.iter().enumerate() {
            assert!((x + if i == j { 0.125 } else { 0. }).abs() <= 3e-8);
        }
    }
    assert_eq!(rows[1]["ok"], json!([vec![0.; 128]]));
    let mut expected = [[0u32; 128]; 4];
    expected[1][0] = 1 << 31;
    expected[3][0] = 1 << 31;
    assert_eq!(rows[2]["ok"], json!([expected.map(Vec::from), 1]));
}

#[test]
fn rejected_inputs() {
    let rows = transforms(
        r#"
def invoke(shape,axis,value):
    if axis is None: return m.public_matrix_to_inner_native(np.zeros((128,128)),suh=np.full(shape,float(value))).tolist()
    x=np.full(shape,np.finfo(np.float32).max if value=='max' else float(value),dtype=np.float32)
    return m.hadamard128(x,axis=axis).tolist()
"#,
        &[
            json!([[0, 128], 1, 0]),
            json!([[128, 0], 0, 0]),
            json!([[1, 127], 1, 0]),
            json!([[128], 1, 0]),
            json!([[1, 128], 1, "nan"]),
            json!([[1, 128], 2, 0]),
            json!([128, null, 0]),
            json!([128, null, "inf"]),
            json!([127, null, 1]),
            json!([[1, 128], 1, "max"]),
        ],
    );
    for row in &rows {
        assert!(!row["error"].as_str().unwrap().is_empty());
    }
    assert!(rows[9]["error"].as_str().unwrap().contains("overflowed"));
}

#[test]
fn captured_metal_words() {
    let path = root().join("tests/fixtures/native-converter-host");
    let data = report(&path.join("hadamard.json"));
    let source = path.join("hadamard.npz");
    assert_eq!(
        data["sha256"],
        format!("{:x}", Sha256::digest(fs::read(&source).unwrap()))
    );
    let tmp = tempdir().unwrap();
    let cases = data["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 8);
    let args: Vec<_> = cases
        .iter()
        .enumerate()
        .map(|(i, c)| json!([source, tmp.path().join(i.to_string()), c["name"], c["axis"]]))
        .collect();
    let rows = transforms(
        r#"
def invoke(source,dest,name,axis):
    with np.load(source,allow_pickle=False) as c:
        x,y=c[name+'-input'],c[name+'-output']
        if axis is None: z=m.public_matrix_to_inner_native(x,suh=c[name+'-su'],svh=c[name+'-sv'])
        elif axis==-1: z=m.public_activations_to_inner_native(x,c[name+'-su'])
        else: z=m.hadamard128(x,axis=axis)
        with open(dest,'wb') as f:
            f.write(y.tobytes())
            f.write(z.tobytes())
        return [x.shape,y.shape,z.shape,x.size]
"#,
        &args,
    );
    let mut total = 0;
    for (i, c) in cases.iter().enumerate() {
        let n = c["count"].as_u64().unwrap() as usize;
        assert_eq!(
            rows[i]["ok"],
            json!([c["shape"], c["shape"], c["shape"], n])
        );
        let bytes = fs::read(tmp.path().join(i.to_string())).unwrap();
        assert_eq!(bytes.len(), 8 * n);
        let (gold, actual) = bytes.split_at(4 * n);
        assert!(gold == actual, "{}", c["name"]);
        assert!(
            actual
                .as_chunks::<4>()
                .0
                .iter()
                .all(|&b| f32::from_le_bytes(b).is_finite())
        );
        total += n;
    }
    assert_eq!(total, 197888);
    assert_eq!(data["words"], total);
}
