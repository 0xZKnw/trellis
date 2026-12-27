<p align="center">
  <img src="desktop/resources/AppIcon.png" alt="" width="90">
</p>

<h1 align="center">Trellis Desktop</h1>

<p align="center">
  Run language models on your Mac. Chat, work on a project, or connect an editor to a local API.
</p>

<p align="center">
  <strong><a href="https://github.com/0xZKnw/trellis/releases/download/v3.1.3/Trellis-Desktop-v3.1.3-b150-arm64.dmg">Download 3.1.3 for Apple silicon</a></strong>
  &nbsp;·&nbsp; <a href="https://github.com/0xZKnw/trellis/releases/tag/v3.1.3">Release notes &amp; checksums</a>
  &nbsp;·&nbsp; <a href="https://github.com/0xZKnw/trellis/releases/tag/v3.0.9">Windows 3.0.9</a>
  &nbsp;·&nbsp; <a href="docs/BUILD_AND_LICENSES.md">Build from source</a>
  &nbsp;·&nbsp; <a href="https://discord.gg/9hU46NVNnY">Discord</a>
</p>

![Trellis working on a project, with three open tabs and a file read in the activity panel](docs/desktop/workbench/sidebar.png)

**Trellis Desktop** runs on Metal. Trellis 3.1.3 uses Blood 0.0.24 and bundles Pi 1.8.0 for agent sessions. The app includes the inference engine, command-line tools, HTTP server and EXL3 converter. Model weights are a separate download. Once a compatible model is on disk, you can chat offline.

## Get started

> **Updating from 3.0.9, 3.1.0, 3.1.1 or 3.1.2 on Mac?** Back up your chats, then open **Settings → Updates**. Trellis 3.1.3 [imports missing conversations](docs/MIGRATION.md#import-conversations) automatically and keeps your current drafts. You can reuse your models.

1. **Install.** On an Apple silicon Mac running **macOS 15 or later**, [verify the download](docs/MIGRATION.md#verify-the-download), open the disk image and drag **Trellis Desktop** into Applications. This build is ad hoc signed. Apple has not notarized it.
2. **Choose a model.** Open **Models** to select a local checkpoint or download a supported model. LFM3 1.7B is a small starting point. Available memory and Metal features determine which models fit.
3. **Start a conversation.** Ask a question, or choose **Open folder** to work on a project. Try *“Find the build instructions and tell me which tests I should run.”*

For terminal use without the app, [install the standalone Blood engine](docs/CLI.md#standalone-blood-engine). Desktop already includes the same engine.

## Working on a project

The **+** beside **Projects** opens the macOS folder picker. Use the **+** beside a project to start a task there or the **+** beside **Recent** to start with an empty private folder. Trellis [imports previous conversations](docs/MIGRATION.md#import-conversations) on launch.

Use **⌘K** to find a chat or command, **⌘T** to open the unsent draft and **⌃Tab** to move between conversations. Each tab keeps its draft. Click the activity panel to see the model’s reasoning and tool calls. If a file is binary, the agent can [continue with the next file](docs/desktop/workbench/agent-recovery.png) and keep earlier results.

[Workbench guide](desktop/README.md#workbench) · [Search](docs/desktop/workbench/search.png) · [Expanded activity](docs/desktop/workbench/thinking-open.png) · [Inspector](docs/desktop/workbench/inspector.png)

## Models

| Model family | What to use it for | Optional acceleration |
| --- | --- | --- |
| LFM3 1.7B | Text, tools and structured output | DFlash2 with a matching draft |
| Qwen4 35B-A3B and Cyber-Frost | Project work and image chat | Multi-token prediction with compatible weights |
| Mistral 5 Nano | Long documents and image chat | Experimental multi-token prediction, off by default |
| Muse-Glimmer 1.5 30B | Text, images and tools | DFlash2 with a matching assistant, TensorOps on supported Macs |

Trellis also supports local embeddings, image generation and SVG workflows with separate checkpoints. See the [model and format guide](docs/CLI.md#sharded-text-models) for exact exports, context limits and memory requirements.

## Terminal and local API

The bundled CLI shares the desktop model registry. Set `MODEL_DIR` to an existing, supported model folder.

```sh
trellis="/Applications/Trellis Desktop.app/Contents/MacOS/trellis"
"$trellis" register demo "$MODEL_DIR"
"$trellis" inspect demo --summary
"$trellis" run demo -p "Explain how a compiler works in three sentences." --max-tokens 128
```

For interactive chat, run `"$trellis" run demo`. To connect an editor, press **⌘K** in the app, choose **Local server**, select a model and start the server. Copy the base URL, model ID and key into your client. Stop the server to return to chat.

The local API supports OpenAI, Anthropic and Ollama request formats, including streaming and tools.

[CLI commands](docs/CLI.md) · [Server endpoints](server/README.md) · [MCP and retrieval examples](integrations/README.md)

## Native EXL3 conversion

In **Models → Quantization Studio**, select an LFM3 1.7B BF16 checkpoint and a new output folder. Trellis uses Metal and Accelerate to convert the weights and can compare the export with the source model. [Conversion settings and CLI examples](docs/CLI.md#native-exl3-conversion).

## Tools, storage and network boundaries

- Conversations and drafts live in your [local workspace](desktop/README.md#local-data). Model downloads, update checks and remote tools use the network.
- Allowed project tools run automatically. Check **Agent → Configure tools** before opening an unfamiliar project. Shell commands run with your macOS account’s permissions.
- The API listens on loopback by default. Keep the key private, including when sharing a copied curl command. See the [security policy](SECURITY.md).

## Development

[Build and test](docs/BUILD_AND_LICENSES.md) · [Desktop](desktop/README.md) · [Engine](engine/README.md) · [CPU reference](engine/reference/README.md) · [Contributing](CONTRIBUTING.md)

The [M5 measurements](docs/research/2026-12-26/nightshift/RESULTS.md) separate prompt processing, first-token latency and decoding. The [pre-release validation report](docs/research/2026-12-26/nightshift/MORNING_REPORT.md) records the hardware, workloads and remaining limits. [CI](https://github.com/0xZKnw/trellis/actions/workflows/ci.yml) runs model-free tests and [bounded checks](tools/proofs/README.md).

[GPL v3 or later](LICENSE) · [License details](docs/BUILD_AND_LICENSES.md#licenses-and-notices) · [Third-party notices](THIRD_PARTY_NOTICES.md)
