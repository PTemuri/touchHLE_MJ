/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Utilities for working with bundles. So far we are only interested in the
//! application bundle.
//!
//! Relevant Apple documentation:
//! * [Bundle Programming Guide](https://developer.apple.com/library/archive/documentation/CoreFoundation/Conceptual/CFBundles/Introduction/Introduction.html)
//!   * [Anatomy of an iOS Application Bundle](https://developer.apple.com/library/archive/documentation/CoreFoundation/Conceptual/CFBundles/BundleTypes/BundleTypes.html)
//! * [Bundle Resources](https://developer.apple.com/documentation/bundleresources?language=objc)

use crate::fs::{BundleData, Fs, GuestPath, GuestPathBuf};
use crate::image::Image;
use crate::window::DeviceFamily;
use plist::dictionary::Dictionary;
use plist::Value;
use std::io::Cursor;

#[derive(Debug)]
pub struct Bundle {
    path: GuestPathBuf,
    plist: Dictionary,
}

/// See [Bundle::summary_from_host_path].
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub struct BundleSummary {
    pub display_name: String,
    pub version: String,
    pub identifier: String,
    /// Name of the app's directory inside the sandbox directory.
    pub sandbox_name: String,
    /// The icon as the app ships it, without rounded corners or sheen.
    pub icon_png: Option<Vec<u8>>,
}

impl Bundle {
    /// See [Fs::new] for meaning of `read_only_mode`.
    pub fn new_bundle_and_fs_from_host_path(
        mut bundle_data: BundleData,
        read_only_mode: bool,
    ) -> Result<(Bundle, Fs), String> {
        let plist_bytes = bundle_data.read_plist()?;

        let plist = Value::from_reader(Cursor::new(plist_bytes))
            .map_err(|_| "Could not deserialize plist data".to_string())?;

        let plist = plist
            .into_dictionary()
            .ok_or_else(|| "plist root value is not a dictionary".to_string())?;

        let bundle_name = format!(
            "{}.app",
            if let Some(canonical) = plist.get("CFBundleName") {
                canonical.as_string().unwrap()
            } else {
                bundle_data.bundle_name()
            }
        );
        let bundle_id = plist["CFBundleIdentifier"].as_string().unwrap();

        let version = ["CFBundleShortVersionString", "CFBundleVersion"]
            .iter()
            .find_map(|&key| plist.get(key)?.as_string());
        let sandbox_name = crate::fs::sandbox_name(bundle_id, version);
        let (fs, guest_path) = Fs::new(
            bundle_data,
            bundle_name,
            &sandbox_name,
            Some(bundle_id),
            read_only_mode,
        );

        let bundle = Bundle {
            path: guest_path,
            plist,
        };

        Ok((bundle, fs))
    }

