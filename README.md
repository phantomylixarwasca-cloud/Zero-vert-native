# ZERO Sievert Android — Engine Profiler Preview

**Current preview:** 0.4.0-prof1  
**Build branch:** `mobile/engine-profiler-0.4`  
**Packaging:** the original game data and the existing `libyoyo.so` runner remain embedded. This is not the clean loader/importer edition.

## Downloading the 0.4 preview

The workflow attempts to attach the verified 0.4 APK as `ZERO-Sievert-Engine-Profiler-0.4.0-prof1`. If GitHub Actions storage quota is full, the build and signature checks can succeed while artifact upload fails; remove obsolete test artifacts and rerun. When the upload succeeds, open the run, expand **Artifacts**, and download the ZIP containing the APK and `SHA256SUMS.txt`.

## What this preview adds

- Compiles the repository's current `recovery/ModernHud.java` into the APK on every build; it is no longer only a source-side change.
- Samples process CPU time, GL-thread CPU time, GL queue wait, Android Java GC counters, Java heap and native heap estimates.
- Reports the submitted EGL frame rate when the driver exposes the frame-ID extension.
- Exposes renderer, backend, EGL surface size, GL viewport/FBO snapshot and thermal status.
- Adds a copyable device diagnostics report in the Android performance settings.
- Adds two in-game quality presets using settings already present in the recovered game's settings DSL:
  - **CPU-limited / sharp graphics:** retain 100% scene scale and specular quality while reducing grass density, dynamic grass and fog/rain work.
  - **GPU-limited / lower graphics load:** lower scene scale and specular work, with dynamic grass and fog/rain disabled.
- Retains the automatic output-surface resolution controller and gradual thermal recovery from 0.3.

## Reading the profiler correctly

- **Process CPU %** is normalized across the device's visible logical cores. It includes all threads in this app process.
- **GL CPU %** is the CPU time used by the thread that runs the game's GL queue, relative to one core. It is not total game CPU.
- **GL queue wait** is the delay between queuing a read-only sample and its execution on the game's GL thread. It can reveal a backed-up render queue, but it is not a frame-time measurement by itself.
- **GC Java** reports Android ART/Java runtime collection counters only. It does not measure GameMaker VM or native-engine memory management.
- **EGL FPS** is based on frame IDs submitted to the EGL surface. It is not a guaranteed display-present rate.
- **GPU frame time is not measured in this build.** A low GL-thread CPU percentage does not prove a GPU bottleneck; the thread may be waiting on synchronization, another thread, or the driver.
- Native heap is an Android allocator estimate, not total GPU/driver memory.

## Why this is a profiler build, not an engine rewrite

The current APK contains the recovered game's `assets/game.droid` and the existing `libyoyo.so` GameMaker runner. The runner's source and the game's original project source are not part of this build input. This preview does not patch proprietary engine internals, GameMaker simulation code, draw-call batching, or the game's compiled scripts. It first collects measurements so later changes can target a demonstrated bottleneck instead of guessing.

## Validation matrix

Use the same scene, save, game settings and test duration on each device. Run at least 10 minutes after the phone has reached a stable temperature.

| Test group | Suggested device | What to compare |
|---|---|---|
| Lower / older hardware | Galaxy M51 or similar | Process CPU, GL CPU, queue wait, submitted FPS, thermal state |
| Mid / high hardware | POCO F6 | Whether CPU/GL load or EGL frame rate is limiting |
| Flagship | Galaxy S23 Ultra | Whether a powerful SoC still shows a CPU-side or synchronization bottleneck |

For each run:
1. Open **Settings → Performance**.
2. Enable the FPS and resolution/thermal monitors.
3. Play the same demanding scene for 10 minutes.
4. Use **Copy device diagnostics** and save the report.
5. Compare the CPU-limited and GPU-limited in-game presets separately; change one variable at a time.

Do not compare FPS from different scenes or thermal states. Do not infer a GPU bottleneck from FPS alone.

## Compatibility and limits

- This preview is **ARM64 only**. 32-bit-only devices need a compatible 32-bit runner binary.
- Automatic resolution changes the Android output surface. It does not guarantee changes to internal scene, shadow or lighting targets.
- EGL frame counters and Java runtime counters depend on driver / Android support; unavailable metrics are shown as unavailable rather than fabricated.
- The CPU/GPU presets are manual diagnostic presets, not a continuously adaptive GameMaker quality controller.
- A build is not performance-validated until it has been installed and measured on low-, mid- and high-tier physical devices.

Do not distribute the APK or game assets without the necessary rights. This repository is a private experimental development project.
