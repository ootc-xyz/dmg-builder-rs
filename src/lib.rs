use std::fs;
use std::path::{Path, PathBuf};

use thiserror::Error;

/// Errors raised while staging metadata or packaging disk images.
#[derive(Debug, Error)]
pub enum DmgError {
    #[error("unsupported platform for DMG packaging")]
    UnsupportedPlatform,
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("plist parsing error: {0}")]
    Plist(#[from] plist::Error),
    #[error("command `{0}` failed: {1}")]
    Command(&'static str, String),
    #[error("missing mount point from hdiutil attach output")]
    MissingMountPoint,
}

pub type Result<T> = std::result::Result<T, DmgError>;

/// Finder window bounds: {left, top, right, bottom}.
#[derive(Debug, Clone, Copy)]
pub struct FinderBounds {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl FinderBounds {
    pub fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub fn from_origin_size(origin_x: i32, origin_y: i32, width: i32, height: i32) -> Self {
        Self {
            left: origin_x,
            top: origin_y,
            right: origin_x + width,
            bottom: origin_y + height,
        }
    }

    pub fn left(&self) -> i32 {
        self.left
    }

    pub fn top(&self) -> i32 {
        self.top
    }

    pub fn right(&self) -> i32 {
        self.right
    }

    pub fn bottom(&self) -> i32 {
        self.bottom
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn layout_stage_creates_background_folder() {
        let temp = tempdir().unwrap();
        let stage_dir = temp.path().join("stage");
        let window = FinderWindow::new(FinderBounds::from_origin_size(0, 0, 400, 300))
            .with_background("test.png", [1u8, 2, 3, 4]);
        let plan = LayoutPlan::new(stage_dir.clone(), window);

        plan.stage().unwrap();

        let background_dir = stage_dir.join(".background");
        assert!(background_dir.exists(), "background directory should exist");
        let bg_file = background_dir.join("test.png");
        assert!(bg_file.exists(), "background image should be written");
        let bytes = std::fs::read(bg_file).unwrap();
        assert_eq!(bytes, vec![1, 2, 3, 4]);
    }

    #[test]
    fn build_options_derives_volume_name_from_output() {
        let stage = Path::new("stage");
        let options = BuildOptions::new(stage, "artifacts/FancyApp.dmg");
        assert_eq!(options.volume_name(), "FancyApp");
        assert_eq!(options.format(), "UDZO");
    }

    #[test]
    #[cfg(not(target_os = "macos"))]
    fn build_dmg_returns_unsupported_on_non_macos() {
        let temp = tempdir().unwrap();
        let stage_dir = temp.path().join("stage");
        let window = FinderWindow::new(FinderBounds::from_origin_size(0, 0, 640, 480));
        let plan = LayoutPlan::new(stage_dir.clone(), window);
        plan.stage().unwrap();

        let opts = BuildOptions::new(plan.stage_dir(), stage_dir.join("test.dmg"));
        let err = build_dmg(&plan, &opts).unwrap_err();
        assert!(matches!(err, DmgError::UnsupportedPlatform));
    }
}

/// Background artwork bundled with the staged Finder window.
#[derive(Debug, Clone)]
pub struct BackgroundImage {
    file_name: String,
    bytes: Vec<u8>,
}

impl BackgroundImage {
    pub fn new(name: impl Into<String>, bytes: impl AsRef<[u8]>) -> Self {
        Self {
            file_name: name.into(),
            bytes: bytes.as_ref().to_vec(),
        }
    }

    pub fn file_name(&self) -> &str {
        &self.file_name
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

/// Finder window configuration for the resulting DMG.
#[derive(Debug, Clone)]
pub struct FinderWindow {
    bounds: FinderBounds,
    icon_size: u32,
    background: Option<BackgroundImage>,
}

impl FinderWindow {
    pub fn new(bounds: FinderBounds) -> Self {
        Self {
            bounds,
            icon_size: 128,
            background: None,
        }
    }

    pub fn with_icon_size(mut self, icon_size: u32) -> Self {
        self.icon_size = icon_size;
        self
    }

    pub fn with_background(mut self, name: impl Into<String>, bytes: impl AsRef<[u8]>) -> Self {
        self.background = Some(BackgroundImage::new(name, bytes));
        self
    }

    pub fn bounds(&self) -> FinderBounds {
        self.bounds
    }

    pub fn icon_size(&self) -> u32 {
        self.icon_size
    }

    pub fn background(&self) -> Option<&BackgroundImage> {
        self.background.as_ref()
    }
}

/// Finder icon and its position in the staged window.
#[derive(Debug, Clone)]
pub struct IconLocation {
    name: String,
    x: i32,
    y: i32,
}

impl IconLocation {
    pub fn new(name: impl Into<String>, x: i32, y: i32) -> Self {
        Self {
            name: name.into(),
            x,
            y,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn x(&self) -> i32 {
        self.x
    }

    pub fn y(&self) -> i32 {
        self.y
    }
}

/// High-level plan for staging Finder metadata prior to packaging.
#[derive(Debug, Clone)]
pub struct LayoutPlan {
    stage_dir: PathBuf,
    window: FinderWindow,
    icons: Vec<IconLocation>,
    volume_name: Option<String>,
}

impl LayoutPlan {
    pub fn new(stage_dir: PathBuf, window: FinderWindow) -> Self {
        Self {
            stage_dir,
            window,
            icons: Vec::new(),
            volume_name: None,
        }
    }

    pub fn with_volume_name(mut self, name: impl Into<String>) -> Self {
        self.volume_name = Some(name.into());
        self
    }

    pub fn with_icon(mut self, icon: IconLocation) -> Self {
        self.icons.push(icon);
        self
    }

    /// Ensure the staging directory and background art exist as Finder expects.
    pub fn stage(&self) -> Result<()> {
        if !self.stage_dir.exists() {
            fs::create_dir_all(&self.stage_dir)?;
        }

        if let Some(background) = self.window.background() {
            let background_dir = self.stage_dir.join(".background");
            fs::create_dir_all(&background_dir)?;
            fs::write(
                background_dir.join(background.file_name()),
                background.bytes(),
            )?;
        }

        Ok(())
    }

    pub fn stage_dir(&self) -> &Path {
        &self.stage_dir
    }

    pub fn window(&self) -> &FinderWindow {
        &self.window
    }

    pub fn icons(&self) -> &[IconLocation] {
        &self.icons
    }

    pub fn volume_name(&self) -> Option<&str> {
        self.volume_name.as_deref()
    }
}

/// Options for packaging a staged directory into a DMG.
#[derive(Debug, Clone)]
pub struct BuildOptions<'a> {
    stage_dir: &'a Path,
    output_path: PathBuf,
    volume_name: String,
    format: String,
}

impl<'a> BuildOptions<'a> {
    pub fn new(stage_dir: &'a Path, output: impl Into<PathBuf>) -> Self {
        let output_path = output.into();
        let volume_name = output_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Disk Image")
            .to_string();

        Self {
            stage_dir,
            output_path,
            volume_name,
            format: "UDZO".to_string(),
        }
    }

    pub fn with_volume_name(mut self, name: impl Into<String>) -> Self {
        self.volume_name = name.into();
        self
    }

    pub fn with_format(mut self, format: impl Into<String>) -> Self {
        self.format = format.into();
        self
    }

    pub fn stage_dir(&self) -> &Path {
        self.stage_dir
    }

    pub fn output_path(&self) -> &Path {
        &self.output_path
    }

    pub fn volume_name(&self) -> &str {
        &self.volume_name
    }

    pub fn format(&self) -> &str {
        &self.format
    }
}

/// Package the staged layout into a DMG file.
pub fn build_dmg(plan: &LayoutPlan, options: &BuildOptions<'_>) -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        macos::build(plan, options)
    }

    #[cfg(not(target_os = "macos"))]
    {
        let _ = plan;
        let _ = options;
        Err(DmgError::UnsupportedPlatform)
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use std::fs;
    use std::path::Path;
    use std::process::{Command, Stdio};
    use std::thread;
    use std::time::Duration;

    use plist::Value;

    use super::{BuildOptions, DmgError, FinderWindow, LayoutPlan, Result};

    const HDIUTIL: &str = "/usr/bin/hdiutil";
    const OSASCRIPT: &str = "/usr/bin/osascript";

    pub(super) fn build(plan: &LayoutPlan, options: &BuildOptions<'_>) -> Result<()> {
        let stage_dir = options.stage_dir();

        if !stage_dir.exists() {
            return Err(DmgError::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("staging directory {} does not exist", stage_dir.display()),
            )));
        }

        let rw_path = options.output_path().with_extension("rw.dmg");
        create_rw_image(stage_dir, &rw_path, options.volume_name())?;

        let attach_info = attach_rw_image(&rw_path)?;
        let mount_point = attach_info.mount_point;
        let device = attach_info.device;

        // Give Finder a moment to register the newly mounted volume before scripting it.
        thread::sleep(Duration::from_secs(1));

        configure_finder(
            plan.window(),
            plan.icons(),
            options.volume_name(),
            &mount_point,
        )?;

        detach_with_retries(&device, 12)?;

        convert_image(&rw_path, options.output_path(), options.format())?;
        fs::remove_file(&rw_path)?;

        Ok(())
    }

    struct AttachInfo {
        mount_point: String,
        device: String,
    }

    fn create_rw_image(stage_dir: &Path, rw_path: &Path, volume_name: &str) -> Result<()> {
        let status = Command::new(HDIUTIL)
            .arg("create")
            .arg("-ov")
            .arg("-fs")
            .arg("HFS+")
            .arg("-srcfolder")
            .arg(stage_dir)
            .arg("-format")
            .arg("UDRW")
            .arg("-volname")
            .arg(volume_name)
            .arg(rw_path)
            .status()?;

        if !status.success() {
            return Err(DmgError::Command(
                "hdiutil create",
                format!("failed with status {:?}", status.code()),
            ));
        }

        Ok(())
    }

    fn attach_rw_image(rw_path: &Path) -> Result<AttachInfo> {
        let output = Command::new(HDIUTIL)
            .arg("attach")
            .arg(rw_path)
            .arg("-plist")
            .arg("-readwrite")
            .arg("-noverify")
            .arg("-noautoopen")
            .output()?;

        if !output.status.success() {
            return Err(DmgError::Command(
                "hdiutil attach",
                String::from_utf8_lossy(&output.stderr).into_owned(),
            ));
        }

        let root = Value::from_reader_xml(output.stdout.as_slice())?;
        let dict = root.as_dictionary().ok_or(DmgError::MissingMountPoint)?;

        let entities = dict
            .get("system-entities")
            .and_then(Value::as_array)
            .ok_or(DmgError::MissingMountPoint)?;

        for entity in entities {
            if let (Some(mount), Some(dev)) = (
                entity
                    .as_dictionary()
                    .and_then(|d| d.get("mount-point"))
                    .and_then(Value::as_string),
                entity
                    .as_dictionary()
                    .and_then(|d| d.get("dev-entry"))
                    .and_then(Value::as_string),
            ) {
                if mount.starts_with("/Volumes/") {
                    return Ok(AttachInfo {
                        mount_point: mount.to_string(),
                        device: dev.to_string(),
                    });
                }
            }
        }

        Err(DmgError::MissingMountPoint)
    }

    fn configure_finder(
        window: &FinderWindow,
        icons: &[super::IconLocation],
        volume_name: &str,
        mount_point: &str,
    ) -> Result<()> {
        let bounds = window.bounds();
        let icon_size = window.icon_size();
        let background_path = window
            .background()
            .map(|bg| format!("{}/.background/{}", mount_point, bg.file_name()));

        let mut script = String::new();
        script.push_str("tell application \"Finder\"\n");
        script.push_str(&format!("    tell disk \"{}\"\n", volume_name));
        script.push_str("        open\n");
        script.push_str("        set current view of container window to icon view\n");
        script.push_str("        set toolbar visible of container window to false\n");
        script.push_str("        set statusbar visible of container window to false\n");
        script.push_str(&format!(
            "        set bounds of container window to {{{}, {}, {}, {}}}\n",
            bounds.left(),
            bounds.top(),
            bounds.right(),
            bounds.bottom()
        ));
        script.push_str("        set viewOptions to the icon view options of container window\n");
        script.push_str(&format!(
            "        set icon size of viewOptions to {}\n",
            icon_size
        ));
        script.push_str("        set arrangement of viewOptions to not arranged\n");

        if let Some(path) = background_path {
            script.push_str(&format!(
                "        set background picture of viewOptions to POSIX file \"{}\"\n",
                path
            ));
        }

        for icon in icons {
            script.push_str(&format!(
                "        try\n            set position of item \"{}\" to {{{}, {}}}\n        end try\n",
                icon.name(),
                icon.x(),
                icon.y()
            ));
        }

        script.push_str("        delay 0.5\n");
        script.push_str("        close container window\n");
        script.push_str("        open\n");
        script.push_str("        delay 0.5\n");
        script.push_str("    end tell\n");
        script.push_str("end tell\n");

        run_finder_script(&script, 5)
    }

    fn detach_with_retries(device: &str, retries: usize) -> Result<()> {
        for attempt in 0..=retries {
            let status = Command::new(HDIUTIL).arg("detach").arg(device).status()?;
            if status.success() {
                return Ok(());
            }

            if attempt == retries {
                return Err(DmgError::Command(
                    "hdiutil detach",
                    format!("failed after {} retries", retries + 1),
                ));
            }

            thread::sleep(Duration::from_secs(1));
        }

        Ok(())
    }

    fn convert_image(rw_path: &Path, output_path: &Path, format: &str) -> Result<()> {
        let mut cmd = Command::new(HDIUTIL);
        cmd.arg("convert")
            .arg(rw_path)
            .arg("-format")
            .arg(format)
            .arg("-o")
            .arg(output_path);

        let output = cmd.output()?;

        if !output.status.success() {
            return Err(DmgError::Command(
                "hdiutil convert",
                String::from_utf8_lossy(&output.stderr).into_owned(),
            ));
        }

        Ok(())
    }

    fn run_finder_script(script: &str, retries: usize) -> Result<()> {
        let mut last_err = None;
        for attempt in 0..=retries {
            match execute_script(script) {
                Ok(()) => return Ok(()),
                Err(err) => {
                    last_err = Some(err);
                    if attempt == retries {
                        break;
                    }
                    thread::sleep(Duration::from_millis(500));
                }
            }
        }

        Err(last_err.unwrap_or_else(|| {
            DmgError::Command("osascript", "failed to execute Finder script".into())
        }))
    }

    fn execute_script(script: &str) -> Result<()> {
        let mut child = Command::new(OSASCRIPT)
            .arg("-")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()?;

        {
            let stdin = child
                .stdin
                .as_mut()
                .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::Other, "missing stdin"))?;
            use std::io::Write;
            stdin.write_all(script.as_bytes())?;
        }

        let output = child.wait_with_output()?;
        if !output.status.success() {
            return Err(DmgError::Command(
                "osascript",
                String::from_utf8_lossy(&output.stderr).into_owned(),
            ));
        }

        Ok(())
    }
}
