/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! The Security framework.

use crate::dyld::{export_c_func, ConstantExports, FunctionExports, HostConstant, HostDylib};
use crate::frameworks::foundation::{ns_array, ns_data, ns_string};
use crate::fs::GuestPathBuf;
use crate::mem::{ConstVoidPtr, GuestUSize, MutPtr, MutVoidPtr};
use crate::objc::{id, msg, msg_class, nil, release, retain, Class};
use crate::Environment;
use plist::Value;
use std::io::Cursor;

pub const DYLIB: HostDylib = HostDylib {
    path: "/System/Library/Frameworks/Security.framework/Security",
    aliases: &[],
    class_exports: &[],
    constant_exports: &[CONSTANTS],
    function_exports: &[FUNCTIONS],
};

#[derive(Default)]
pub struct State {
    /// `NSMutableDictionary*` for each item, once loaded from the file.
    keychain_items: Option<Vec<id>>,
    random: u64,
}
impl State {
    fn get(env: &mut Environment) -> &mut Self {
        &mut env.framework_state.security
    }
}

type OSStatus = i32;
const errSecSuccess: OSStatus = 0;
const errSecItemNotFound: OSStatus = -25300;

const KEYCHAIN_FILE_NAME: &str = "touchHLE_keychain.plist";

const kSecMatchLimit: &str = "m_Limit";
const kSecMatchLimitAll: &str = "m_LimitAll";
const kSecReturnData: &str = "r_Data";
const kSecReturnAttributes: &str = "r_Attributes";
const kSecValueData: &str = "v_Data";

const CONSTANTS: ConstantExports = &[
    ("_kSecClass", HostConstant::NSString("class")),
    ("_kSecClassGenericPassword", HostConstant::NSString("genp")),
    ("_kSecClassInternetPassword", HostConstant::NSString("inet")),
    ("_kSecAttrAccount", HostConstant::NSString("acct")),
    (
        "_kSecAttrAuthenticationType",
        HostConstant::NSString("atyp"),
    ),
    (
        "_kSecAttrAuthenticationTypeDefault",
        HostConstant::NSString("dflt"),
    ),
    ("_kSecAttrGeneric", HostConstant::NSString("gena")),
    ("_kSecAttrLabel", HostConstant::NSString("labl")),
    ("_kSecAttrSecurityDomain", HostConstant::NSString("sdmn")),
    ("_kSecAttrServer", HostConstant::NSString("srvr")),
    ("_kSecAttrService", HostConstant::NSString("svce")),
    ("_kSecAttrType", HostConstant::NSString("type")),
    ("_kSecMatchLimit", HostConstant::NSString(kSecMatchLimit)),
    ("_kSecMatchLimitOne", HostConstant::NSString("m_LimitOne")),
    (
        "_kSecMatchLimitAll",
        HostConstant::NSString(kSecMatchLimitAll),
    ),
    ("_kSecReturnData", HostConstant::NSString(kSecReturnData)),
    (
        "_kSecReturnAttributes",
        HostConstant::NSString(kSecReturnAttributes),
    ),
    ("_kSecValueData", HostConstant::NSString(kSecValueData)),
    ("_kSecRandomDefault", HostConstant::NullPtr),
];

fn keychain_directory(env: &Environment) -> GuestPathBuf {
    env.fs.home_directory().join("Library").join("Keychains")
}

fn value_to_object(env: &mut Environment, value: &Value) -> Option<id> {
    Some(match value {
        Value::String(string) => {
            let string = ns_string::from_rust_string(env, string.clone());
            crate::objc::autorelease(env, string)
        }
        Value::Data(bytes) => {
            let length = bytes.len() as GuestUSize;
            let buffer = env.mem.alloc(length);
            env.mem
                .bytes_at_mut(buffer.cast(), length)
                .copy_from_slice(bytes);
            msg_class![env; NSData dataWithBytesNoCopy:buffer length:length]
        }
        Value::Boolean(boolean) => msg_class![env; NSNumber numberWithBool:(*boolean)],
        Value::Integer(integer) => {
            let integer = integer.as_signed()?;
            msg_class![env; NSNumber numberWithLongLong:integer]
        }
        _ => return None,
    })
}

