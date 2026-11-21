# Scoped choices and larger option catalogs

21 November 2026. Four read-only native inspections matched the four declared
controls in two fictional held-out form families. Each editable page repeated
the same caption in two sections. The expected answers, untouched fields and
review pages were frozen before either model run.

| Held-out form | Verified at final review | Left blank |
| --- | --- | --- |
| German dropdowns named “Land” | Residence country displayed as “Kanada” for the saved Canada address. The option carried a separate native value. | Preferred work country |
| Custom radio groups named “City” | The contact address displayed the saved city. | Interview city |

Both first runs reached final review. They verified two of two supported
answers and left both unknown choices blank. The saved pages would have
displayed an additional review row if either optional choice had been set.
The two final screenshots and independent native reports matched the expected
rows. The owned Qwen 3.8 27B runs used 65,536 tokens, Q8 KV cache and
`xhigh`. They took 274.534 and 180.879 seconds and closed their sessions.

## Longer catalogs

The original option resolver discarded non-exact matches in any catalog
over 100 choices. The expanded regression had 151 labels per catalog and
recorded zero model calls where three bounded calls were expected.

The resolver now checks a minimum JSON size before copying the options. The
existing encoded request check accounts for escapes and field metadata. Each
proposal still requires a unique option in the complete catalog and native
validation before entry. The regression also exercises a smaller catalog
whose escaped labels exceed the encoded budget.

The separate development replay had 153 options, counting the empty entry.
Qwen selected “Canadá”, the last option, and independently verified the
visible selection and the final review row. The replay took 409.544 seconds
with the same 65,536-token Q8 profile and `xhigh`. The lowest sampled available
RAM was 16,600,612,864 bytes.

The Windows workspace passed 1,511 tests with 649 ignored. Clippy and the
Windows debug build passed. All replays closed without external delivery.
The final audit observed 34.0 GiB available RAM, zero resident models and no
remaining test processes or AppContainer profiles. Neither of the two
firewall rule changes matched the tested browser or app.

| Private evidence | SHA-256 |
| --- | --- |
| Frozen held-out truth | `b596a10a58f3c06d57e15990ed91aa0382b8f4c7de5c54e41cba69187d7a82a2` |
| Held-out native inventory | `feaa7bcc5cf11db3a3b9e51720adfce13fbf3135437c3c6ecb8f5daae774369c` |
| First-run panel | `ee1a73cea916ac57d56c85b8829f17ccf076dc83770c0ed7988f925847a2e88c` |
| Frozen large catalog | `7a28a9d97295cad98fb21e8a87715fca60d7ff458484720947a1881e3fd9cf66` |
| Before-fix catalog regression | `f801d4411e29f86abac6ec98cdcab7a02e3f301a8fd83a8ff5b60849a020ee9e` |
| Large-catalog native inventory | `64b4d872d6da2914ac624c5f2c29e38bd11b756ec8b93d81e1e3e5c2862bcae0` |
| Completed large-catalog replay | `56697b0be2f93a916e3d0939db78552b3d44dbfdafe25193a3f2368916dd2034` |
| Large-catalog final review image | `1696b8b0178d2e79240e257127f590282655b950a44ea7612fc13b2b7d8f4102` |
