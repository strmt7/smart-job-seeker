# Native GGUF installation qualification

22 November 2026 · Windows x64 · Radeon RX 9070 XT with 16 GiB VRAM

Settings can install the default Qwen3.8 27B model and its vision projector
directly for llama.cpp. The app downloads the files into a private staging
directory, verifies both sizes and hashes, then activates the directory by
renaming it. Interrupted transfers resume from the number of bytes on disk.
The download requires its remaining size plus 2 GiB of free disk space.
The worker runs in an app-owned Windows Job capped at 512 MiB.
[Settings instructions](../RUNTIME_SETUP.md#native-model-installation)

## Pinned artifacts

The two GGUF files total 14,077,539,936 bytes (13.11 GiB). The catalogue pins
revision `4af51b3542f775b0a8e4b310bfb3f17e01c306c9` and records the upstream
Apache-2.0 license. Exact HTTP probes retrieved bytes 64 through 1023 of each
file. Both responses returned HTTP 206 with the expected range and length, and
the bytes matched the corresponding range of the previously qualified files.
[App catalogue](../../apps/web_app/native-model.json) · [Pinned upstream inventory](https://huggingface.co/unsloth/Qwen3.8-27B-GGUF/tree/4af51b3542f775b0a8e4b310bfb3f17e01c306c9)

| File | Bytes | SHA-256 |
| --- | ---: | --- |
| `Qwen3.8-27B-UD-Q3_K_XL.gguf` | 13,146,393,504 | `7b20f0679da6f5c6ec7971e241630f44fe1e123e5c99bfea90c433268b355723` |
| `mmproj-BF16.gguf` | 931,146,432 | `83ee4f4f205fa514161778c41df1ea14144faa0f713510893b63c2395f5c2d53` |

## Compiled Windows checks

The headless app used a private installed layout, profile and cache. The
completed weight was staged as a hard link to a verified fixture used read-only.
The first 729,819,840 bytes of the projector were copied into the partial
file. The remaining 192 MiB came from the actual upstream transfer. The
installer used its normal authenticated local endpoints and the isolated
profile had no Ollama model inventory.

| Check | Observed outcome |
| --- | --- |
| Pause | The task retained 47 MiB of newly downloaded data after 9.828 s from the first status check. A different task ID was refused. The temporary installer directory was removed. |
| Resume | The second task downloaded the remaining 145 MiB, verified both SHA-256 digests and activated the complete pair. The 30.699 s measurement includes independent rehashing after activation. |
| Native load | The app used the managed pair with llama.cpp `b12631` on Vulkan. The check confirmed an effective 65,536-token context and `xhigh` reasoning. The runtime stopped before the terminal response. Total elapsed time was 46.931 s. |
| Host limits | Minimum sampled available RAM was 18.02 GiB. Peak app Job commit was 16.45 GiB. The app Job, listener and sampler drained. |

The first live run activated the verified files but reported an installer
failure because Windows still listed a Job member immediately after the
worker exited. The supervisor now terminates remaining members of its own
Job and uses the bounded shared drain check before returning a result. The
successful retry used that change.

The Windows build and warnings-denied Clippy passed. Seven focused Rust tests
passed with two ignored, and the workspace passed 1,534 tests with 659 ignored.
All six installer and 17 existing model-worker Python tests passed. The final
build changed only the embedded Settings assets after the live native run.
All 180 web UI tests passed with those assets. Headless Chrome
`156.0.8078.80` exercised widths of 320, 390, 768 and 1,440 CSS pixels and
browser zoom at 80%, 125%, 200% and 400%. Screenshot review verified the
shortened model label at narrow width and 400% zoom.

The closing host snapshot reported 35.57 GiB available RAM, zero resident
models in the shared runtime, zero matching scheduled tasks and startup
entries, and no new firewall event 2099. The one process candidate was the
format check and its exit was verified. The service inventory timed out.
A registry fallback found zero matching paths among 889 readable service
image paths and 241 service DLL paths, with four keys inaccessible.

A complete first download from an empty cache on clean Windows still needs
qualification. The runtime check establishes local load, reasoning and
shutdown for this pair. The remaining workflow migrations and matched
comparisons govern when the Ollama integration can be retired. No application
or email was sent. [Retirement gate](../architecture/IMPLEMENTATION_2026-11-21.md#ollama-retirement-gate)

| Private evidence | SHA-256 |
| --- | --- |
| Source-bound Windows checks | `bfd8a11b5e7af4e08526dd3eaab00daedac52d350e346454951124fec28617a3` |
| Final Settings build | `de6afe3beda02778324be6ac5a5fb633e437490420acb8c3a87ccc54f723b109` |
| Upstream range receipt | `ae9be7a3e09da242c47eb63423483b8cee61ab3ad747110de6e077943a46c57b` |
| First installation attempt | `d00f28a7fa1e270a8246a27e65ee8c29d808aa36436367526a029a51a73883ad` |
| Verified installation and native load | `da5fee35998879f026178442b3781a43cb46d29cedd301b51bfeab5301d1de4c` |
| Native test containment | `a33d6e0b36ad18705a3c926c209f6f2b979386e9d19c6f1acec3efbea1478676` |
| Final Settings render | `4b3239d53660b98f25fc5e05149927ff5a98bc43fb6f4444bdcc7754f5145894` |
| Closing host snapshot | `e0d6bb8562db86189f9edd82567ed36e8075d7ffa81dea510a327502e0873ebe` |
| Service and firewall fallback | `3f029c7d7cfb85411ac275dcaad68280f43066a9d272b1bb55ec18626f62dd15` |

Private receipts remain under ignored `target/native-gguf-install-8de0ce7e/`.
