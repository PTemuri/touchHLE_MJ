/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! The parts of ICU (`libicucore`) that apps use directly: `uregex.h` and a
//! few helpers.
//!
//! Regular expressions are matched by the `regex` crate. Its syntax covers
//! most of ICU's, but not look-around, back-references or possessive
//! quantifiers; patterns using those fail to compile with a syntax error
//! status, as an invalid pattern would in ICU.

use crate::dyld::{export_c_func, FunctionExports};
use crate::mem::{ConstPtr, GuestUSize, MutPtr, MutVoidPtr};
use crate::Environment;
use regex::{Regex, RegexBuilder};
use std::collections::HashMap;

type UChar = u16;
type UBool = bool;
type UErrorCode = i32;
const U_ILLEGAL_ARGUMENT_ERROR: UErrorCode = 1;
const U_INDEX_OUTOFBOUNDS_ERROR: UErrorCode = 8;
const U_BUFFER_OVERFLOW_ERROR: UErrorCode = 15;
const U_REGEX_RULE_SYNTAX: UErrorCode = 66304;
const U_REGEX_INVALID_STATE: UErrorCode = 66306;

const UREGEX_CASE_INSENSITIVE: u32 = 2;
const UREGEX_COMMENTS: u32 = 4;
const UREGEX_MULTILINE: u32 = 8;
const UREGEX_DOTALL: u32 = 32;

const ERROR_NAMES: &[(UErrorCode, &str)] = &[
    (0, "U_ZERO_ERROR"),
    (U_ILLEGAL_ARGUMENT_ERROR, "U_ILLEGAL_ARGUMENT_ERROR"),
    (7, "U_MEMORY_ALLOCATION_ERROR"),
    (U_INDEX_OUTOFBOUNDS_ERROR, "U_INDEX_OUTOFBOUNDS_ERROR"),
    (U_BUFFER_OVERFLOW_ERROR, "U_BUFFER_OVERFLOW_ERROR"),
    (16, "U_UNSUPPORTED_ERROR"),
    (U_REGEX_RULE_SYNTAX, "U_REGEX_RULE_SYNTAX"),
    (U_REGEX_INVALID_STATE, "U_REGEX_INVALID_STATE"),
];

type URegularExpression = MutVoidPtr;

/// Text converted for matching. Offsets in ICU's API count UTF-16 code units,
/// offsets in the `regex` crate count UTF-8 bytes.
#[derive(Default, Clone)]
struct Text {
    utf8: String,
    /// For each UTF-16 offset, the UTF-8 offset of the character it is in.
    utf8_offsets: Vec<usize>,
    /// For each UTF-8 offset that starts a character, its UTF-16 offset.
    utf16_offsets: HashMap<usize, i32>,
}
impl Text {
    fn new(utf16: &[u16]) -> Text {
        let utf8 = String::from_utf16_lossy(utf16);
        let mut utf8_offsets = Vec::with_capacity(utf16.len() + 1);
        let mut utf16_offsets = HashMap::new();
        for (utf8_offset, c) in utf8.char_indices() {
            utf16_offsets.insert(utf8_offset, utf8_offsets.len() as i32);
            utf8_offsets.resize(utf8_offsets.len() + c.len_utf16(), utf8_offset);
        }
        utf16_offsets.insert(utf8.len(), utf8_offsets.len() as i32);
        utf8_offsets.push(utf8.len());
        Text {
            utf8,
            utf8_offsets,
            utf16_offsets,
        }
    }
    fn utf16_len(&self) -> i32 {
        self.utf8_offsets.len() as i32 - 1
    }
}

#[derive(Clone)]
struct RegexHostObject {
    regex: Regex,
    text: Option<Text>,
    /// Where the next search starts, as a UTF-16 offset.
    position: i32,
    /// Start and end of each group of the current match, as UTF-16 offsets.
    groups: Option<Vec<Option<(i32, i32)>>>,
    /// How far `uregex_appendReplacement` has copied, as a UTF-16 offset.
    append_position: i32,
}

#[derive(Default)]
pub struct State {
    regexes: HashMap<URegularExpression, RegexHostObject>,
    error_names: HashMap<UErrorCode, ConstPtr<u8>>,
}
impl State {
    fn get(env: &mut Environment) -> &mut Self {
        &mut env.libc_state.icu
    }
}

fn failed(env: &mut Environment, status: MutPtr<UErrorCode>) -> bool {
    env.mem.read(status) > 0
}

