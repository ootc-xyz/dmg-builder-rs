# dmg_builder

`dmg_builder` is a Rust-native toolkit for crafting macOS disk images
(`.dmg` files) with fully customized Finder metadata.  It follows the same
goals as the original Python [`dmgbuild`](dmgbuild/README.rst): deterministic
window sizing, background artwork, icon placement, and support files—
all without scripting Finder or relying on deprecated Alias Manager APIs.

The crate is designed for use from build scripts, automated release tooling,
or lightweight CLIs.  It runs cross-platform for staging `.DS_Store`
structures and only shells out to `hdiutil` when packaging on macOS.

## What is this?

While `hdiutil` can generate DMGs from the command line, it offers no
high-level way to describe how the Finder window should look when end users
open the image. `dmg_builder` provides structured Rust APIs for:

- declaring Finder window geometry, toolbar/sidebar visibility, text and icon
  sizing
- positioning application bundles and the `/Applications` link
- embedding background artwork via Finder bookmarks
- writing deterministic `.DS_Store` payloads ready for packaging

Because it wraps macOS-specific tools at the final packaging step, DMG
creation only works on macOS. All metadata staging can still run on other
platforms for CI validation.

## Installation

Add the crate to your project:

```toml
[dependencies]
dmg_builder = { path = "." }
```

Or point to your preferred git/registry source once published.

## Development

- Clone the repo and install the stable Rust toolchain (tests work cross-platform).
- Run `cargo fmt --all`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` before submitting changes.
- Generate coverage (optional) with `cargo install cargo-llvm-cov` followed by \
  `cargo llvm-cov --workspace --all-features --html`.
- On macOS you can validate the DMG end-to-end via `cargo run --example create-dmg`.

## Usage

```rust
use dmg_builder::{
    build_dmg, BuildOptions, FinderBounds, FinderWindow, IconLocation,
    LayoutPlan,
};

let staging_dir = std::path::PathBuf::from("build/dmg-stage");

let window = FinderWindow::new(FinderBounds::new(200, 120, 860, 652))
    .with_icon_size(128)
    .with_background("background.png", include_bytes!("background.png"));

let layout = LayoutPlan::new(staging_dir.clone(), window)
    .with_icon(IconLocation::new("MyApp.app", 160, 200))
    .with_icon(IconLocation::new("Applications", 500, 200));

layout.stage()?;

#[cfg(target_os = "macos")]
build_dmg(&BuildOptions::new(&staging_dir, "MyApp.dmg"))?;
```

On non-macOS targets `build_dmg` returns an `UnsupportedPlatform` error,
allowing CI jobs to skip the packaging step gracefully.

### Customizing the Finder Experience

`LayoutPlan` captures all of the visual tweaks users expect from polished DMGs:

- **Volume name** – call `.with_volume_name("My Product")` on the plan or on
  `BuildOptions` to control the disk title Finder shows after mounting.
- **Window size & position** – use `FinderBounds::from_origin_size(x, y, width, height)`
  when constructing the `FinderWindow`.
- **Background image** – embed bytes with `.with_background("bg.png", bytes)`; the file
  is written to `.background/bg.png`.
- **Icon positions** – add `IconLocation::new("ItemName", x, y)` entries via `.with_icon(...)`
  for your app bundle, the `/Applications` link, and any extra items.
- **Icon size** – `.with_icon_size(128)` adjusts the Finder icon scaling.

Once staged, `build_dmg` mounts the temporary image, applies the same layout through
AppleScript, and re-packages it into the requested format (`UDZO` by default).

## Documentation

- [`dmgbuild` README (upstream inspiration)](dmgbuild/README.rst)
- `examples/create-dmg.rs` – end-to-end example that loads configuration from
  `resources/example-config.json` and produces a DMG with background art.

## Testing

Run the library tests with:

```bash
cargo test
```

The suite (to be extended) covers alias/bookmark serialization, Finder plist
generation, `.DS_Store` assembly, and staging directory layout.
