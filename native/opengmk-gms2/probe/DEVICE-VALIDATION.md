# Physical device validation

User report, 2026-11-29, ZERO Vulkan Probe 0.2.0: Adreno 740 integrated GPU, Vulkan Qualcomm driver, 42 pages, 5574 regions, 16 sprites, 2 draws, exact RGBA, 96 MiB resident of 128 MiB, 1.40 s diagnostic (not FPS). Local imported ZIP differs from the private CI reference (5550 regions). No game logic or surface presentation validated in 0.2.0.

0.2.1 user report: same physical Adreno 740, 5574 regions, exact RGBA, 96 MiB resident, diagnostic 1.44 s. Android surface 1032x834 Rgba8Unorm, FIFO, 120 present calls, zero skipped, 0.98 s (122.6 calls/s; static scene, not game FPS). No game logic tested.

0.2.3 user report, Galaxy S23 Ultra: GPU library loaded; AOT library failed dlopen due to unresolved __clear_cache. 0.2.4 replaced that dependency with ARM64 cache maintenance and passed CI linker and executable-memory checks.

0.2.4 physical user report, 2026-11-29: native Android ARM64; code generated locally; entries scanned 9441; isolated leaves 162; passed 162, failed 0; literal returns 50; 5184 bytes of machine code; compile/scan 0.298 s; native loop 0.000047 s. The imported version differs from the CI reference. This proves isolated leaf execution on hardware, not full gameplay or GML semantic parity; no gameplay FPS measured.

0.2.5 physical S23 Ultra: 9441 scanned, 162 passed, 0 failed, 50 literal returns, 0 arithmetic leaves; 5184 bytes; 0.337 s scan, 0.000039 s test loop. Strict constant arithmetic found no matching original entries; no game performance claim.

0.2.6 physical S23 Ultra: 9441 scanned; 186/186 isolated leaves passed all three cases; 50 literal returns, 0 arithmetic leaves, 24/24 resolved variable getters; 5952 bytes; 0.327 s compile/scan; 0.000030 s native test including mapping. Fixtures only, no live state or gameplay.

0.2.7 physical S23 Ultra: 9441 entries; 186/186 isolated leaves passed, 24/24 getters; 3/3 original assignments across three numeric fixtures; 2/2 matched original getter readback pairs; 240 state code bytes; compile/scan 0.543 s; isolated loop 0.000108 s. Caller-owned slots only, not live entities. No gameplay tested.


## 0.5.1 — user-reported physical Android validation (2026-12-01)

Samsung S23 Ultra / Adreno 740, Vulkan backend. Original room index 11, 348 quads, 15 batches, 132984 nontransparent pixels, 512x512 at native scale 1. Initial render 1.13 s. Surface 1032x834 Rgba8Unorm, FIFO, 120 present calls, 0 skipped, loop 0.99 s (121.1 calls/s, static image only). User screenshot shows houses, trees and magenta blocks on black background. Magenta blocks may be editor/control placeholders; their role is not yet verified. No game logic, layer rendering, lighting or gameplay demonstrated. Match with CI pixel count is not a full pixel equivalence check.
