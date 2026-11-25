# Native model loading and system RAM

The reviewed 64K Qwen profile loads without mapping the weights on Windows.
The app requests `--load-mode none` from its pinned llama.cpp build and
includes that setting in the model profile digest. Custom selections
continue to use the runtime's automatic loading policy.

The change follows the RAM interruptions recorded in
[embedded form rehearsal](COMPILED_FORM_LAYOUTS_2026-11-25.md)
and [contact preparation](JOB_BOUND_CONTACT_PREPARATION_2026-11-25.md).
The 6 GiB host reserve and the Windows Job commit limits still apply.

## Paired residency measurements

Four isolated short vision runs alternated automatic loading, loading without
file mapping, loading without file mapping again, and automatic loading. All
used the same verified Vulkan build `b12631-e300919cc`, Qwen 27B weights,
CPU projector, 65,536-token context, Q8 KV cache, reasoning effort and seed.
The runtime verified the current 64K slot, distinct `xhigh` prompt rendering,
and the exact fictional heading in all four runs. Each completion reported
84 tokens and a natural stop.

The test sampled the owned process every 500 ms and read the Windows process
and GPU counters while that process was alive. The working set measures
physical residency. Private process commit and peak Job commit measure
separate allocations. GPU samples describe the dedicated and shared counters
at the lowest host headroom observed while the model was alive.
[Windows process counters](https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-process_memory_counters_ex2) · [GPU accounting](https://devblogs.microsoft.com/directx/gpus-in-the-task-manager/)

| Loading mode | Peak sampled working set | Lowest sampled free host RAM | Peak Job commit | Dedicated GPU | Shared GPU |
| --- | ---: | ---: | ---: | ---: | ---: |
| Automatic 1 | 20.02 GiB | 9.34 GiB | 16.39 GiB | 7.00 GiB | 7.05 GiB |
| No mapping 1 | 9.18 GiB | 19.30 GiB | 16.93 GiB | 7.00 GiB | 7.56 GiB |
| No mapping 2 | 9.18 GiB | 18.24 GiB | 16.95 GiB | 7.00 GiB | 7.56 GiB |
| Automatic 2 | 20.02 GiB | 7.14 GiB | 16.39 GiB | 7.00 GiB | 7.05 GiB |

In the first automatic run, the GPU loader assigned all 66 layers to
Vulkan and reported a 521 MiB CPU-mapped model buffer. The process had
20.02 GiB in its working set at the lowest host headroom, including 8.59 GiB
of private working set. The first no-mapping run had 9.18 GiB in its
working set and 9.15 GiB of private working set at its lowest host headroom.
This isolates a large residency difference despite similar GPU placement
and slightly higher Job commit. The GPU still used shared system memory
under both profiles.

All four processes exited, their Jobs drained, and their native listeners
released. The initial probe using an explicit `--mmap` flag was refused by
the binary before model allocation. The pinned binary exposes the loading
choice through `--load-mode`. Its help, the failed launch and the native
counter captures remain in ignored storage.

| Native outcome | SHA-256 |
| --- | --- |
| Automatic 1 | `a63b076e362e46bd5bafacef8b781341a928d288c2a56390a64942a3faaf0cbf` |
| No mapping 1 | `4803bce288e5bc28d600eb4822b489dc568f7e3fb0469d4fe11a5851ad7898cc` |
| No mapping 2 | `fbb6c4b75ba1d3fe96d4dcbdc2667faa31d64a84ef4c3a1a43185735d3c1c5d7` |
| Automatic 2 | `d154abedd5374009fbc9b4cd9306f8d7c92ca01e562e39d1e8d253369e897558` |
| Windows EX2 counter documentation | `dfa42de936ddc91ddc47a66cfaa3d2390580da85b884b2e5a28c6cf94c1375af` |
| Windows process memory query documentation | `d18cfe47478e743d28ed554d52e357a12eccc600db44a0ec0426356f3ce6df92` |
| Windows GPU memory accounting documentation | `42272ede7d7a8cfa8d2a5607154f1dc50ace9b35974a7145e90e6e6bbb87584c` |

The four runs live under ignored `target/llama-server-qualification-0ebcbc4a/`.
Controlling Job receipts and new primary-source captures are under
`target/native-memory-research-dddd2262/`.

## Compiled Windows preparation

The compiled app reopened the frozen fictional German contact form from its
own job record, verified the email and its confirmation on the headless
review page, and left the unknown field blank. The independent grader
recorded 2 of 2 answerable fields, 0 unknown values entered and the declared
final review. The reopened screenshot displayed both values in separate rows.
The credential fixture verified its known candidate name and reached the
declared manual handoff on the required issuer reference, which was unknown.
The reopened workspace showed the saved review status for that attempt.
Both owned model sessions and workspaces exited.

Both used Qwen 3.8 27B at 65,536 effective tokens, `xhigh` and `load_mode none`.

| Preparation observation | Contact confirmation | Credential handoff |
| --- | ---: | ---: |
| Answerable fields verified | 2/2 | 1/1 |
| Unknown fields entered | 0/1 | 0/1 |
| Verified completions | 12 | 8 |
| Compiled UI stage | 638.918 s | 453.822 s |
| Minimum sampled available physical RAM | 19,568,943,104 bytes | 19,684,823,040 bytes |
| Native model peak Job commit | 18,858,295,296 bytes | 18,477,150,208 bytes |
| Whole qualification stage peak Job commit | 19,272,224,768 bytes | 18,884,132,864 bytes |

The source snapshot digest is
`1dcfc3c561704dd98a228c0f18bc0532c92949776f9027f746038083c441b894`.
| Private result directory | Qualification SHA-256 | Terminal SHA-256 |
| --- | --- | --- |
| `target/preparation-ui-fyipygnu/` | `e2dc84ed22bad5c4e9fc77d201f748b7d0758728a730e2090b1601467a1c95a6` | `0d86d38d5ebdf00d5d8594b0346136d65bb0d24e1d7a9ee48812b9a802cda3d6` |
| `target/preparation-ui-vexr3d1p/` | `d7f9e0027acded2ea5c2a5fcf25b39ef90b09372aa88411748dea9d9c0d2885c` | `55daf96fad0ae0824bdee9b4997b469e62494f4557cd5af88722eb16d8aedd37` |

The earlier memory-bound stops stay in their original report. The embedded
career-date workflow still needs a complete run with the new loading mode.
