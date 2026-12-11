/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Constants of frameworks that touchHLE does not otherwise implement
//! (Accounts, Social, Address Book, Core Text, Core Media, Mobile Core
//! Services), and a few of Core Foundation and Security. Apps link against
//! them and read them even where the features they belong to are never used.

use crate::dyld::{ConstantExports, HostConstant, HostDylib};
use crate::mem::SafeRead;
use crate::objc::{id, msg, msg_class};

/// Core Media's `CMTime`.
#[repr(C, packed)]
#[derive(Copy, Clone)]
struct CMTime {
    value: i64,
    timescale: i32,
    flags: u32,
    epoch: i64,
}
unsafe impl SafeRead for CMTime {}

const kCMTimeFlags_Valid: u32 = 1 << 0;
const kCMTimeFlags_PositiveInfinity: u32 = 1 << 2;

pub const DYLIB: HostDylib = HostDylib {
    path: "/System/Library/Frameworks/Accounts.framework/Accounts",
    aliases: &[
        "/System/Library/Frameworks/Social.framework/Social",
        "/System/Library/Frameworks/AddressBook.framework/AddressBook",
        "/System/Library/Frameworks/CoreText.framework/CoreText",
        "/System/Library/Frameworks/CoreMedia.framework/CoreMedia",
        "/System/Library/Frameworks/MobileCoreServices.framework/MobileCoreServices",
    ],
    class_exports: &[],
    constant_exports: &[CONSTANTS],
    function_exports: &[],
};

const CONSTANTS: ConstantExports = &[
    (
        "_ACFacebookAppIdKey",
        HostConstant::NSString("ACFacebookAppIdKey"),
    ),
    (
        "_ACFacebookPermissionsKey",
        HostConstant::NSString("ACFacebookPermissionsKey"),
    ),
    (
        "_ACFacebookAudienceKey",
        HostConstant::NSString("ACFacebookAudienceKey"),
    ),
    (
        "_ACFacebookAudienceEveryone",
        HostConstant::NSString("everyone"),
    ),
    (
        "_ACFacebookAudienceFriends",
        HostConstant::NSString("friends"),
    ),
    ("_ACFacebookAudienceOnlyMe", HostConstant::NSString("me")),
    (
        "_SLServiceTypeFacebook",
        HostConstant::NSString("com.apple.social.facebook"),
    ),
    (
        "_SLServiceTypeTwitter",
        HostConstant::NSString("com.apple.social.twitter"),
    ),
    (
        "_SLServiceTypeSinaWeibo",
        HostConstant::NSString("com.apple.social.sinaweibo"),
    ),
    ("_kCTFontAttributeName", HostConstant::NSString("NSFont")),
    (
        "_kCTForegroundColorAttributeName",
        HostConstant::NSString("CTForegroundColor"),
    ),
    (
        "_kCTParagraphStyleAttributeName",
        HostConstant::NSString("NSParagraphStyle"),
    ),
    (
        "_kCTUnderlineStyleAttributeName",
        HostConstant::NSString("NSUnderline"),
    ),
    (
        "_kUTTagClassFilenameExtension",
        HostConstant::NSString("public.filename-extension"),
    ),
    (
        "_kUTTagClassMIMEType",
        HostConstant::NSString("public.mime-type"),
    ),
    ("_kSecAttrAccessible", HostConstant::NSString("pdmn")),
    (
        "_kSecAttrAccessibleWhenUnlocked",
        HostConstant::NSString("ak"),
    ),
    (
        "_kCFBundleIdentifierKey",
        HostConstant::NSString("CFBundleIdentifier"),
    ),
    // Address Book property IDs.
    (
        "_kABPersonFirstNameProperty",
        HostConstant::Custom(|env| env.mem.alloc_and_write(0i32).cast().cast_const()),
    ),
    (
        "_kABPersonLastNameProperty",
        HostConstant::Custom(|env| env.mem.alloc_and_write(1i32).cast().cast_const()),
    ),
    (
        "_kABPersonPhoneProperty",
        HostConstant::Custom(|env| env.mem.alloc_and_write(3i32).cast().cast_const()),
    ),
    (
        "_kABPersonEmailProperty",
        HostConstant::Custom(|env| env.mem.alloc_and_write(4i32).cast().cast_const()),
    ),
    (
        "_kCFNull",
        HostConstant::Custom(|env| {
            let null: id = msg_class![env; NSNull null];
            env.mem.alloc_and_write(null).cast().cast_const()
        }),
    ),
    (
        "_kCFNumberNaN",
        HostConstant::Custom(|env| number(env, f64::NAN)),
    ),
    (
        "_kCFNumberPositiveInfinity",
        HostConstant::Custom(|env| number(env, f64::INFINITY)),
    ),
    (
        "_kCFNumberNegativeInfinity",
        HostConstant::Custom(|env| number(env, f64::NEG_INFINITY)),
    ),
    (
        "_kCMTimeZero",
        HostConstant::Custom(|env| cm_time(env, 0, 1, kCMTimeFlags_Valid)),
    ),
    (
        "_kCMTimeInvalid",
        HostConstant::Custom(|env| cm_time(env, 0, 0, 0)),
    ),
    (
        "_kCMTimePositiveInfinity",
        HostConstant::Custom(|env| {
            cm_time(
                env,
                0,
                0,
                kCMTimeFlags_Valid | kCMTimeFlags_PositiveInfinity,
            )
        }),
    ),
];

fn number(env: &mut crate::Environment, value: f64) -> crate::mem::ConstVoidPtr {
    let number: id = msg_class![env; NSNumber alloc];
    let number: id = msg![env; number initWithDouble:value];
    env.mem.alloc_and_write(number).cast().cast_const()
}

fn cm_time(
    env: &mut crate::Environment,
    value: i64,
    timescale: i32,
    flags: u32,
) -> crate::mem::ConstVoidPtr {
    let time = CMTime {
        value,
        timescale,
        flags,
        epoch: 0,
    };
    env.mem.alloc_and_write(time).cast().cast_const()
}
