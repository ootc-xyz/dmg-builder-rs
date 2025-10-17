# dmg_builder Tutorial

This walkthrough shows how to stage a macOS-ready disk image layout and package
it into a `.dmg` using the `dmg_builder` crate. The workflow mirrors what the
Python `dmgbuild` project offers but keeps everything in Rust.

## 1. Install prerequisites

- Rust toolchain (`cargo`, `rustc`)
- macOS host when you want to generate the final DMG (staging works anywhere)

The library only shells out to macOS utilities for the packaging step, so CI
jobs on Linux or Windows can still run metadata staging and unit tests.

## 2. Add the crate

If you are consuming the library from another project, add it to your manifest:

```toml
[dependencies]
dmg_builder = { path = "." }
```

If you publish the crate, use the appropriate registry or git specification
instead of `path`.

## 3. Describe the Finder layout

The Finder window is controlled via `FinderWindow` and `LayoutPlan`:

```rust
use dmg_builder::{
    FinderBounds, FinderWindow, IconLocation, LayoutPlan,
};

let stage_dir = std::path::PathBuf::from("target/dmg-stage");

let window = FinderWindow::new(
    FinderBounds::from_origin_size(200, 120, 660, 532),
)
.with_icon_size(128)
.with_background("bg.png", include_bytes!("resources/bg.png"));

let plan = LayoutPlan::new(stage_dir, window)
    .with_volume_name("Example DMG")
    .with_icon(IconLocation::new("ExampleApp.app", 160, 200))
    .with_icon(IconLocation::new("Applications", 500, 200));
```

- `FinderBounds::from_origin_size` matches Finder’s window rectangle
- `with_background` embeds artwork into `.background/`
- `with_icon` fixes icon coordinates

## 4. Stage the directory

```rust
plan.stage()?;
```

This ensures the staging folder exists and writes background artwork into
`.background`. At this point you can copy your real app bundle into the stage
directory (the example builds a placeholder bundle programmatically).

## 5. Package into a DMG (macOS only)

```rust
use dmg_builder::{build_dmg, BuildOptions};

let options = BuildOptions::new(plan.stage_dir(), "target/MyApp.dmg")
    .with_volume_name("Example DMG")
    .with_format("UDZO");

build_dmg(&plan, &options)?;
```

`build_dmg` shells out to `hdiutil` to create a read-write disk image, mounts
it, applies Finder scripting via AppleScript, and converts the final artifact
to the requested format.

- On non-macOS hosts the function returns `DmgError::UnsupportedPlatform`
- Staging can still be tested cross-platform, making the crate CI-friendly

## 6. Try the example

The repository includes an end-to-end example driven by a JSON config and the
bundled `resources/bg.png` background image:

```bash
cargo run --example create-dmg -- --config resources/example-config.json \
    --output target/example.dmg
```

The example:

1. Reads `example-config.json`
2. Stages a Finder layout with the specified icon positions
3. Generates a placeholder `.app` bundle and the `/Applications` symlink
4. Invokes `build_dmg` to produce `target/example.dmg`

Run the command on macOS and open the resulting DMG in Finder to verify the
layout.

## 7. Extending the pipeline

- Replace the placeholder app bundle with your signed application
- Adjust the JSON to tweak window size, icon positions, or volume name
- Integrate the library into release automation or CI jobs that publish DMGs

With these building blocks you can recreate the polished disk image experience
popularized by the original `dmgbuild`, while keeping the implementation in
Rust and compatible with CI pipelines.
