/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Pictures for Mega Jump's downloadable characters and worlds, taken from
//! another build of the game in the library (`--borrow-store-art`).
//!
//! Builds from 16.0.2 on downloaded each such item's pictures from the game's
//! server, which is gone. 21.0.4 carries them in its bundle, under
//! `dlc/payloads` and `dlc/store-payloads`, laid out as the older builds unpack
//! a download. The store catalog names every download by an address that ends
//! in its checksum; where a build's catalog and the other build's name the
//! same address, the files are the same, so they are copied into the app's
//! own download folder and recorded in its download cache, as if downloaded.
//! Nothing is downloaded, and the other build's files are only read.

use crate::bundle::Bundle;
use crate::frameworks::game_kit::score_service::Json;
use crate::fs::Fs;
use crate::paths;
use std::collections::BTreeMap;
use std::io::{Cursor, Read, Seek};
use zip::ZipArchive;

const CATALOG: &str = "ofx_offline_config.zip";
const CATALOG_FILE: &str = "ios_store.json";
/// Where the game keeps downloaded pictures, inside its sandbox.
const DOWNLOADS: &str = "Library/Caches/openfeint/dlc";
/// The game's record of finished downloads, inside [DOWNLOADS].
const DOWNLOAD_CACHE: &str = "ofx_offline_cache/cache.plist";

/// A download the catalog names: the folder it unpacks to, relative to
/// [DOWNLOADS], and the path of its address, which ends in its checksum.
#[derive(Debug, PartialEq)]
struct Download {
    folder: String,
    address: String,
}

fn address_path(url: &str) -> Option<String> {
    let rest = url.split_once("://")?.1;
    let path = &rest[rest.find('/')?..];
    let path = path.split(['?', '#']).next()?;
    Some(path.to_string())
}

/// The downloads a store catalog (`ios_store.json`) names.
fn downloads(catalog: &str) -> Vec<Download> {
    let Some(catalog) = Json::parse(catalog) else {
        return Vec::new();
    };
    let store = catalog.get("store").unwrap_or(&catalog);
    let mut result = Vec::new();
    let mut add = |kind: &str, identifier: Option<&str>, url: Option<&str>| {
        if let (Some(identifier), Some(address)) = (identifier, url.and_then(address_path)) {
            result.push(Download {
                folder: format!("{kind}/{identifier}"),
                address,
            });
        }
    };
    if let Some(Json::Array(deliverables)) = store.get("deliverables") {
        for deliverable in deliverables {
            let deliverable = deliverable.get("deliverable").unwrap_or(deliverable);
            add(
                "payloads",
                deliverable.string("identifier"),
                deliverable.string("payload_url"),
            );
        }
    }
    if let Some(Json::Array(skus)) = store.get("skus") {
        for sku in skus {
            let sku = sku.get("sku").unwrap_or(sku);
            add(
                "store-payloads",
                sku.string("deliverable_identifier"),
                sku.string("catalog_data_url"),
            );
        }
    }
    result
}

fn catalog_text<R: Read + Seek>(zip_bytes: R) -> Option<String> {
    let mut catalog = ZipArchive::new(zip_bytes).ok()?;
    let mut text = String::new();
    catalog
        .by_name(CATALOG_FILE)
        .ok()?
        .read_to_string(&mut text)
        .ok()?;
    Some(text)
}

fn file_names<R: Read + Seek>(archive: &ZipArchive<R>) -> Vec<String> {
    archive
        .file_names()
        .filter_map(|name| name.ok().map(|name| name.into_owned()))
        .collect()
}

/// Another build of the same app, as an `.ipa` file in the library.
struct Donor {
    name: String,
    archive: ZipArchive<std::fs::File>,
    /// The bundle's path inside the archive, with a trailing slash.
    bundle: String,
    downloads: Vec<Download>,
}

fn open_donor(path: &std::path::Path, bundle_id: &str) -> Option<Donor> {
    let file = std::fs::File::open(path).ok()?;
    let mut archive = ZipArchive::new(file).ok()?;
    let names = file_names(&archive);
    let bundle = names
        .iter()
        .filter_map(|name| name.strip_prefix("Payload/"))
        .filter_map(|name| name.split_once('/'))
        .find(|(app, _)| app.ends_with(".app"))
        .map(|(app, _)| format!("Payload/{app}/"))?;
    let mut info = Vec::new();
    archive
        .by_name(&format!("{bundle}Info.plist"))
        .ok()?
        .read_to_end(&mut info)
        .ok()?;
    let info = plist::Value::from_reader(Cursor::new(info)).ok()?;
    let identifier = info
        .as_dictionary()?
        .get("CFBundleIdentifier")?
        .as_string()?;
    if identifier != bundle_id {
        return None;
    }
    let mut catalog = Vec::new();
    archive
        .by_name(&format!("{bundle}{CATALOG}"))
        .ok()?
        .read_to_end(&mut catalog)
        .ok()?;
    let downloads = downloads(&catalog_text(Cursor::new(catalog))?);
    Some(Donor {
        name: path.file_name()?.to_string_lossy().into_owned(),
        archive,
        bundle,
        downloads,
    })
}