fn read_utf16(env: &mut Environment, text: ConstPtr<UChar>, length: i32) -> Vec<u16> {
    let length = if length < 0 {
        u_strlen(env, text) as GuestUSize
    } else {
        length as GuestUSize
    };
    (0..length).map(|i| env.mem.read(text + i)).collect()
}

fn u_strlen(env: &mut Environment, string: ConstPtr<UChar>) -> i32 {
    let mut length = 0;
    while env.mem.read(string + length) != 0 {
        length += 1;
    }
    length as i32
}

fn u_errorName(env: &mut Environment, code: UErrorCode) -> ConstPtr<u8> {
    if let Some(&name) = State::get(env).error_names.get(&code) {
        return name;
    }
    let name = ERROR_NAMES
        .iter()
        .find(|&&(known_code, _)| known_code == code)
        .map_or("[BOGUS UErrorCode]", |&(_, name)| name);
    let name = env.mem.alloc_and_write_cstr(name.as_bytes()).cast_const();
    State::get(env).error_names.insert(code, name);
    name
}

fn uregex_open(
    env: &mut Environment,
    pattern: ConstPtr<UChar>,
    pattern_length: i32,
    flags: u32,
    _parse_error: MutVoidPtr,
    status: MutPtr<UErrorCode>,
) -> URegularExpression {
    if failed(env, status) {
        return MutVoidPtr::null();
    }
    let pattern = String::from_utf16_lossy(&read_utf16(env, pattern, pattern_length));
    let regex = RegexBuilder::new(&pattern)
        .case_insensitive(flags & UREGEX_CASE_INSENSITIVE != 0)
        .ignore_whitespace(flags & UREGEX_COMMENTS != 0)
        .multi_line(flags & UREGEX_MULTILINE != 0)
        .dot_matches_new_line(flags & UREGEX_DOTALL != 0)
        .build();
    let regex = match regex {
        Ok(regex) => regex,
        Err(error) => {
            log!(
                "uregex_open: pattern {:?} is not supported: {}",
                pattern,
                error
            );
            env.mem.write(status, U_REGEX_RULE_SYNTAX);
            return MutVoidPtr::null();
        }
    };
    let handle = env.mem.alloc(1);
    State::get(env).regexes.insert(
        handle,
        RegexHostObject {
            regex,
            text: None,
            position: 0,
            groups: None,
            append_position: 0,
        },
    );
    handle
}

fn uregex_clone(
    env: &mut Environment,
    regex: URegularExpression,
    status: MutPtr<UErrorCode>,
) -> URegularExpression {
    if failed(env, status) {
        return MutVoidPtr::null();
    }
    let Some(host_object) = State::get(env).regexes.get(&regex).cloned() else {
        env.mem.write(status, U_ILLEGAL_ARGUMENT_ERROR);
        return MutVoidPtr::null();
    };
    let handle = env.mem.alloc(1);
    State::get(env).regexes.insert(handle, host_object);
    handle
}

fn uregex_close(env: &mut Environment, regex: URegularExpression) {
    if State::get(env).regexes.remove(&regex).is_some() {
        env.mem.free(regex);
    }
}

fn uregex_setText(
    env: &mut Environment,
    regex: URegularExpression,
    text: ConstPtr<UChar>,
    text_length: i32,
    status: MutPtr<UErrorCode>,
) {
    if failed(env, status) {
        return;
    }
    let text = Text::new(&read_utf16(env, text, text_length));
    let host_object = State::get(env).regexes.get_mut(&regex).unwrap();
    host_object.text = Some(text);
    host_object.position = 0;
    host_object.groups = None;
    host_object.append_position = 0;
}

fn uregex_reset(
    env: &mut Environment,
    regex: URegularExpression,
    index: i32,
    status: MutPtr<UErrorCode>,
) {
    if failed(env, status) {
        return;
    }
    let host_object = State::get(env).regexes.get_mut(&regex).unwrap();
    let length = host_object.text.as_ref().map_or(0, Text::utf16_len);
    if index < 0 || index > length {
        env.mem.write(status, U_INDEX_OUTOFBOUNDS_ERROR);
        return;
    }
    host_object.position = index;
    host_object.groups = None;
    host_object.append_position = 0;
}

fn find_from_position(host_object: &mut RegexHostObject) -> bool {
    let Some(text) = &host_object.text else {
        return false;
    };
    if host_object.position > text.utf16_len() {
        host_object.groups = None;
        return false;
    }
    let start = text.utf8_offsets[host_object.position as usize];
    let Some(captures) = host_object.regex.captures_at(&text.utf8, start) else {
        host_object.groups = None;
        return false;
    };
    let groups: Vec<Option<(i32, i32)>> = captures
        .iter()
        .map(|group| {
            group.map(|group| {
                (
                    text.utf16_offsets[&group.start()],
                    text.utf16_offsets[&group.end()],
                )
            })
        })
        .collect();
    let (match_start, match_end) = groups[0].unwrap();
    host_object.position = if match_end == match_start {
        // An empty match must not be found again.
        match_end + 1
    } else {
        match_end
    };
    host_object.groups = Some(groups);
    true
}

