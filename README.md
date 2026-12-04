# ZERO Sievert Android — Universal Performance Preview

**Current preview:** 0.3.0-auto1  
**Build branch:** `mobile/universal-performance-0.3`  
**Packaging:** the game data and the existing `libyoyo.so` runner remain inside the APK. This is not the clean loader/importer edition.

## Performance adaptation

- Starts with a conservative output-buffer height selected from total device RAM and available CPU core count.
- Reads the renderer from the actual game EGL context. Recognized Adreno/Mali and software-renderer strings can impose a conservative output-height ceiling.
- If the driver exposes `EGL_ANDROID_get_frame_timestamps` and `eglGetNextFrameIdANDROID`, the app samples submitted game frames on the game's GL thread. Five sustained samples below 50 FPS lower the output height; 20 sustained samples at or above 57 FPS allow a gradual recovery.
- Thermal protection lowers the output-height ceiling at moderate/severe/critical/emergency states. It restores the ceiling only after 15 consecutive seconds at normal thermal status.
- Manual output-height overrides remain available. The separate in-game quality profiles control GameMaker settings such as scene scale, grass, weather particles and specular quality.

## Important limits

- This preview is **ARM64 only**. 32-bit-only devices cannot run it without a compatible 32-bit GameMaker runner binary.
- Automatic resolution changes the Android output surface. It does not rewrite the GameMaker simulation, guarantee changes to internal scene/shadow/FBO targets, or guarantee a particular FPS.
- If the GPU driver does not expose the EGL frame-counter extension, automatic mode uses the device/renderer starting tier and thermal protection; it cannot perform FPS-driven up/down adaptation.
- GPU-name heuristics are conservative fallbacks, not benchmark scores. Unknown renderers are not assigned a fabricated performance tier.
- A build is not considered performance-validated until it has been installed and measured on low-, mid- and high-tier physical devices.

## Validation checklist

1. Confirm the game starts and reaches gameplay.
2. Test the same scene for at least 10 minutes with automatic mode enabled.
3. Record the actual GL renderer, output-surface dimensions, FPS-counter availability and thermal state.
4. Repeat on at least one low-, one mid- and one high-tier ARM64 device.
5. Compare automatic mode against manual 540p/720p/900p without changing game simulation speed.

Do not distribute the APK or game assets without the necessary rights. This repository is a private experimental development project.
