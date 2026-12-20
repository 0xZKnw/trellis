//! Text-only adapter for turboderp's Hugging Face NemoChonk EXL3-SC exports.
use super::{EXPERTS, HIDDEN, INNER, LATENT, PATTERN, TEXT_CONTEXT, TOP};
use serde_json::Value;

#[cfg(any(test, kani, all(feature = "mlx", feature = "chat")))]
#[path = "sc_geometry.rs"]
pub(crate) mod geometry;

pub(crate) fn supported(config: &Value) -> bool {
    let t = &config["text_config"];
    let q = &config["quantization_config"];
    config["model_type"] == "nemochonk"
        && q["quant_method"] == "exl3"
        && q["codebook"] == "mul1"
        && matches!(q["bits"].as_f64(), Some(2.12 | 2.60))
        && t["model_type"] == "nemochonk_text"
        && t["hybrid_layer_pattern"] == PATTERN
        && t["num_hidden_layers"] == 40
        && t["hidden_size"] == HIDDEN
        && t["vocab_size"] == 262144
        && t["max_position_embeddings"].as_u64().unwrap_or_default() >= TEXT_CONTEXT as u64
        && t["wide_residual_num_streams"] == 3
        && t["wide_residual_max_forget"] == 0.1
        && t["rms_norm_eps"] == 1e-5
        && t["num_attention_heads"] == 16
        && t["num_key_value_heads"] == 1
        && t["head_dim"] == 256
        && t["dsa_head_dim"] == 128
        && t["dsa_n_heads"] == 4
        && t["dsa_topk"] == 2048
        && t["dsa_norm_eps"] == 1e-6
        && t["gdp_n_qk_heads"] == 24
        && t["gdp_n_v_heads"] == 24
        && t["gdp_qk_head_dim"] == 128
        && t["gdp_v_head_dim"] == 64
        && t["gdp_num_householder"] == 3
        && t["gdp_conv_kernel_size"] == 4
        && t["gdp_decay_lower_bound"].is_null()
        && t["intermediate_size"] == 12288
        && t["ffn_type"] == "squared_relu"
        && t["squared_relu_tanh_clamp_scale"] == 16.0
        && t["moe_num_experts"] == EXPERTS
        && t["moe_num_experts_per_tok"] == TOP
        && t["moe_num_shared_experts"] == 1
        && t["moe_expert_hidden_dim"] == INNER
        && t["moe_expert_latent_dim"] == LATENT
        && t["moe_expert_latent_rms_norm"] == true
        && t["moe_shortcut_pos1"] == true
        && t["moe_router_bias_space"] == "score"
        && t["moe_routed_scale"] == 3.16
}

#[cfg(any(test, all(feature = "mlx", feature = "chat")))]
pub(super) fn draft_supported(t: &Value) -> bool {
    t["mtp_num_hidden_layers"] == 1
        && t["mtp_norm_strategy"] == "megatron"
        && t["mtp_is_moe"] == true
        && t["mtp_shortcut_moe"] == true
        && t["mtp_dsa_topk"] == super::MTP_CONTEXT
}

#[test]
fn bundled_mtp_requires_the_single_shortcut_layer() {
    let text = serde_json::json!({
        "mtp_num_hidden_layers":1, "mtp_norm_strategy":"megatron",
        "mtp_is_moe":true, "mtp_shortcut_moe":true, "mtp_dsa_topk":2048
    });
    assert!(draft_supported(&text));
    for key in text.as_object().unwrap().keys() {
        let mut bad = text.clone();
        bad[key] = Value::Null;
        assert!(!draft_supported(&bad));
    }
    let mut bad = text;
    bad["mtp_dsa_topk"] = 2047.into();
    assert!(!draft_supported(&bad));
}

#[cfg(any(test, all(feature = "mlx", feature = "chat")))]
fn text_name(name: &str) -> Option<String> {
    if name == "lm_head" {
        return Some("output".to_owned());
    }
    if let Some(suffix) = name.strip_prefix("lm_head.") {
        return Some(format!("output.{suffix}"));
    }
    let text = name.strip_prefix("model.language_model.")?;
    let Some(rest) = text.strip_prefix("layers.") else {
        return Some(text.to_owned());
    };
    let (block, field) = rest.split_once('.')?;
    let block = block.parse::<usize>().ok()?;
    // HF numbers mixers only. In the consolidated layout a dense FFN has
    // its own ID, whereas a shortcut MoE shares the preceding mixer's ID.
    let mut layer = PATTERN.match_indices(['M', '*']).nth(block)?.0;
    let next = PATTERN.as_bytes().get(layer + 1);
    let key = if let Some(mixer) = field.strip_prefix("mixer.") {
        if let Some(indexer) = mixer.strip_prefix("indexer_") {
            return Some(format!("layers.{layer}.attention.indexer.{indexer}"));
        }
        let (part, suffix) = mixer.split_once('.').unwrap_or((mixer, ""));
        let projection = match part {
            "q_proj" => "wq",
            "k_proj" => "wk",
            "v_proj" => "wv",
            "o_proj" => "wo",
            "o_gate_proj" => "wo_gate",
            "beta_proj" => "w_beta",
            "decay_proj" => "w_decay",
            "dt_bias" | "A_log" => return Some(format!("layers.{layer}.attention.decay.{part}")),
            _ => part,
        };
        if suffix.is_empty() {
            format!("attention.{projection}")
        } else {
            format!("attention.{projection}.{suffix}")
        }
    } else {
        if field.starts_with("ffn") {
            match next {
                Some(b'-') => layer += 1,
                Some(b'E') => (),
                _ => return None,
            }
        }
        if let Some(ffn) = field.strip_prefix("ffn.") {
            if next == Some(&b'-') {
                format!("ffn.ffn.{ffn}")
            } else if let Some(shared) = ffn.strip_prefix("shared_") {
                format!("shared_experts.{shared}")
            } else {
                ffn.to_owned()
            }
        } else {
            field.replace(
                ".writer.retention_logit",
                ".writer.discount.retention_logit",
            )
        }
    };
    Some(format!("layers.{layer}.{key}"))
}