fn uregex_find(
    env: &mut Environment,
    regex: URegularExpression,
    start_index: i32,
    status: MutPtr<UErrorCode>,
) -> UBool {
    if failed(env, status) {
        return false;
    }
    let host_object = State::get(env).regexes.get_mut(&regex).unwrap();
    if start_index >= 0 {
        let length = host_object.text.as_ref().map_or(0, Text::utf16_len);
        if start_index > length {
            env.mem.write(status, U_INDEX_OUTOFBOUNDS_ERROR);
            return false;
        }
        host_object.position = start_index;
        host_object.append_position = 0;
    }
    find_from_position(host_object)
}

fn uregex_findNext(
    env: &mut Environment,
    regex: URegularExpression,
    status: MutPtr<UErrorCode>,
) -> UBool {
    if failed(env, status) {
        return false;
    }
    find_from_position(State::get(env).regexes.get_mut(&regex).unwrap())
}

fn uregex_groupCount(
    env: &mut Environment,
    regex: URegularExpression,
    status: MutPtr<UErrorCode>,
) -> i32 {
    if failed(env, status) {
        return 0;
    }
    let host_object = &State::get(env).regexes[&regex];
    host_object.regex.captures_len() as i32 - 1
}

fn group_bounds(
    env: &mut Environment,
    regex: URegularExpression,
    group: i32,
    status: MutPtr<UErrorCode>,
) -> Option<(i32, i32)> {
    if failed(env, status) {
        return None;
    }
    let host_object = &State::get(env).regexes[&regex];
    let Some(groups) = &host_object.groups else {
        env.mem.write(status, U_REGEX_INVALID_STATE);
        return None;
    };
    let Some(&bounds) = usize::try_from(group).ok().and_then(|i| groups.get(i)) else {
        env.mem.write(status, U_INDEX_OUTOFBOUNDS_ERROR);
        return None;
    };
    bounds
}

fn uregex_start(
    env: &mut Environment,
    regex: URegularExpression,
    group: i32,
    status: MutPtr<UErrorCode>,
) -> i32 {
    group_bounds(env, regex, group, status).map_or(-1, |(start, _)| start)
}

fn uregex_end(
    env: &mut Environment,
    regex: URegularExpression,
    group: i32,
    status: MutPtr<UErrorCode>,
) -> i32 {
    group_bounds(env, regex, group, status).map_or(-1, |(_, end)| end)
}

/// Copies `text` to the caller's buffer as far as it fits and advances the
/// buffer pointer and remaining capacity, as `uregex_appendReplacement` and
/// `uregex_appendTail` do.
fn append(
    env: &mut Environment,
    text: &[u16],
    dest: MutPtr<MutPtr<UChar>>,
    dest_capacity: MutPtr<i32>,
    status: MutPtr<UErrorCode>,
) -> i32 {
    let buffer = env.mem.read(dest);
    let capacity = env.mem.read(dest_capacity).max(0) as usize;
    let fitting = text.len().min(capacity);
    for (i, &unit) in text[..fitting].iter().enumerate() {
        env.mem.write(buffer + i as GuestUSize, unit);
    }
    env.mem.write(dest, buffer + fitting as GuestUSize);
    env.mem.write(dest_capacity, (capacity - fitting) as i32);
    if fitting < text.len() {
        env.mem.write(status, U_BUFFER_OVERFLOW_ERROR);
    }
    text.len() as i32
}

/// Expands `$n` group references and backslash escapes in a replacement.
fn expand_replacement(
    replacement: &[u16],
    text: &[u16],
    groups: &[Option<(i32, i32)>],
) -> Vec<u16> {
    let mut expanded = Vec::new();
    let mut units = replacement.iter().copied().peekable();
    while let Some(unit) = units.next() {
        if unit == u16::from(b'\\') {
            if let Some(escaped) = units.next() {
                expanded.push(escaped);
            }
        } else if unit == u16::from(b'$') {
            let mut group = None;
            while let Some(digit) = units
                .peek()
                .and_then(|&u| char::from_u32(u.into())?.to_digit(10))
            {
                let candidate = group.unwrap_or(0) * 10 + digit as usize;
                if candidate >= groups.len() && group.is_some() {
                    break;
                }
                group = Some(candidate);
                units.next();
            }
            match group.and_then(|group| groups.get(group).copied().flatten()) {
                Some((start, end)) => {
                    expanded.extend_from_slice(&text[start as usize..end as usize])
                }
                None if group.is_none() => expanded.push(unit),
                None => {}
            }
        } else {
            expanded.push(unit);
        }
    }
    expanded
}