fn object_to_value(env: &mut Environment, object: id) -> Option<Value> {
    let class: Class = msg![env; object class];
    let is_kind_of = |env: &mut Environment, name: &str| {
        let superclass = env.objc.get_known_class(name, &mut env.mem);
        env.objc.class_is_subclass_of(class, superclass)
    };
    if is_kind_of(env, "NSString") {
        Some(Value::String(
            ns_string::to_rust_string(env, object).into_owned(),
        ))
    } else if is_kind_of(env, "NSData") {
        Some(Value::Data(ns_data::to_rust_slice(env, object).to_vec()))
    } else if is_kind_of(env, "NSNumber") {
        let integer: i64 = msg![env; object longLongValue];
        Some(Value::Integer(integer.into()))
    } else {
        None
    }
}

fn load_items(env: &mut Environment) -> Vec<id> {
    let path = keychain_directory(env).join(KEYCHAIN_FILE_NAME);
    let Some(Value::Array(stored_items)) = env
        .fs
        .read(&path)
        .ok()
        .and_then(|bytes| Value::from_reader(Cursor::new(bytes)).ok())
    else {
        return Vec::new();
    };
    let mut items = Vec::new();
    for stored_item in stored_items {
        let Value::Dictionary(attributes) = stored_item else {
            continue;
        };
        let item: id = msg_class![env; NSMutableDictionary new];
        for (key, value) in attributes.iter() {
            let Some(object) = value_to_object(env, value) else {
                continue;
            };
            let key = ns_string::from_rust_string(env, key.clone());
            () = msg![env; item setObject:object forKey:key];
            release(env, key);
        }
        items.push(item);
    }
    items
}

fn items(env: &mut Environment) -> Vec<id> {
    if State::get(env).keychain_items.is_none() {
        let items = load_items(env);
        State::get(env).keychain_items = Some(items);
    }
    State::get(env).keychain_items.clone().unwrap()
}

fn set_items(env: &mut Environment, items: Vec<id>) {
    let mut stored_items = Vec::new();
    for &item in &items {
        let mut attributes = plist::Dictionary::new();
        let keys: id = msg![env; item allKeys];
        let key_count: GuestUSize = msg![env; keys count];
        for i in 0..key_count {
            let key: id = msg![env; keys objectAtIndex:i];
            let object: id = msg![env; item objectForKey:key];
            let key = ns_string::to_rust_string(env, key).into_owned();
            if let Some(value) = object_to_value(env, object) {
                attributes.insert(key, value);
            } else {
                log!("Keychain attribute {:?} is not stored", key);
            }
        }
        stored_items.push(Value::Dictionary(attributes));
    }
    State::get(env).keychain_items = Some(items);

    let mut bytes = Vec::new();
    Value::Array(stored_items)
        .to_writer_binary(&mut bytes)
        .unwrap();
    let directory = keychain_directory(env);
    _ = env.fs.create_dir_all(&directory);
    if let Err(error) = env.fs.write(directory.join(KEYCHAIN_FILE_NAME), &bytes) {
        log!("Warning: could not write the keychain file: {:?}", error);
    }
}

fn is_search_key(key: &str) -> bool {
    key.starts_with("m_") || key.starts_with("r_") || key.starts_with("v_")
}

fn item_matches(env: &mut Environment, item: id, query: id) -> bool {
    let keys: id = msg![env; query allKeys];
    let key_count: GuestUSize = msg![env; keys count];
    for i in 0..key_count {
        let key: id = msg![env; keys objectAtIndex:i];
        if is_search_key(&ns_string::to_rust_string(env, key)) {
            continue;
        }
        let wanted: id = msg![env; query objectForKey:key];
        let actual: id = msg![env; item objectForKey:key];
        if actual == nil || !msg![env; wanted isEqual:actual] {
            return false;
        }
    }
    true
}

