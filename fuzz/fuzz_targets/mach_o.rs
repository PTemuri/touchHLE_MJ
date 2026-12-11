/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
#![no_main]

use libfuzzer_sys::fuzz_target;

// The loader rejects binaries it does not support by panicking, so a panic
// is not a finding here. Memory errors, hangs and aborts still are.
fuzz_target!(
    init: {
        std::panic::set_hook(Box::new(|_| {}));
    },
    |data: &[u8]| {
        let _ = std::panic::catch_unwind(|| touchHLE::fuzzing::mach_o(data));
    }
);
