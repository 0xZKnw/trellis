# Trellis Desktop 3.0.5 · build 141

**Mistral 5 Nano now opens turboderp’s 2.12 bpw model by default on Mac.** This release also reduces the work macOS does while displaying a reply and saves streaming responses without repeatedly rewriting the full chat history.

## Choosing Nano

Open **Models → Hugging Face → Recommended → Mistral → Mistral 5 Nano**. The card opens SC 2.12 bpw. To try 2.60 bpw, select `sc_2.60bpw` under **Version**. Download and select the model to switch. Your existing Henk0o download stays available, including in Agent.

The downloads are about 28.4 GB and 34.1 GB respectively. [Engine 3.0.2](https://github.com/0xZKnw/trellis/releases/tag/engine-v3.0.2) is included. Both SC versions support text with a 131,072-token context limit. They process prompts sequentially, so a long conversation can take time to start. Images and MTP are unavailable for SC.

## Window and streaming fixes

- The main window is opaque by default. This reduces the cost of compositing a large window on the built-in Retina display. Set `MLXL3_RUNE_NATIVE_HOME=1` before launch to bring back the transparent window and native Graphite layer.
- While only the current reply changes, Desktop saves it separately and atomically. After an interruption it can recover the reply against the matching conversation without replaying tools. Editing the conversation or finishing a turn still triggers a full save.
- Desktop appends incoming text in place and limits animations during long replies.

## Performance

In an [instrumented Mac window](https://github.com/0xZKnw/trellis/blob/3cab5e5aa11d4d021cb09d6d09177464c24b89ab/docs/performance/general/nano-desktop-20261219.md), median Chat decoding rose from **16.22 to 20.00 tokens/s** with the opaque window. Seven transparent and six opaque runs alternated on an M5 Mac with 24 GiB, macOS 27.2 and AC power. The development engine ran turboderp SC 2.12 with 38 input tokens, 64 output tokens, temperature zero and thinking off. All replies matched.

In a separate Agent check with a synthetic 19.6 MB history, median save time fell from 32.88 to 5.06 ms. This measures time spent saving. Neither test establishes throughput for long Agent sessions, other displays or other models.

## Installation and compatibility

Use **Settings → Updates → Search** or [download the Apple Silicon DMG](https://github.com/0xZKnw/trellis/releases/download/v3.0.5/MLXL3-Desktop-v3.0.5-b141-Apple-Silicon.dmg). The Mac app requires macOS 26.2 or newer. It is ad-hoc signed and not notarized. Windows uses a separate runtime; the changes above apply to Mac.

## Verification and limits

The local Rune suite passed 383 tests with 35 ignored by default. Three of those ran separately on an M5 Mac with the mounted DMG. Chat delivered separate thinking and final replies on both turboderp 2.12 and Henk0o 2.045 bpw. A five-turn Henk0o Agent test with pi 1.8.0 read and edited a temporary file, verified the edit on disk and finished with thinking off. These checks exercised the packaged runtime through Rune’s integration tests. A Finder launch and Windows inference were not tested.

Thinking and the final reply share the output budget. In our SC 2.12 greeting test, High thinking used the entire 96-token allowance before an answer appeared. With a 512-token allowance, the reply finished in 113 tokens. If this happens, increase the output limit or choose **No thinking**.

The [Windows packaging workflow](https://github.com/0xZKnw/trellis/actions/runs/50502963303) passed on retry after a network timing test exceeded its one-second limit. The downloaded installer matched its published SHA-256.

## Artifacts

- Source [`3cab5e5aa11d4d021cb09d6d09177464c24b89ab`](https://github.com/0xZKnw/trellis/commit/3cab5e5aa11d4d021cb09d6d09177464c24b89ab), tag `v3.0.5`.
- `mlxl3` (18,284,256 bytes), SHA-256 `846ccfb39582211469c55a6286e255b59dcfe9961e8c2d1f4bc30805277d7781`.
- `MLXL3-Desktop-v3.0.5-b141-Apple-Silicon.dmg` (165,539,019 bytes), SHA-256 `c555d204536b59c9dd84c6b9a5b51c87db75e9bebfff90acfb1275203a90549a`.
- `MLXL3-Desktop-v3.0.5-b141-Apple-Silicon.dmg.sha256` (110 bytes), SHA-256 `179d697c828b5d6d762c49a41b37a15f6a587956abb284b2a3067c7bc0074915`.
- `MLXL3-Desktop-v3.0.5-Windows-x64-setup.exe` (26,016,898 bytes), SHA-256 `663c4f9be80c3f726390d75d4c867872aac0a8e211441ed99e7bf04e7e92602d`.
- `MLXL3-Desktop-v3.0.5-Windows-x64-setup.exe.sha256` (108 bytes), SHA-256 `52938c247a7283f2bef530296a2584ab88f6831acd4e07a60d8c419745512f36`.

## Acknowledgements

Thanks to [0xZKnw](https://github.com/0xZKnw) for Desktop integration and testing, [turboderp](https://huggingface.co/turboderp) and [Henk0o](https://huggingface.co/Henk0o) for the quantized models, [Mistral AI](https://huggingface.co/mistralai) for Nano, [Rune](https://github.com/anomalyco/rune) for the interface, [pi](https://github.com/earendil-works/pi) for Agent and [Apple MLX](https://github.com/ml-explore/mlx) for inference.