/// Copy the pictures of every download of this app's catalog that another
/// build in the library carries under the same address.
pub fn borrow(bundle: &Bundle, fs: &mut Fs) {
    let Ok(catalog) = fs.read(bundle.bundle_path().join(CATALOG)) else {
        log!("--borrow-store-art: this app has no store catalog.");
        return;
    };
    let Some(wanted) = catalog_text(Cursor::new(catalog)).map(|text| downloads(&text)) else {
        return;
    };
    let downloads_dir = fs.home_directory().join(DOWNLOADS);
    let cache_path = downloads_dir.join(DOWNLOAD_CACHE);
    let mut cache: BTreeMap<String, plist::Value> = fs
        .read(&cache_path)
        .ok()
        .and_then(|bytes| plist::Value::from_reader(Cursor::new(bytes)).ok())
        .and_then(plist::Value::into_dictionary)
        .map(|dictionary| dictionary.into_iter().collect())
        .unwrap_or_default();
    let wanted: Vec<Download> = wanted
        .into_iter()
        .filter(|download| !cache.contains_key(&download.address))
        .collect();
    if wanted.is_empty() {
        return;
    }

    let apps = paths::user_data_base_path().join(paths::APPS_DIR);
    let Ok(entries) = std::fs::read_dir(&apps) else {
        return;
    };
    let mut donors: Vec<Donor> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("ipa"))
        })
        .filter_map(|path| open_donor(&path, bundle.bundle_identifier()))
        .collect();

    let mut borrowed = 0;
    let mut sources = std::collections::BTreeSet::new();
    for download in &wanted {
        for donor in &mut donors {
            if !donor.downloads.contains(download) {
                continue;
            }
            let prefix = format!("{}dlc/{}/", donor.bundle, download.folder);
            let files: Vec<String> = file_names(&donor.archive)
                .into_iter()
                .filter(|name| name.starts_with(&prefix) && !name.ends_with('/'))
                .collect();
            if files.is_empty() {
                continue;
            }
            let folder = downloads_dir.join(&download.folder);
            if fs.create_dir_all(&folder).is_err() {
                return;
            }
            let mut copied = true;
            for name in &files {
                let mut bytes = Vec::new();
                let read = donor
                    .archive
                    .by_name(name)
                    .ok()
                    .and_then(|mut file| file.read_to_end(&mut bytes).ok());
                let target = folder.join(&name[prefix.len()..]);
                if read.is_none() || fs.write(&target, &bytes).is_err() {
                    copied = false;
                    break;
                }
            }
            if copied {
                let checksum = download.address.rsplit('/').next().unwrap_or_default();
                cache.insert(
                    download.address.clone(),
                    plist::Value::String(checksum.to_string()),
                );
                borrowed += 1;
                sources.insert(donor.name.clone());
                log_dbg!("Took {} from {}", download.folder, donor.name);
                break;
            }
        }
    }
    if borrowed == 0 {
        log!("--borrow-store-art: no other build in the library carries this app's downloads.");
        return;
    }
    let dictionary: plist::Dictionary = cache.into_iter().collect();
    let mut bytes = Vec::new();
    if plist::Value::Dictionary(dictionary)
        .to_writer_xml(&mut bytes)
        .is_ok()
        && fs
            .create_dir_all(downloads_dir.join("ofx_offline_cache"))
            .is_ok()
        && fs.write(&cache_path, &bytes).is_ok()
    {
        echo!(
            "Took the pictures of {} downloads from {}.",
            borrowed,
            sources.into_iter().collect::<Vec<_>>().join(", ")
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses() {
        assert_eq!(
            address_path("http://cdn.megajump.net/payloads/47168c3a").as_deref(),
            Some("/payloads/47168c3a")
        );
        assert_eq!(
            address_path(
                "http://s3.amazonaws.com/openfeint/xp/assets/payloads/141463/original?1317763172"
            )
            .as_deref(),
            Some("/openfeint/xp/assets/payloads/141463/original")
        );
        assert_eq!(address_path("not an address"), None);
    }

    #[test]
    fn catalog_downloads() {
        let catalog = r#"{"quay": "x", "store": {
            "deliverables": [{"deliverable": {"identifier": "a.char.razzle",
                "payload_url": "http://cdn.megajump.net/payloads/111"}},
                {"deliverable": {"identifier": "a.mp", "payload_url": null}}],
            "skus": [{"sku": {"deliverable_identifier": "a.char.razzle",
                "catalog_data_url": "http://cdn.megajump.net/store-payloads/222"}}]}}"#;
        assert_eq!(
            downloads(catalog),
            vec![
                Download {
                    folder: "payloads/a.char.razzle".to_string(),
                    address: "/payloads/111".to_string(),
                },
                Download {
                    folder: "store-payloads/a.char.razzle".to_string(),
                    address: "/store-payloads/222".to_string(),
                },
            ]
        );
    }
}
