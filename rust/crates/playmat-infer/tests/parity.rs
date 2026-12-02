use playmat_infer::{PmWebModel, SampleInput, Workspace};
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Deserialize)]
struct Golden {
    inputs: GoldenInputs,
    outputs: GoldenOutputs,
}

#[derive(Deserialize)]
struct GoldenInputs {
    glob: Vec<Vec<f32>>,
    ent_ids: Vec<Vec<u32>>,
    ents: Vec<Vec<Vec<f32>>>,
    ent_mask: Vec<Vec<bool>>,
    ent_rel_idx: Vec<Vec<Vec<i32>>>,
    ent_rel_type: Vec<Vec<Vec<i32>>>,
    act_ids: Vec<Vec<u32>>,
    acts: Vec<Vec<Vec<f32>>>,
    act_mask: Vec<Vec<bool>>,
    act_ent_idx: Vec<Vec<i32>>,
}

#[derive(Deserialize)]
struct GoldenOutputs {
    logits: Vec<Vec<f32>>,
    value_logit: Vec<f32>,
    threat: Vec<Vec<f32>>,
    act_q: Vec<Vec<f32>>,
}

fn check_parity(arch: &str, quant: &str, logit_tol: f32, val_tol: f32) {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let model_path = dir.join(format!("{arch}_{quant}.pmweb"));
    let golden_path = dir.join(format!("{arch}_golden.json"));
    if !model_path.exists() || !golden_path.exists() {
        eprintln!("skipping parity test (fixture not generated at {})", model_path.display());
        return;
    }
    let bytes = std::fs::read(&model_path).expect("read pmweb");
    let model = PmWebModel::from_bytes(&bytes).expect("parse pmweb");
    let golden: Golden = serde_json::from_str(&std::fs::read_to_string(&golden_path).unwrap()).unwrap();
    let mut ws = Workspace::default();

    for b in 0..golden.inputs.glob.len() {
        let ne = golden.inputs.ent_mask[b].iter().take_while(|&&m| m).count();
        let na = golden.inputs.act_mask[b].iter().take_while(|&&m| m).count();
        let ent_stride = golden.inputs.ents[b][0].len();
        let act_stride = golden.inputs.acts[b][0].len();
        let rel_k = golden.inputs.ent_rel_idx[b][0].len();
        let ents_flat: Vec<f32> = golden.inputs.ents[b][..ne].iter().flatten().copied().collect();
        let acts_flat: Vec<f32> = golden.inputs.acts[b][..na].iter().flatten().copied().collect();
        let rel_idx_flat: Vec<i32> = golden.inputs.ent_rel_idx[b][..ne].iter().flatten().copied().collect();
        let rel_type_flat: Vec<i32> = golden.inputs.ent_rel_type[b][..ne].iter().flatten().copied().collect();

        let sample = SampleInput {
            glob: &golden.inputs.glob[b],
            ent_ids: &golden.inputs.ent_ids[b][..ne],
            ents: &ents_flat,
            ent_stride,
            ent_rel_idx: &rel_idx_flat,
            ent_rel_type: &rel_type_flat,
            rel_k,
            act_ids: &golden.inputs.act_ids[b][..na],
            acts: &acts_flat,
            act_stride,
            act_ent_idx: &golden.inputs.act_ent_idx[b][..na],
        };
        let out = model.eval_sample(&sample, &mut ws);

        let val_diff = (out.value_logit - golden.outputs.value_logit[b]).abs();
        assert!(
            val_diff <= val_tol,
            "{arch}/{quant} batch {b} value_logit mismatch: got {}, expected {} (diff {val_diff} > {val_tol})",
            out.value_logit,
            golden.outputs.value_logit[b]
        );
        for a in 0..na {
            let ld = (out.logits[a] - golden.outputs.logits[b][a]).abs();
            assert!(
                ld <= logit_tol,
                "{arch}/{quant} batch {b} logit[{a}] mismatch: got {}, expected {} (diff {ld} > {logit_tol})",
                out.logits[a],
                golden.outputs.logits[b][a]
            );
            let qd = (out.act_q[a] - golden.outputs.act_q[b][a]).abs();
            assert!(
                qd <= val_tol,
                "{arch}/{quant} batch {b} act_q[{a}] mismatch: got {}, expected {} (diff {qd} > {val_tol})",
                out.act_q[a],
                golden.outputs.act_q[b][a]
            );
        }
        for t in 0..out.threat.len() {
            let td = (out.threat[t] - golden.outputs.threat[b][t]).abs();
            assert!(
                td <= logit_tol,
                "{arch}/{quant} batch {b} threat[{t}] mismatch: got {}, expected {} (diff {td} > {logit_tol})",
                out.threat[t],
                golden.outputs.threat[b][t]
            );
        }
    }
}