#[cfg(all(feature = "mlx", feature = "chat"))]
pub(super) fn adapt(cp: &mut crate::checkpoint::Checkpoint) -> anyhow::Result<()> {
    use anyhow::{Context, ensure};
    let config: Value = serde_json::from_slice(&std::fs::read(cp.path.join("config.json"))?)?;
    ensure!(
        supported(&config) && cp.bits == config["quantization_config"]["bits"].as_f64(),
        "expected the Nano EXL3-SC 2.12 or 2.60 bpw text layout"
    );
    // Keep the inspected shard handles and offsets. Never materialize the
    // vision tower, multimodal projector or draft weights in the target.
    let mut tensors = std::collections::BTreeMap::new();
    for (name, info) in std::mem::take(&mut cp.tensors) {
        if name.starts_with("mtp.")
            || name.starts_with("model.vision_tower.")
            || name.starts_with("model.multi_modal_projector.")
        {
            continue;
        }
        let key = text_name(&name).with_context(|| format!("unexpected Nano tensor {name}"))?;
        if let Some(prefix) = key.strip_suffix(".conv1d.weight") {
            ensure!(
                info.dtype == "BF16" && info.shape == [16896, 1, 4],
                "invalid {name}"
            );
            for (i, (part, channels)) in [("q", 3072), ("k", 9216), ("v", 4608)]
                .into_iter()
                .enumerate()
            {
                let mut view = info.clone();
                view.shape = vec![channels, 4];
                view.data_offsets = super::nano_sc_conv(info.data_offsets, i)
                    .context("invalid GDP filter interval")?;
                ensure!(
                    tensors
                        .insert(format!("{prefix}.{part}_conv1d.weight"), view)
                        .is_none(),
                    "duplicate GDP filter"
                );
            }
        } else {
            ensure!(
                tensors.insert(key, info).is_none(),
                "duplicate Nano tensor {name}"
            );
        }
    }
    cp.modules = cp
        .modules
        .iter()
        .filter_map(|name| text_name(name))
        .collect();
    ensure!(
        cp.modules.len() == 313 + 28 * EXPERTS * 2,
        "incomplete Nano text projections"
    );
    let words = if cp.bits == Some(2.12) { 32 } else { 40 };
    for layer in super::moe_layers() {
        for id in 0..EXPERTS {
            for (name, input, output) in [("w1", LATENT, INNER), ("w2", INNER, LATENT)] {
                let key = format!("layers.{layer}.experts.{id}.{name}.trellis");
                ensure!(
                    tensors
                        .get(&key)
                        .is_some_and(|t| t.shape == [input / 16, output / 16, words]),
                    "invalid {key}"
                );
            }
        }
    }
    cp.tensors = tensors;
    Ok(())
}

#[test]
fn sc_text_names_follow_sublayers() {
    assert_eq!(text_name("lm_head").as_deref(), Some("output"));
    assert_eq!(
        text_name("lm_head.trellis").as_deref(),
        Some("output.trellis")
    );
    for (source, expected) in [
        ("0.mixer.q_proj", "0.attention.wq"),
        ("0.mixer.o_gate_proj.suh", "0.attention.wo_gate.suh"),
        ("0.ffn.w1.trellis", "1.ffn.ffn.w1.trellis"),
        (
            "3.mixer.indexer_wq_b.weight",
            "5.attention.indexer.wq_b.weight",
        ),
        ("3.ffn.experts.511.w2.mul1", "5.experts.511.w2.mul1"),
        ("3.ffn.shared_w1.svh", "5.shared_experts.w1.svh"),
        (
            "39.ffn_connection.writer.retention_logit",
            "71.ffn_connection.writer.discount.retention_logit",
        ),
    ] {
        assert_eq!(
            text_name(&format!("model.language_model.layers.{source}")),
            Some(format!("layers.{expected}"))
        );
    }
    assert!(text_name("model.language_model.layers.40.mixer.q_proj").is_none());
    assert!(text_name("mtp.layers.0.ffn.w1").is_none());
}