fn uregex_appendReplacement(
    env: &mut Environment,
    regex: URegularExpression,
    replacement: ConstPtr<UChar>,
    replacement_length: i32,
    dest: MutPtr<MutPtr<UChar>>,
    dest_capacity: MutPtr<i32>,
    status: MutPtr<UErrorCode>,
) -> i32 {
    if failed(env, status) {
        return 0;
    }
    let replacement = read_utf16(env, replacement, replacement_length);
    let host_object = State::get(env).regexes.get_mut(&regex).unwrap();
    let (Some(text), Some(groups)) = (&host_object.text, &host_object.groups) else {
        env.mem.write(status, U_REGEX_INVALID_STATE);
        return 0;
    };
    let utf16: Vec<u16> = text.utf8.encode_utf16().collect();
    let (match_start, match_end) = groups[0].unwrap();
    let mut appended = utf16[host_object.append_position as usize..match_start as usize].to_vec();
    appended.extend(expand_replacement(&replacement, &utf16, groups));
    host_object.append_position = match_end;
    append(env, &appended, dest, dest_capacity, status)
}

fn uregex_appendTail(
    env: &mut Environment,
    regex: URegularExpression,
    dest: MutPtr<MutPtr<UChar>>,
    dest_capacity: MutPtr<i32>,
    status: MutPtr<UErrorCode>,
) -> i32 {
    // Unlike the other functions, this one also runs after a buffer overflow,
    // so that the caller learns the full length.
    let previous_status = env.mem.read(status);
    if previous_status > 0 && previous_status != U_BUFFER_OVERFLOW_ERROR {
        return 0;
    }
    let host_object = &State::get(env).regexes[&regex];
    let Some(text) = &host_object.text else {
        env.mem.write(status, U_REGEX_INVALID_STATE);
        return 0;
    };
    let utf16: Vec<u16> = text.utf8.encode_utf16().collect();
    let tail = utf16[host_object.append_position as usize..].to_vec();
    append(env, &tail, dest, dest_capacity, status)
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(u_strlen(_)),
    export_c_func!(u_errorName(_)),
    export_c_func!(uregex_open(_, _, _, _, _)),
    export_c_func!(uregex_clone(_, _)),
    export_c_func!(uregex_close(_)),
    export_c_func!(uregex_setText(_, _, _, _)),
    export_c_func!(uregex_reset(_, _, _)),
    export_c_func!(uregex_find(_, _, _)),
    export_c_func!(uregex_findNext(_, _)),
    export_c_func!(uregex_groupCount(_, _)),
    export_c_func!(uregex_start(_, _, _)),
    export_c_func!(uregex_end(_, _, _)),
    export_c_func!(uregex_appendReplacement(_, _, _, _, _, _)),
    export_c_func!(uregex_appendTail(_, _, _, _)),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn utf16(string: &str) -> Vec<u16> {
        string.encode_utf16().collect()
    }

    #[test]
    fn test_text_offsets() {
        let text = Text::new(&utf16("aé😀b"));
        assert_eq!(text.utf16_len(), 5);
        assert_eq!(text.utf8_offsets, [0, 1, 3, 3, 7, 8]);
        assert_eq!(text.utf16_offsets[&7], 4);
    }

    #[test]
    fn test_find_and_replace() {
        let mut host_object = RegexHostObject {
            regex: Regex::new(r"(\d+)-(\d+)").unwrap(),
            text: Some(Text::new(&utf16("é 10-20, 3-4"))),
            position: 0,
            groups: None,
            append_position: 0,
        };
        assert!(find_from_position(&mut host_object));
        assert_eq!(
            host_object.groups.clone().unwrap(),
            [Some((2, 7)), Some((2, 4)), Some((5, 7))]
        );
        assert!(find_from_position(&mut host_object));
        assert_eq!(host_object.groups.clone().unwrap()[0], Some((9, 12)));
        assert!(!find_from_position(&mut host_object));

        let text = utf16("é 10-20");
        let groups = [Some((2, 7)), Some((2, 4)), Some((5, 7))];
        assert_eq!(
            expand_replacement(&utf16(r"$2 to $1 \$ $"), &text, &groups),
            utf16("20 to 10 $ $")
        );
    }
}
