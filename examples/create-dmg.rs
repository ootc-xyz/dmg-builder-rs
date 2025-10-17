//! Example demonstrating how to load a JSON config and package a DMG with
//! `dmg_builder`.

use std::fs;
use std::path::{Path, PathBuf};

use dmg_builder::{BuildOptions, FinderBounds, FinderWindow, IconLocation, LayoutPlan, build_dmg};
use serde::Deserialize;

const DEFAULT_CONFIG: &str = "resources/example-config.json";
const DEFAULT_OUTPUT: &str = "target/example.dmg";
const DEFAULT_STAGE_DIR: &str = "target/dmg-stage";
const PLACEHOLDER_APP_NAME: &str = "ExampleApp.app";

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let config_path = args
        .iter()
        .position(|arg| arg == "--config")
        .and_then(|idx| args.get(idx + 1).cloned())
        .unwrap_or_else(|| DEFAULT_CONFIG.to_string());

    let output_path = args
        .iter()
        .position(|arg| arg == "--output")
        .and_then(|idx| args.get(idx + 1).cloned())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_OUTPUT));

    let config = load_config(&config_path)?;

    let stage_dir = PathBuf::from(DEFAULT_STAGE_DIR);
    if stage_dir.exists() {
        fs::remove_dir_all(&stage_dir)?;
    }

    if output_path.exists() {
        fs::remove_file(&output_path)?;
    }

    let background_path = resolve_background_path(&config, &config_path)?;
    let background_bytes = fs::read(&background_path)?;

    let bounds = FinderBounds::from_origin_size(
        config.dmg.window_origin.x,
        config.dmg.window_origin.y,
        config.dmg.window_size.width,
        config.dmg.window_size.height,
    );

    let window = FinderWindow::new(bounds)
        .with_icon_size(config.dmg.icon_size)
        .with_background(
            Path::new(&background_path)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("background.png"),
            &background_bytes,
        );

    let plan = LayoutPlan::new(stage_dir.clone(), window)
        .with_volume_name(&config.dmg.volume_name)
        .with_icon(IconLocation::new(
            PLACEHOLDER_APP_NAME,
            config.dmg.app_position.x,
            config.dmg.app_position.y,
        ))
        .with_icon(IconLocation::new(
            "Applications",
            config.dmg.application_folder_position.x,
            config.dmg.application_folder_position.y,
        ));

    plan.stage()?;
    create_placeholder_app(plan.stage_dir())?;
    create_applications_symlink(plan.stage_dir())?;

    let options = BuildOptions::new(plan.stage_dir(), &output_path)
        .with_volume_name(&config.dmg.volume_name)
        .with_format(&config.dmg.format);

    build_dmg(&plan, &options)?;
    println!("DMG created at {}", output_path.display());

    Ok(())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Config {
    dmg: DmgSection,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DmgSection {
    #[serde(default = "default_volume_name")]
    volume_name: String,
    #[serde(default = "default_format")]
    format: String,
    background: String,
    window_size: Size,
    #[serde(default = "default_window_origin")]
    window_origin: Position,
    #[serde(default = "default_icon_size")]
    icon_size: u32,
    app_position: Position,
    application_folder_position: Position,
}

#[derive(Debug, Deserialize)]
struct Size {
    width: i32,
    height: i32,
}

#[derive(Debug, Deserialize)]
struct Position {
    x: i32,
    y: i32,
}

fn default_volume_name() -> String {
    "Example DMG".to_string()
}

fn default_format() -> String {
    "UDZO".to_string()
}

fn default_window_origin() -> Position {
    Position { x: 200, y: 120 }
}

fn default_icon_size() -> u32 {
    128
}

fn load_config(path: &str) -> anyhow::Result<Config> {
    let data = fs::read_to_string(path)?;
    let config = serde_json::from_str(&data)?;
    Ok(config)
}

fn resolve_background_path(config: &Config, config_path: &str) -> anyhow::Result<PathBuf> {
    let config_dir = Path::new(config_path)
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));

    let background_path = Path::new(&config.dmg.background);
    let resolved = if background_path.is_absolute() {
        background_path.to_path_buf()
    } else {
        config_dir.join(background_path)
    };

    if resolved.exists() {
        Ok(resolved)
    } else {
        anyhow::bail!(
            "background image {} not found (resolved from {})",
            resolved.display(),
            config_path
        );
    }
}

fn create_placeholder_app(stage_dir: &Path) -> anyhow::Result<()> {
    let contents_dir = stage_dir
        .join(PLACEHOLDER_APP_NAME)
        .join("Contents")
        .join("MacOS");
    fs::create_dir_all(&contents_dir)?;

    let script_path = contents_dir.join("launch");
    let script = "#!/bin/bash\necho \"Example app launched from DMG\"\nread -n 1 -s -r -p \"Press any key to exit\"\n";
    fs::write(&script_path, script)?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&script_path)?.permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&script_path, perms)?;
    }

    let info_plist_path = contents_dir
        .parent()
        .expect("Contents directory should have a parent")
        .join("Info.plist");
    let plist = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple Computer//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key>
    <string>ExampleApp</string>
    <key>CFBundleExecutable</key>
    <string>launch</string>
    <key>CFBundleIdentifier</key>
    <string>com.example.dmg-builder</string>
    <key>CFBundleVersion</key>
    <string>1.0</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
</dict>
</plist>
"#;
    fs::write(info_plist_path, plist)?;

    Ok(())
}

fn create_applications_symlink(stage_dir: &Path) -> anyhow::Result<()> {
    let link_path = stage_dir.join("Applications");
    if link_path.exists() {
        fs::remove_file(&link_path)?;
    }

    #[cfg(target_family = "unix")]
    {
        std::os::unix::fs::symlink("/Applications", &link_path)?;
    }

    #[cfg(not(target_family = "unix"))]
    {
        anyhow::bail!("Creating Applications symlink requires a Unix-like platform");
    }

    Ok(())
}
