# Profils du moteur 66f2f5d

Les cinq premières étapes par part du temps mesuré dans les passes Metal. Les colonnes de durée proviennent de la sonde légère. Les pourcentages utilisent la sonde détaillée qui sépare les encodeurs. Les pics et les proportions ne s’additionnent pas avec le temps de bout en bout. Voir [le protocole](REPRODUCE.md) et les [compteurs](data/metal/profiles.jsonl).

Les deux lignes de chaque charge séparent le début jusqu’au premier texte visible et la suite de la réponse. Chaque ligne donne les totaux de cette phase. Les parenthèses indiquent les jetons d’entrée et de sortie de la requête entière. Le temps d’attente CPU et le temps GPU se chevauchent.

| Modèle (entrée / sortie) | Phase | Commandes | Dispatchs | Encodage CPU ms | Attente CPU ms | GPU ms | Principales passes en % |
|---|---|---:|---:|---:|---:|---:|---|
| LFM3 5 (512 / 12) | Début | 4 | 2924 | 1.29 | 238.48 | 237.31 | `qmm_mpp_share_k5_r4s1` 42.2 · `qmm_mpp_share_k4_r4s1` 15.7 · `qmm_mpp_share_k6_r4s1` 14.4 · `attention_causal_128_ring_batch` 6.5 · `project_out_batch` 4.8 |
| LFM3 5 (512 / 12) | Suite | 11 | 4631 | 1.51 | 110.58 | 107.72 | `qmv_coal16` 28.5 · `project_fused_k5` 25.1 · `project_fused_k6` 10.9 · `project_fused_k4` 10.2 · `fh_score` 10.0 |
| LFM3 8 (512 / 12) | Début | 4 | 2924 | 1.06 | 240.42 | 239.23 | `qmm_mpp_share_k8_r4s1` 73.0 · `attention_causal_128_ring_batch` 6.4 · `project_out_batch` 4.2 · `attention_mpp_full_batch` 3.1 · `project_in_batch` 3.1 |
| LFM3 8 (512 / 12) | Suite | 11 | 4631 | 1.52 | 163.73 | 160.95 | `project_fused_k8` 53.8 · `qmv_coal16` 28.8 · `fh_score` 6.5 · `residual_norm_rows` 2.5 · `attention_causal_128` 2.5 |
| LFM3 5 DFlash2 ×3 (512 / 25) | Début | 4 | 3552 | 1.29 | 256.32 | 255.25 | `qmm_mpp_share_k5_r4s1` 38.9 · `qmm_mpp_share_k4_r4s1` 14.5 · `qmm_mpp_share_k6_r4s1` 13.3 · `attention_causal_128_ring_batch` 6.1 · `project_out_batch` 4.0 |
| LFM3 5 DFlash2 ×3 (512 / 25) | Suite | 25 | 5893 | 2.27 | 138.17 | 133.91 | `verify_projection` 29.8 · `compact_rows` 18.6 · `qmm4c` 17.9 · `fh_mpp_head` 8.0 · `qmv_coal16` 2.4 |
| LFM3 8 DFlash2 ×3 (512 / 25) | Début | 4 | 3552 | 1.25 | 258.35 | 257.35 | `qmm_mpp_share_k8_r4s1` 67.5 · `attention_causal_128_ring_batch` 6.0 · `project_out_batch` 4.8 · `compact_rows` 3.5 · `q4_mpp_project_p1` 3.0 |
| LFM3 8 DFlash2 ×3 (512 / 25) | Suite | 25 | 5893 | 2.24 | 174.49 | 169.72 | `verify_projection` 35.3 · `qmm4c` 19.1 · `compact_rows` 14.8 · `fh_mpp_head` 6.3 · `project_fused_k8` 4.5 |
| Qwen4 (133 / 8) | Début | 6 | 3537 | 1.33 | 507.5 | 506.18 | `grouped_qmv_mul1_k2_mpp_opt` 38.8 · `q4_hc_down_batch` 21.6 · `qmul1_mpp_m128_k5` 9.7 · `q4_hc_up_mix_batch` 8.2 · `project_out_batch` 3.3 |
| Qwen4 (133 / 8) | Suite | 14 | 13237 | 4.56 | 179.49 | 181.0 | `moe_qmv_mul1_k5` 31.2 · `grouped_qmv_mul1_k2` 18.7 · `moe_qmv_mul1_k6` 10.5 · `q4_hc_up_mix` 10.2 · `q4_hc_down` 9.6 |
| Qwen4 MTP ×1 (133 / 14) | Début | 11 | 9081 | 3.4 | 556.54 | 554.44 | `grouped_qmv_mul1_k2_mpp_opt` 35.0 · `q4_hc_down_batch` 19.8 · `qmul1_mpp_m128_k5` 9.0 · `q4_hc_up_mix_batch` 7.5 · `moe_qmv_mul1_k4` 5.4 |
| Qwen4 MTP ×1 (133 / 14) | Suite | 84 | 17564 | 7.52 | 519.04 | 500.54 | `grouped_qmv_mul1_k2_mpp_opt` 23.6 · `q4_hc_down_batch` 22.2 · `qmul1_mpp_m16_k5` 18.4 · `moe_qmv_mul1_batch_k6` 9.2 · `q4_hc_up_mix_batch` 4.6 |
| Cyber-Frost (133 / 8) | Début | 6 | 3537 | 1.45 | 507.4 | 506.18 | `grouped_qmv_mul1_k2_mpp_opt` 38.6 · `q4_hc_down_batch` 21.5 · `qmul1_mpp_m128_k5` 9.8 · `q4_hc_up_mix_batch` 8.1 · `project_out_batch` 3.2 |
| Cyber-Frost (133 / 8) | Suite | 14 | 13237 | 5.15 | 180.16 | 181.37 | `moe_qmv_mul1_k5` 31.3 · `grouped_qmv_mul1_k2` 18.7 · `q4_hc_up_mix` 10.6 · `moe_qmv_mul1_k6` 10.3 · `q4_hc_down` 9.5 |
| Nano turboderp (94 / 8) | Début | 171 | 5527 | 5.26 | 848.13 | 754.13 | `grouped_qmv_mul1_k2_batch` 60.5 · `qmul1_mpp_m32_k6` 12.7 · `np_gdp_batch` 9.7 · `np_dense_batch` 7.3 · `qmul1_mpp_m32_k4` 2.5 |
| Nano turboderp (94 / 8) | Suite | 399 | 7126 | 5.85 | 215.59 | 262.64 | `moe_qmv_mul1_batch` 26.4 · `grouped_qmv_mul1_k2` 20.7 · `moe_qmv_mul1_k4` 12.5 · `moe_qmv_mul1_k6` 8.9 · `moe_qmv_mul1_k3` 8.8 |
| Nano QAD (94 / 8) | Début | 171 | 5527 | 5.36 | 852.82 | 754.85 | `grouped_qmv_mul1_k2_batch` 59.9 · `qmul1_mpp_m32_k6` 12.6 · `np_gdp_batch` 9.7 · `np_dense_batch` 7.5 · `qmul1_mpp_m32_k4` 2.5 |
| Nano QAD (94 / 8) | Suite | 399 | 7126 | 6.02 | 216.18 | 263.87 | `moe_qmv_mul1_batch` 26.7 · `grouped_qmv_mul1_k2` 21.1 · `moe_qmv_mul1_k4` 12.6 · `moe_qmv_mul1_k3` 9.1 · `moe_qmv_mul1_k6` 8.8 |
| Muse (184 / 8) | Début | 3 | 4846 | 1.85 | 5788.62 | 5778.51 | `qmm` 89.3 · `qmul1_mpp_m64_k3` 6.4 · `muse_qk` 1.1 · `qmul1_mpp_m64_k4` 1.0 · `project_out_batch` 0.5 |
| Muse (184 / 8) | Suite | 7 | 11340 | 4.25 | 1748.01 | 1744.61 | `qmv` 74.2 · `moe_qmv_mul1_k3` 14.5 · `moe_qmv_mul1_k6` 3.0 · `moe_project_in` 2.4 · `muse_qk` 1.7 |
