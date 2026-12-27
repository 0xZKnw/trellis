# Trellis Blood Engine 3.1.3

The native Blood engine is now available on its own for Apple silicon. LFM3, Qwen4, Mistral 5 Nano and Muse processed prompts faster on our M5 tests. Muse also gains DFlash2 sampling.

[Download the engine, CLI and server](https://github.com/0xZKnw/trellis/releases/download/blood-engine-v3.1.3/Trellis-Blood-Engine-v3.1.3-arm64.tar.gz). Desktop 3.1.3 already contains the same signed engine. Model weights and assistants are separate.

This is the first package on the `blood-engine-v` channel. Nano can now reuse more of a previous conversation. In Desktop, choose the app update for the matching server, Pi integration and interface improvements.

## Model changes and controls

- **LFM3.** Wider Metal matrix tiles process EXL3 prompts. Short verification batches skip unused rows. With a matching DFlash2 model, start at width three for mixed use or try four for repetitive code.
- **Qwen4.** Grouped experts share packed weights. The prediction head prepares its cache in batches. Enable multi-token prediction with `--mtp --mtp-depth 1`, choosing a depth from one to three. With sampling, the requested depth is a ceiling. After four blocks, the default policy limits the learned head to one proposal when acceptance falls below 75%. Prompt lookup can still use the full depth.
- **Mistral 5 Nano.** The engine shares expert routes and reuses matching prefixes before the sparse attention threshold. Experimental MTP is off by default. Supported SC heads accept depths one and two. Sampled text can use MTP up to 2,048 positions with tools and reasoning off. Low acceptance can end speculation for that turn. Set `MLXL3_NEMO_MTP_COUPLED=0` to restrict MTP to greedy requests.
- **Muse.** The prefill path uses 128-row batches and reuses scratch buffers. DFlash2 requires Metal TensorOps and a matching assistant. Try `--draft-width 7` for sampling. Width 15 remains the default. The target samples once for each committed token and accepts matching proposals. Images, constrained JSON and explicit logit bias use ordinary decoding.
- **Other models.** Embedding attention shares key and value loads, Unlimited-SVG batches routing work, and Qwen Image uses larger denoising tiles. Checks on the tested bilingual corpus, SVG fixtures and 512 × 512 image matched the reference outputs.

## Fixes

- Compact LFM3 draft projections now handle widths divisible by eight with a partial final tile.
- Nano checks the last valid cache row and commits verified rows without replaying the accepted prefix. Its tests cover rejected proposals and continuation.
- The server's private statistics stream identifies which completion produced the counters. Install the matching Desktop version to use the updated Pi integration.

## Performance

We compared [the 3.1.2 engine](https://github.com/0xZKnw/trellis/tree/5e4273ac9b8717257ea4550ffe69a818df7a9145) with the signed development build immediately before the release version change. The table shows median tokens per second over two warmed pairs in opposite orders on an Apple M5, 24 GB, macOS 27.2, on AC power. Each row keeps the mode, weights and length fixed. These bridge runs used greedy decoding, 2,048 positions and synthetic prompts. The signed release archive was checked for correctness separately.

| Mode and prompt / output tokens | Prefill | Decode | Full turn excluding load |
| --- | ---: | ---: | ---: |
| LFM3 1.7B v2 EXL3 5 bpw, DFlash2 ×4, code 516 / 128 | 1,953.6 → 2,442.3 | 167.0 → 215.4 | 1,025 → 801 ms |
| Qwen4 35B-A3B v3 EXL3 12 GB, MTP ×1, text 523 / 64 | 282.6 → 348.9 | 38.5 → 41.6 | 3,493 → 3,020 ms |
| Mistral 5 Nano 95B-A7B WynnD QAD 2.12 bpw, MTP ×2, code 324 / 64 | 86.0 → 110.1 | 21.9 → 25.6 | 6,651 → 5,405 ms |
| Muse Glimmer 1.5 30B EXL3 3 bpw, ordinary text 650 / 32 | 138.4 → 193.3 | 7.3 → 7.4 | 8,918 → 7,571 ms |

**Changing the decoding mode.** On sampled code, ordinary 3.1.2 decoding versus the new speculative modes yielded 76.6 → 163.9 tokens/s for LFM3 ×3 and 36.1 → 56.9 for Qwen4 ×3 at temperature 0.65. Muse ×7 reached 28.3 from 7.5 at temperature 0.7 with about 1.4 GB more process memory. An additional same-build Muse comparison gave 7.35 → 21.24 on a natural code request, and 7.28 → 15.41 then 7.20 → 13.01 on two French turns. Performance depends on acceptance. In an earlier sampled Nano text test, MTP ×2 on the intermediate build decoded 4.8% more slowly than ordinary 3.1.2 generation. See [all workloads, repetitions and limits](https://github.com/0xZKnw/trellis/blob/blood-engine-v3.1.3/docs/research/2026-12-27/resultats-m5.md).

## Installation and compatibility

Use Apple silicon with macOS 15 or later. These arm64 binaries have ad hoc signatures without Apple notarization. macOS may block them. Save the archive and [checksum](https://github.com/0xZKnw/trellis/releases/download/blood-engine-v3.1.3/Trellis-Blood-Engine-v3.1.3-arm64.tar.gz.sha256) in an empty directory. Check each result before continuing.

```sh
shasum -a 256 -c Trellis-Blood-Engine-v3.1.3-arm64.tar.gz.sha256
tar -xzf Trellis-Blood-Engine-v3.1.3-arm64.tar.gz
cd Trellis-Blood-Engine-v3.1.3-arm64
shasum -a 256 -c SHA256SUMS
./bin/lfm3_blood runtime-info
./bin/trellis list --json
```

Keep the directory intact for `serve`, Hub, MCP and calibration. Earlier native 3.1.x Desktop builds can install the engine alone from **Settings → Updates**. That path extracts only `lfm3_blood`. The [Desktop release](https://github.com/0xZKnw/trellis/releases/tag/v3.1.3) updates the full bundle. The older `engine-v` channel remains separate.

## Verification and limits

[Build source](https://github.com/0xZKnw/trellis/tree/68ad2754c0b2684c30a113f65d4ab2d2fc48a360) `68ad2754c0b2684c30a113f65d4ab2d2fc48a360` with Blood 0.0.24. Subsequent commits add documentation and evidence. [All seven source CI jobs passed](https://github.com/0xZKnw/trellis/actions/runs/52099142885), including 382 engine and 107 server tests. [Bounded CPU checks](https://github.com/0xZKnw/trellis/blob/blood-engine-v3.1.3/tools/proofs/README.md) covered 7,815 properties and reached 595 coverage goals across 37 harnesses. These checks do not prove GPU execution or full model behavior.

The extracted engine matched 840,512 finite FP32 scores bit for bit at four fixed prefixes. Metal checks covered 36 LFM3, 12 standard Qwen4 and 15 Nano generation configurations. Muse returned the same 342 response tokens with and without DFlash2. The sampled Muse verification test on the development build matched 260 full-vocabulary rows exactly, giving KL divergence zero on those rows. The existing greedy Muse verifier reached 0.00004846 in the larger KL direction and changed one synthetic argmax. These observations give no universal bound on other inputs, hardware or checkpoints. See the [package checks and remaining warnings](https://github.com/0xZKnw/trellis/blob/blood-engine-v3.1.3/docs/research/2026-12-27/desktop-engine-313.md).

## Artifacts

| File | Bytes | SHA-256 |
| --- | ---: | --- |
| `Trellis-Blood-Engine-v3.1.3-arm64.tar.gz` | 6,488,057 | `84e0c7c9f6ec36a45e3073447ae293947e8b2dbaf3ea389ef55fd58f24e5c39a` |
| `Trellis-Blood-Engine-v3.1.3-arm64.tar.gz.sha256` | 107 | `137d7b66382ecf8004d66f58bcaf54e4284b8cade22900b7a944a84fd962091f` |

### Executables in the archive

| File | Bytes | SHA-256 |
| --- | ---: | --- |
| `lfm3_blood` | 5,310,080 | `828d2432d59981e3ca75e0d01217f66ae70acbf2f6bdc9fd4edfa1e1cb04d5ea` |
| `trellis` | 6,494,416 | `11f4107a03d60228bc1957b7b597759c073ff30881bcf96be05f6db6c63a03bc` |
| `trellis-server` | 1,406,528 | `c077e205830cd1fd1bdd2ed41dcb08ec63bf6ac7df2f8695d0f2baaf3df260ef` |

## Acknowledgements

Thanks to [0xZKnw](https://github.com/0xZKnw) for the Metal kernels, [Muse sampling](https://github.com/0xZKnw/trellis/commit/e95e4fcdbb3843d19a471f6bcf34cb06d093d01a), [Qwen4 cache work](https://github.com/0xZKnw/trellis/commit/757c13863c99d5f2ad56198c3b626e1c53c1b1b7) and [Nano verification](https://github.com/0xZKnw/trellis/commit/084165b792091617a834ad34b85a3b28a541d665). Thanks to [Anomaly](https://github.com/anomalyco) for Blood, [turboderp and ExLlamaV3 contributors](https://github.com/turboderp-org/exllamav3) for EXL3, the [Apple MLX team](https://github.com/ml-explore/mlx) for Metal kernel research, and [Honkware](https://huggingface.co/Honkware) for the Muse exports used in testing.

[CLI and model guide](https://github.com/0xZKnw/trellis/blob/blood-engine-v3.1.3/docs/CLI.md) · [Source comparison](https://github.com/0xZKnw/trellis/compare/v3.1.2...blood-engine-v3.1.3) · [Licenses and notices](https://github.com/0xZKnw/trellis/blob/blood-engine-v3.1.3/docs/BUILD_AND_LICENSES.md#licenses-and-notices)
