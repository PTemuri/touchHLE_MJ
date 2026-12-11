/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */

// This header is force-included into the C sources built by Cargo for Android
// (see the CFLAGS set in ../build.gradle.kts).
//
// NDK r27 removed ALooper_pollAll(), which the SDL 2 revision bundled by
// rust-sdl2 still calls. ALooper_pollOnce() is the replacement named by the
// NDK, and the one newer SDL 2 releases use.
//
// The same flags reach assembly sources, which must not see C declarations.
#ifndef __ASSEMBLER__
#include <android/looper.h>
#define ALooper_pollAll ALooper_pollOnce
#endif