fn matching_items(env: &mut Environment, query: id) -> Vec<id> {
    items(env)
        .into_iter()
        .filter(|&item| item_matches(env, item, query))
        .collect()
}

fn query_flag(env: &mut Environment, query: id, key: &'static str) -> bool {
    let key = ns_string::get_static_str(env, key);
    let value: id = msg![env; query objectForKey:key];
    value != nil && msg![env; value boolValue]
}

fn SecItemAdd(env: &mut Environment, attributes: id, result: MutPtr<id>) -> OSStatus {
    let item: id = msg![env; attributes mutableCopy];
    let mut all_items = items(env);
    all_items.push(item);
    set_items(env, all_items);
    if !result.is_null() {
        env.mem.write(result, nil);
    }
    errSecSuccess
}

fn SecItemCopyMatching(env: &mut Environment, query: id, result: MutPtr<id>) -> OSStatus {
    let mut items = matching_items(env, query);
    if items.is_empty() {
        return errSecItemNotFound;
    }
    if result.is_null() {
        return errSecSuccess;
    }

    let limit_key = ns_string::get_static_str(env, kSecMatchLimit);
    let limit: id = msg![env; query objectForKey:limit_key];
    let return_all = limit != nil && ns_string::to_rust_string(env, limit) == kSecMatchLimitAll;
    if !return_all {
        items.truncate(1);
    }

    let return_data = query_flag(env, query, kSecReturnData);
    let return_attributes = query_flag(env, query, kSecReturnAttributes);
    let data_key = ns_string::get_static_str(env, kSecValueData);
    let mut results = Vec::new();
    for item in items {
        let value = if return_attributes {
            let attributes: id = msg![env; item mutableCopy];
            if !return_data {
                () = msg![env; attributes removeObjectForKey:data_key];
            }
            attributes
        } else if return_data {
            let data: id = msg![env; item objectForKey:data_key];
            retain(env, data)
        } else {
            nil
        };
        results.push(value);
    }

    let value = if return_all && results.iter().all(|&value| value != nil) {
        ns_array::from_vec(env, results)
    } else {
        results[0]
    };
    env.mem.write(result, value);
    errSecSuccess
}

fn SecItemUpdate(env: &mut Environment, query: id, attributes_to_update: id) -> OSStatus {
    let items = matching_items(env, query);
    if items.is_empty() {
        return errSecItemNotFound;
    }
    for item in items {
        () = msg![env; item addEntriesFromDictionary:attributes_to_update];
    }
    let all_items = self::items(env);
    set_items(env, all_items);
    errSecSuccess
}

fn SecItemDelete(env: &mut Environment, query: id) -> OSStatus {
    let items = matching_items(env, query);
    if items.is_empty() {
        return errSecItemNotFound;
    }
    let mut all_items = self::items(env);
    all_items.retain(|item| !items.contains(item));
    set_items(env, all_items);
    for item in items {
        release(env, item);
    }
    errSecSuccess
}

fn SecRandomCopyBytes(
    env: &mut Environment,
    _rnd: ConstVoidPtr,
    count: GuestUSize,
    bytes: MutVoidPtr,
) -> i32 {
    let state = State::get(env);
    if state.random == 0 {
        state.random = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |elapsed| elapsed.as_nanos() as u64 | 1);
    }
    let mut random = state.random;
    let buffer: Vec<u8> = (0..count)
        .map(|_| {
            random ^= random << 13;
            random ^= random >> 7;
            random ^= random << 17;
            (random >> 32) as u8
        })
        .collect();
    State::get(env).random = random;
    env.mem
        .bytes_at_mut(bytes.cast(), count)
        .copy_from_slice(&buffer);
    0
}

const FUNCTIONS: FunctionExports = &[
    export_c_func!(SecItemAdd(_, _)),
    export_c_func!(SecItemCopyMatching(_, _)),
    export_c_func!(SecItemUpdate(_, _)),
    export_c_func!(SecItemDelete(_)),
    export_c_func!(SecRandomCopyBytes(_, _, _)),
];