#[test]
fn txv2_f32_matches_pytorch_exact() {
    check_parity("txv2", "f32", 1e-4, 1e-4);
}

#[test]
fn txv2_q8_0_matches_pytorch() {
    check_parity("txv2", "q8_0", 0.08, 0.08);
}

#[test]
fn txv2_q4_0_matches_pytorch() {
    check_parity("txv2", "q4_0", 0.35, 0.25);
}

#[test]
fn txv3_f32_matches_pytorch_exact() {
    check_parity("txv3", "f32", 1e-4, 1e-4);
}

#[test]
fn txv3_q8_0_matches_pytorch() {
    check_parity("txv3", "q8_0", 0.08, 0.08);
}

#[test]
fn txv3_q4_0_matches_pytorch() {
    check_parity("txv3", "q4_0", 0.35, 0.25);
}

#[test]
#[ignore]
fn verify_exported_roster_in_tmp() {
    let dir = PathBuf::from("/tmp/browser_models");
    let files = [
        "sparkthopter-v1.q8_0.pmweb",
        "spellweaver-v1.q8_0.pmweb",
        "riftmage-v1.q8_0.pmweb",
        "riftmage-v1.q4_0.pmweb",
        "grand-artificer-v1.q8_0.pmweb",
        "grand-artificer-v1.q4_0.pmweb",
        "astral-wyrm-v1.q8_0.pmweb",
        "astral-wyrm-v1.q4_0.pmweb",
    ];
    let mut ws = Workspace::default();
    for fname in files {
        let path = dir.join(fname);
        let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let model = PmWebModel::from_bytes(&bytes).unwrap_or_else(|e| panic!("parse {fname}: {e}"));
        let ne = 24usize;
        let na = 8usize;
        let sample = SampleInput {
            glob: &vec![0.1f32; 128],
            ent_ids: &(0..ne as u32).map(|i| (i * 19 + 1) % (model.buckets() as u32)).collect::<Vec<_>>(),
            ents: &vec![0.05f32; ne * 88],
            ent_stride: 88,
            ent_rel_idx: &vec![-1i32; ne * 3],
            ent_rel_type: &vec![0i32; ne * 3],
            rel_k: 3,
            act_ids: &(0..na as u32).map(|i| (i * 37 + 3) % (model.buckets() as u32)).collect::<Vec<_>>(),
            acts: &vec![0.05f32; na * 88],
            act_stride: 88,
            act_ent_idx: &vec![-1i32; na],
        };
        let t0 = std::time::Instant::now();
        let out = model.eval_sample(&sample, &mut ws);
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(out.logits.len(), na, "{fname} logits len");
        assert!(out.value_logit.is_finite(), "{fname} value_logit not finite");
        assert!(out.logits.iter().all(|v| v.is_finite()), "{fname} logits contain non-finite");
        let bel = model.belief(&out.trunk_h, &[1, 2, 3], &mut ws);
        assert_eq!(bel.len(), 3);
        assert!(bel.iter().all(|v| v.is_finite()), "{fname} belief non-finite");
        let thr = model.threat(&out.trunk_h, &mut ws);
        assert!(thr.iter().all(|v| v.is_finite()), "{fname} threat non-finite");
        println!(
            "{fname:32} arch={:4} buckets={:5} val={:+.3} ms={:.2}",
            model.arch_name(),
            model.buckets(),
            out.value_logit,
            ms
        );
    }
}
