/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Entry points for fuzzing the file parsers. Only built with the `fuzzing`
//! feature; the fuzz targets are in `fuzz/`.

use crate::audio::AudioFile;
use crate::bundle::Bundle;
use crate::fs::BundleData;
use crate::image::Image;
use crate::mach_o::MachO;
use crate::mem::Mem;
use std::io::Cursor;

pub fn mach_o(bytes: &[u8]) {
    let mut mem = Mem::new();
    let _ = MachO::load_from_bytes(bytes, &mut mem, "fuzz".to_string(), 0);
}

pub fn plist(bytes: &[u8]) {
    let Ok(value) = plist::Value::from_reader(Cursor::new(bytes)) else {
        return;
    };
    let mut binary = Vec::new();
    value.to_writer_binary(&mut binary).unwrap();
    plist::Value::from_reader(Cursor::new(&binary)).unwrap();
    let mut xml = Vec::new();
    if value.to_writer_xml(&mut xml).is_ok() {
        plist::Value::from_reader(Cursor::new(&xml)).unwrap();
    }
}

/// An `.ipa` file: the zip archive, the bundle's `Info.plist`, its icon, and
/// the file tree touchHLE builds from the archive.
pub fn ipa(bytes: &[u8]) {
    let path = std::env::temp_dir().join(format!("touchHLE-fuzz-{}.ipa", std::process::id()));
    std::fs::write(&path, bytes).unwrap();
    if let Ok(bundle_data) = BundleData::open_ipa(&path) {
        let _ = Bundle::summary_from_host_path(bundle_data);
    }
    if let Ok(bundle_data) = BundleData::open_ipa(&path) {
        crate::fs::build_bundle_tree(bundle_data);
    }
}

pub fn image(bytes: &[u8]) {
    if let Ok(image) = Image::from_bytes(bytes) {
        let _ = image.to_png();
    }
}

pub fn audio(bytes: &[u8]) {
    let Ok(mut file) = AudioFile::read_from_vec(bytes.to_vec()) else {
        return;
    };
    let _ = file.audio_description();
    let _ = file.estimated_duration();
    let packet_size = file.packet_size_fixed() as usize;
    let mut buffer = vec![0; packet_size * 256];
    let mut offset = 0;
    while let Ok(read) = file.read_bytes(offset, &mut buffer) {
        if read == 0 {
            break;
        }
        offset += read as u64;
    }
}
