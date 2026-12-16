# Native loading shaders

The startup background ports `electron/startup-loom.js`; Calendar ports
`src/plugins/calendar/loom.ts` into Rune element WGSL shaders. These are GPU
backgrounds, not webviews or CPU-generated images. The shader equations, initial
poses (18s / 3.4s), bottom-up WebGL coordinates, palette and light/dark blends are
preserved. Color math runs in sRGB like WebGL, then converts back for Rune.

- Startup decorates the existing service status, error, retry and log controls.
  Its centered 430px drafting column now follows Electron's startup container:
  90px crosshair brand with a 2.5s scan, identity, 358px hatch-bordered stage
  frame, registration corners, live task count and local-privacy footer.
  Unlike Electron's optional summary preparation, the Rust supervisor has only
  three tasks; it displays three real rows and never invents a fourth operation.
- Calendar uses the loom for loading/collection with no report; a retained report
  stays visible during refresh. Disabled and idle Calendar states remain static.
- Pause/resume freezes the current pose and excludes paused time on resume.
- System reduced motion holds the initial pose without an animation clock.
- Hidden windows disable shader clocks; leaving a loading view removes its layer.
- Only backgrounds are shaded. Rune's shader failure fallback leaves status and
  controls intact on a plain themed surface. Progress is never simulated.

The startup port currently uses Electron's centered pointer pose, without its
optional pointer/press distortion. Rune schedules the shader on its native frame
clock rather than Electron's 30fps WebGL loop; device performance is not implied
by headless screenshot timings.

## Verification

```sh
cd prototypes/rune
~/.cargo/bin/cargo test --locked --bin threaddeck-rune-prototype
THREADDECK_LOADING_SNAPSHOT=/tmp/opencode/threaddeck-loom \
  ~/.cargo/bin/cargo test --locked loading_previews -- --ignored --nocapture
```

The opt-in GPU test renders both loaders in dark and light themes using synthetic
state only. It starts no services and requests no collection. Some Linux setups
also need `LD_LIBRARY_PATH=target/native-libs/usr/lib/x86_64-linux-gnu` as in
`run.sh`. Check the images as well as logs: Rune can preserve UI after a shader
compilation failure, so a successful process exit alone is not proof of a weave.