    /// Read what a list of apps needs to show about a bundle, without
    /// setting up a filesystem or a sandbox for it.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub fn summary_from_host_path(mut bundle_data: BundleData) -> Result<BundleSummary, String> {
        let plist = Value::from_reader(Cursor::new(bundle_data.read_plist()?))
            .map_err(|_| "Could not deserialize plist data".to_string())?
            .into_dictionary()
            .ok_or_else(|| "plist root value is not a dictionary".to_string())?;
        let string = |key: &str| plist.get(key).and_then(|value| value.as_string());
        let identifier = string("CFBundleIdentifier")
            .ok_or_else(|| "Info.plist has no CFBundleIdentifier".to_string())?
            .to_string();
        let version = ["CFBundleShortVersionString", "CFBundleVersion"]
            .iter()
            .find_map(|&key| string(key));
        let display_name = ["CFBundleDisplayName", "CFBundleName"]
            .iter()
            .find_map(|&key| string(key).filter(|name| !name.is_empty()))
            .unwrap_or(bundle_data.bundle_name())
            .to_string();
        let sandbox_name = crate::fs::sandbox_name(&identifier, version);
        let version = version.unwrap_or_default().to_string();
        let bundle = Bundle {
            path: GuestPathBuf::from(String::new()),
            plist,
        };
        let icon_png = bundle
            .read_icon(|name| bundle_data.read_file(name).ok())
            .ok()
            .map(|icon| icon.to_png());
        Ok(BundleSummary {
            display_name,
            version,
            identifier,
            sandbox_name,
            icon_png,
        })
    }

    /// Create a fake bundle (see [crate::Environment::new_without_app]).
    pub fn new_fake_bundle() -> Bundle {
        Bundle {
            path: GuestPathBuf::from(String::new()),
            plist: Dictionary::new(),
        }
    }

    pub fn bundle_path(&self) -> &GuestPath {
        &self.path
    }

    pub fn bundle_identifier(&self) -> &str {
        self.plist["CFBundleIdentifier"].as_string().unwrap()
    }

    pub fn bundle_version(&self) -> &str {
        self.plist["CFBundleVersion"].as_string().unwrap()
    }

    pub fn display_version(&self) -> Option<&str> {
        ["CFBundleShortVersionString", "CFBundleVersion"]
            .iter()
            .find_map(|&key| self.plist.get(key)?.as_string())
    }

    pub fn bundle_localizations(&self) -> &[Value] {
        static EMPTY_VAL: Vec<Value> = Vec::new();
        self.plist
            .get("CFBundleLocalizations")
            .and_then(|v| v.as_array())
            .unwrap_or(&EMPTY_VAL)
    }

    /// Canonical name for the bundle according to Info.plist
    pub fn canonical_bundle_name(&self) -> Option<&str> {
        self.plist
            .get("CFBundleName")
            .map(|name| name.as_string().unwrap())
    }

    /// Name for the bundle, either the canonical name or, if there isn't one,
    /// the name this bundle has in the filesystem.
    pub fn bundle_name(&self) -> &str {
        self.path.file_name().unwrap().strip_suffix(".app").unwrap()
    }

    pub fn display_name(&self) -> &str {
        if let Some(display_name) = self.plist.get("CFBundleDisplayName") {
            display_name.as_string().unwrap()
        } else {
            ""
        }
    }

    pub fn minimum_os_version(&self) -> Option<&str> {
        self.plist
            .get("MinimumOSVersion")
            .map(|v| v.as_string().unwrap())
    }

    pub fn required_device_capabilities(&self) -> Vec<&str> {
        self.plist
            .get("UIRequiredDeviceCapabilities")
            .map(|v| {
                if let Some(dict) = v.as_dictionary() {
                    // TODO: support undesired capabilities
                    assert!(dict.values().all(|x| x.as_boolean().unwrap()));
                    dict.keys().map(|o| o.as_str()).collect()
                } else {
                    v.as_array()
                        .unwrap()
                        .iter()
                        .map(|o| o.as_string().unwrap())
                        .collect()
                }
            })
            .unwrap_or_default()
    }

    pub fn executable_path(&self) -> GuestPathBuf {
        // FIXME: Is this key optional? All iPhone apps seem to have it.
        self.path
            .join(self.plist["CFBundleExecutable"].as_string().unwrap())
    }

    pub fn launch_image_path(&self) -> GuestPathBuf {
        if let Some(base_name) = self.plist.get("UILaunchImageFile") {
            self.path
                .join(format!("{}.png", base_name.as_string().unwrap()))
        } else {
            self.path.join("Default.png") // not guaranteed to exist!
        }
    }

    pub fn status_bar_hidden(&self) -> bool {
        self.plist
            .get("UIStatusBarHidden")
            .and_then(|v| v.as_boolean())
            .unwrap_or(false)
    }

    fn find_icon(icon_files: &[plist::Value]) -> Option<&plist::Value> {
        ["Icon", "Icon-72"]
            .iter()
            .find_map(|icon| {
                icon_files.iter().find(|found_icon| {
                    found_icon
                        .as_string()
                        .is_some_and(|s| s.trim_end_matches(".png") == *icon)
                })
            })
            .or_else(|| icon_files.first())
    }

    fn icon_file_name(&self) -> Option<String> {
        // TODO: Fix this to what an actual iOS device does,
        // including Retina icons and such when we get there.
        // Reference: https://developer.apple.com/library/archive/qa/qa1686/_index.html
        // We check for the icon in the following order:
        // 1. CFBundleIconFile,
        // 2. CFBundleIconFiles for Icon, Icon-72,
        // 3. First in CFBundleIconFiles,
        // (Icon.png / icon.png failsafe is handled in read_icon(),
        // since it needs filesystem access.)
        let filename = self
            .plist
            .get("CFBundleIconFile")
            .or_else(|| {
                self.plist
                    .get("CFBundleIconFiles")
                    .and_then(|v| v.as_array())
                    .and_then(|a| Self::find_icon(a))
            })?
            .as_string()
            .unwrap();
        if filename.to_lowercase().ends_with(".png") {
            Some(filename.to_string())
        } else {
            Some(format!("{filename}.png"))
        }
    }

    /// Read and decode the icon. `read` takes the name of a file at the top
    /// level of the bundle.
    fn read_icon(&self, mut read: impl FnMut(&str) -> Option<Vec<u8>>) -> Result<Image, String> {
        let bytes = if let Some(name) = self.icon_file_name() {
            read(&name).ok_or_else(|| "Could not read icon file".to_string())?
        } else {
            // No explicit icon was specified in the plist; fall back to
            // checking the filesystem directly for Icon.png, then icon.png.
            read("Icon.png")
                .or_else(|| read("icon.png"))
                .ok_or_else(|| "Could not find app icon (Icon.png or icon.png)".to_string())?
        };
        Image::from_bytes(&bytes).map_err(|e| format!("Could not parse icon image: {e}"))
    }

    /// Load icon and round off its corners (and add sheen if needed) for
    /// display.
    pub fn load_icon(&self, fs: &Fs) -> Result<Image, String> {
        let mut image = self.read_icon(|name| fs.read(self.path.join(name)).ok())?;
        // UIPrerenderedIcon is used to avoid iOS applying a sheen effect,
        // should be boolean, but some apps use a string, so we check both.
        // See https://developer.apple.com/library/archive/qa/qa1614/_index.html
        // Default if it does not exist is NO/false.
        let add_sheen = !self
            .plist
            .get("UIPrerenderedIcon")
            .and_then(|v| v.as_boolean().or(v.as_string().map(|s| s == "YES")))
            .unwrap_or(false);
        // iPhone OS icons are 57px by 57px and the OS always applies a
        // 10px radius rounded corner (see e.g. documentation of
        // UIPrerenderedIcon). If the icon is larger for some reason,
        // let's scale to match.
        let corner_radius = (10.0 / 57.0) * (image.dimensions().0 as f32);
        image.round_corners(corner_radius, /* four_corners: */ true, add_sheen);
        Ok(image)
    }

    pub fn main_nib_filename(&self, device_family: Option<DeviceFamily>) -> Option<&str> {
        // TODO: extend this logic for all device-specific keys
        if let Some(device_family) = device_family {
            if device_family == DeviceFamily::iPad && self.plist.get("NSMainNibFile~ipad").is_some()
            {
                return self
                    .plist
                    .get("NSMainNibFile~ipad")
                    .map(|v| v.as_string().unwrap());
            }
        }
        self.plist
            .get("NSMainNibFile")
            .map(|v| v.as_string().unwrap())
    }

    pub fn supported_interface_orientations(&self) -> Vec<&str> {
        // UIInterfaceOrientation (iPhone OS 2.0) is a single string
        // (or a comma separated list of strings).
        // UISupportedInterfaceOrientations (iOS 3.2) is an array of strings and
        // takes precedence.
        self.plist
            .get("UISupportedInterfaceOrientations")
            .map(|v| {
                v.as_array()
                    .unwrap()
                    .iter()
                    .map(|o| o.as_string().unwrap())
                    .collect()
            })
            .unwrap_or_else(|| {
                if let Some(v) = self
                    .plist
                    .get("UIInterfaceOrientation") {
                    let str = v.as_string().unwrap();
                    if str.contains(',') {
                        log!("UIInterfaceOrientation is a comma separated list of strings ({}), splitting!", str);
                    }
                    str.split(',').collect()
                } else {
                    vec!["UIInterfaceOrientationPortrait"]
                }
            })
    }

    /// The font files the app lists for iOS to load (`UIAppFonts`).
    pub fn app_fonts(&self) -> Vec<&str> {
        self.plist
            .get("UIAppFonts")
            .and_then(Value::as_array)
            .map(|fonts| fonts.iter().filter_map(Value::as_string).collect())
            .unwrap_or_default()
    }

    pub fn device_family_array(&self) -> Vec<DeviceFamily> {
        self.plist
            .get("UIDeviceFamily")
            .map(|v| {
                v.as_array()
                    .unwrap()
                    .iter()
                    .map(|o| {
                        DeviceFamily::try_from(match o {
                            Value::Integer(i) => i.as_unsigned().unwrap(),
                            Value::String(s) => s.parse().unwrap(),
                            _ => unreachable!(),
                        })
                        .unwrap()
                    })
                    .collect()
            })
            .unwrap_or_else(|| vec![DeviceFamily::iPhone])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_summary_from_host_path() {
        let dir = std::env::temp_dir().join(format!(
            "touchHLE_test_summary_{}/Some Game.app",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("Info.plist"),
            r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>com.example.game</string>
<key>CFBundleVersion</key><string>1.2</string>
<key>CFBundleDisplayName</key><string></string>
</dict></plist>"#,
        )
        .unwrap();

        let summary = Bundle::summary_from_host_path(BundleData::open_any(&dir).unwrap()).unwrap();
        assert_eq!(summary.display_name, "Some Game");
        assert_eq!(summary.version, "1.2");
        assert_eq!(summary.identifier, "com.example.game");
        assert_eq!(summary.sandbox_name, "com.example.game_1.2");
        assert!(summary.icon_png.is_none());

        std::fs::write(dir.join("Info.plist"), "<plist><dict></dict></plist>").unwrap();
        assert!(Bundle::summary_from_host_path(BundleData::open_any(&dir).unwrap()).is_err());

        std::fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }
}
