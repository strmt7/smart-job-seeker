# Native runtime and Windows package checkpoint

24 November 2026 · Windows x64

## Five-case fit panel

The owned production path used llama.cpp `b12631` with Vulkan, a 65,536-token
context, `xhigh` reasoning effort and an 8,192-token completion allowance.
The controller verified the sources and binary through the run. The app
source scope matched `286f0fc5`. The stricter grader in `49a475de` verified
all eight recorded calls and reconciled the completed call count. Inputs and
the independent answer key were frozen before execution.

| Planned case | Observed score and range | Oracle score and range | Criterion checks |
| --- | --- | --- | --- |
| Inventory analyst | 57%, 14–100% | 79%, 57–100% | 2 of 3 |
| Inventory paraphrase | 50%, 0–100% | 79%, 57–100% | 1 of 3 |
| Inventory with added credential | Unscored | | |
| Accessibility test analyst | Unscored | | |
| Regional scheduling coordinator | Unscored | | |

The panel recorded two assessments and zero passes across five planned
cases. The independent qualification review on the first assessment
downgraded the supported stock-reconciliation criterion. The runtime stopped
after the 6 GiB host-RAM guard triggered. The observed minimum was
6,418,145,280 free physical bytes and the model Windows Job reached
17,854,832,640 bytes of committed memory. Teardown was verified. The last
three cases produced no native completions. Throughput comparison and
repeatability require a complete run under matched conditions.

The retained first-pass response proposed support for the stock count
comparison. Its independent reviewer returned `unknown` for the same
criterion, with no reason field. The paraphrase case had no completed
independent review. These are distinct failures. The candidate fact
establishes investigation by comparing counts with inventory postings.
The retained listings use both process and result language, so a held-out
follow-up must distinguish comparing evidence from explicitly resolving a
discrepancy and posting a correction. Three frozen controls cover the
supported method, an unproven outcome and an outcome with explicit
evidence. The original grades remain available. The controls await native
execution.

## Default bundle and standard-user install

With the native-only package change applied to `49a475de`, the Windows release
build, package contract and installer contract checks passed. The package used
the reviewed tool inputs from the previous bundle. Packaging took 142.24
seconds. The ZIP is 736,017,817 bytes, a reduction of 1,912,198,774 bytes
from the previous dual-runtime package. Python, LibreOffice, llama.cpp,
Chromium and Microsoft runtime inventories matched all 21,487 file hashes.
The default ZIP includes zero Ollama files.

Using a private Windows file profile and system-only PATH, a standard user
installed the bundle in 186.97 seconds. First headless launch reported the
llama.cpp default at 65,536 requested tokens and selected the bundled PDF
worker. This startup check left weights unloaded. The app exited gracefully,
its Windows Job drained and its listener was released. Uninstall took 54.23
seconds and preserved the encrypted database and DPAPI key byte-for-byte.
Minimum observed free RAM was 26.19 GiB.

The tested ZIP preceded the app README setup-copy correction. Native-only
repair and upgrade on a fresh Windows image, broader fit qualification and
native parity for the remaining comparison paths are open.

| Private result | SHA-256 |
| --- | --- |
| Native panel controller | `220bae56ddcb4e72192c90cb102cb5a72d62b9d10c78b32e39cd77fc53bf23ac` |
| Native panel report | `e63ae95df69cd7c8769de3c5eb055e86cb8c3ea4ee4d937f5d6526ddadc5dab0` |
| Strict panel grade | `e7cc642e0fdcf757d79a52e2cabcb1e0671a7417d967460db33d5f9599cb7e5b` |
| Default Windows ZIP | `b9ef599d1b82536076c0b83607c0502f456b95e035264afa79ac8a0ef53d292d` |
| Bundle build and contract checks | `6ff2f7171a01a10fae479b4e4253983b010ef34d85f774c29830f3281fa56bfe` |
| Standard-user install and removal | `38427d26bd771fb2a0ef8c7d15837cb860256c0e958a46a776630e7c480aeb6a` |
