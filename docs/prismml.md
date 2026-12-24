# PrismML / Bonsai cells

Choose **PrismML** in the cell editor to serve Bonsai GGUF models using Prism's
`PQ2_0` and `PTQ1_0` tensor formats. These files need the PrismML fork of
llama.cpp; an ordinary llama.cpp binary does not understand their tensor types.
The shared GGUF form keeps model/projector selection, CPU/GPU placement, context,
KV cache, presets, autostart, logs, health, slots and OpenAI-compatible routing.

Update caravan-scout before using this runner. The controller checks the scout's
`prismRuntime.supported` capability and refuses an old scout instead of silently
starting the stock binary. Selecting a file named PQ2_0/PTQ1_0 in the cell
editor's form selects PrismML, and the form's stock llama.cpp tab stays grey
with a specific explanation. Since issue #720 the controller does not refuse
such a file for the stock llama.cpp, and neither do the build window on a
machine's page and the «Engine ID» field of a saved build: the stock llama.cpp
refuses the file itself while it reads the header, and the build's log says why.
Renamed GGUF files may need manual runner selection.

A PrismML cell runs on the version of PrismML's package in use on its machine —
the one chosen for it, else the package's pin — where the machine holds it whole
(`engineHome`, the version's folder under `~/engines/prism/`); the runtime of
before is not a start's place, and a cell with no version in use is refused in
words naming the machine and `/engines` (#424). Its process and its saved
start.sh name that version's server and the libraries lying beside it. The
runtime of before is the official release `prism-b10743-adfffbe` — this
package's pin — which the scout used to install itself under
`~/.local/share/caravan/prismml/` at the first start: it checks the release
asset's SHA-256, unpacks into a temporary directory, verifies the binary and
publishes the installation only after success, and shows the download's progress
on the cell. A scout still does this for a start that names no version folder —
a start the controller no longer sends — and the owner kept that branch on
2026-12-07, when #425 was closed as not needed.
An ordinary llama.cpp cell runs on the version of llama.cpp's package in use on
its machine — the one chosen for it, else the package's pin — where the machine
holds it whole (`engineHome`); the build of before its `llamaServerBin` names is
not a start's place, and a cell with no version in use is refused in words
(#424).

The platforms listed below and the release chosen from the driver's supported
CUDA version are the runtime of before's. That runtime is never a start's place
(#424). A cell starts on the package's version, and a machine receives that
version only on Linux x86_64 with a driver supporting CUDA 13.3 or newer: the
package names a single archive, built for exactly that. On any other platform —
macOS, Linux arm64, a driver below 13.3, CPU, Vulkan or ROCm — a start needs a
package naming that platform's archive. No package does, and no task asks for
one: on 2026-12-01 the owner decided against a field naming archives by
platform (#423). There the install refuses, and the controller's refusal of the
start names the machine (#424).

Managed platforms of the runtime of before: Linux x86_64 CPU/CUDA, Linux arm64
CPU, macOS arm64/x86_64. Its CUDA selection uses the driver's supported CUDA
version: >=13.3 chooses 13.3, >=12.8 chooses 12.8, >=12.4 chooses 12.4. A CPU-only
cell hides CUDA devices. Linux x86_64 Vulkan/ROCm require explicit scout
configuration and matching host drivers. Windows is not currently a managed Prism
runtime in the scout.

The scout's optional config.json fields belong to the runtime of before:
`prismRuntimeDir` is the folder it installs into, `prismBackend` (`auto`, `cpu`,
`cuda`, `vulkan`, `rocm`) chooses which of the release's archives to fetch, and
`prismServerBin` names an already installed Prism server with matching libraries
beside it. The controller chooses none of them, and none is a cell's start's
place (#424). A start runs on a version of the package: an agent installs it, by
the words of «Install an engine» on `/engines` (#714), and the build's engine ID
names it. No separate server service is needed.

A Prism release can lag upstream flags. The scout checks the generated options
against the selected binary's --help and names unsupported options before
loading the model. It never silently drops a requested flag.

Runtime compatibility does not guarantee that a memory plan fits. Bonsai 27B
PQ2_0 weights alone occupy about 6.7 GiB; projector, KV cache and work buffers
add to this. Start with a modest context (e.g. 8192), one slot and appropriate
GPU layers, especially when other cells already occupy the card. Use CPU
placement or partial offload when GPU memory is insufficient.

Official sources: [PrismML llama.cpp](https://github.com/PrismML-Eng/llama.cpp),
[Bonsai demo](https://github.com/PrismML-Eng/Bonsai-demo),
[pinned release](https://github.com/PrismML-Eng/llama.cpp/releases/tag/prism-b10743-adfffbe).
