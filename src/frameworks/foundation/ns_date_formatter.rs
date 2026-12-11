/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `NSDateFormatter`.
//!
//! Resources:
//! - Apple's [Introduction to Data Formatting Programming Guide For Cocoa](https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/DataFormatting/DataFormatting.html)
//! - [Unicode Technical Standard #35](https://unicode.org/reports/tr35/tr35-10.html#Date_Format_Patterns)

use crate::frameworks::core_foundation::time::{
    CFAbsoluteTimeGetGregorianDate, SECS_FROM_UNIX_TO_APPLE_EPOCHS,
};
use crate::frameworks::foundation::{ns_string, NSInteger, NSTimeInterval};
use crate::libc::time::{calendar_date_to_timestamp, tm};
use crate::objc::{
    autorelease, id, msg, msg_class, nil, objc_classes, todo_objc_setter, ClassExports, HostObject,
    NSZonePtr,
};

struct NSDateFormatterHostObject {
    date_format: Option<id>,
}
impl HostObject for NSDateFormatterHostObject {}

enum Token {
    Literal(char),
    Field(char, usize),
}

fn tokenize(format: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut chars = format.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\'' {
            if chars.peek() == Some(&'\'') {
                chars.next();
                tokens.push(Token::Literal('\''));
                continue;
            }
            while let Some(quoted) = chars.next() {
                if quoted != '\'' {
                    tokens.push(Token::Literal(quoted));
                } else if chars.peek() == Some(&'\'') {
                    chars.next();
                    tokens.push(Token::Literal('\''));
                } else {
                    break;
                }
            }
        } else if c.is_ascii_alphabetic() {
            let mut length = 1;
            while chars.peek() == Some(&c) {
                chars.next();
                length += 1;
            }
            tokens.push(Token::Field(c, length));
        } else {
            tokens.push(Token::Literal(c));
        }
    }
    tokens
}

fn parse_number(input: &mut &str, max_digits: usize) -> Option<i64> {
    let digits = input
        .bytes()
        .take(max_digits)
        .take_while(u8::is_ascii_digit)
        .count();
    if digits == 0 {
        return None;
    }
    let (number, rest) = input.split_at(digits);
    *input = rest;
    number.parse().ok()
}

fn parse_time_zone(input: &mut &str) -> Option<i64> {
    if let Some(rest) = input.strip_prefix('Z') {
        *input = rest;
        return Some(0);
    }
    if let Some(rest) = input.strip_prefix("GMT").or(input.strip_prefix("UTC")) {
        *input = rest;
        if !input.starts_with(['+', '-']) {
            return Some(0);
        }
    }
    let sign = match input.chars().next()? {
        '+' => 1,
        '-' => -1,
        _ => return None,
    };
    *input = &input[1..];
    let hours = parse_number(input, 2)?;
    if let Some(rest) = input.strip_prefix(':') {
        *input = rest;
    }
    let minutes = parse_number(input, 2).unwrap_or(0);
    Some(sign * (hours * 3600 + minutes * 60))
}

fn parse_date(format: &str, string: &str) -> Option<NSTimeInterval> {
    let mut input = string;
    let (mut year, mut month, mut day) = (2000, 1, 1);
    let (mut hour, mut minute, mut second) = (0, 0, 0);
    let mut fraction = 0.0;
    let mut time_zone_offset = 0;
    for token in tokenize(format) {
        match token {
            Token::Literal(c) => input = input.strip_prefix(c)?,
            Token::Field('y' | 'Y', length) => {
                year = if length == 2 {
                    let short_year = parse_number(&mut input, 2)?;
                    short_year + if short_year < 50 { 2000 } else { 1900 }
                } else {
                    parse_number(&mut input, usize::MAX)?
                }
            }
            Token::Field('M', 1 | 2) => month = parse_number(&mut input, 2)?,
            Token::Field('d', 1 | 2) => day = parse_number(&mut input, 2)?,
            Token::Field('H', 1 | 2) => hour = parse_number(&mut input, 2)?,
            Token::Field('m', 1 | 2) => minute = parse_number(&mut input, 2)?,
            Token::Field('s', 1 | 2) => second = parse_number(&mut input, 2)?,
            Token::Field('S', length) => {
                let digits = input.bytes().take_while(u8::is_ascii_digit).count();
                let value = parse_number(&mut input, length.max(digits))?;
                fraction = value as f64 / 10f64.powi(digits as i32);
            }
            Token::Field('Z' | 'z', _) => time_zone_offset = parse_time_zone(&mut input)?,
            Token::Field(pattern, length) => {
                log!(
                    "TODO: date format pattern {:?} of length {} in {:?}",
                    pattern,
                    length,
                    format
                );
                return None;
            }
        }
    }
    if !input.is_empty() {
        return None;
    }
    let tm = tm::from(
        year.try_into().ok()?,
        month.try_into().ok()?,
        day.try_into().ok()?,
        hour.try_into().ok()?,
        minute.try_into().ok()?,
        second.try_into().ok()?,
    );
    let timestamp = i64::from(calendar_date_to_timestamp(tm)) - time_zone_offset;
    Some((timestamp - SECS_FROM_UNIX_TO_APPLE_EPOCHS as i64) as f64 + fraction)
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation NSDateFormatter: NSObject

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = Box::new(NSDateFormatterHostObject {
        date_format: None,
    });
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

- (())setDateFormat:(id)format { // NSString *
    let date_format: id = msg![env; format copy];
    env.objc.borrow_mut::<NSDateFormatterHostObject>(this).date_format = Some(date_format);
}

- (())setTimeZone:(id)time_zone {
    todo_objc_setter!(this, time_zone);
}

- (())setLocale:(id)locale {
    todo_objc_setter!(this, locale);
}

- (())setFormatterBehavior:(NSInteger)behavior {
    todo_objc_setter!(this, behavior);
}

- (id)stringFromDate:(id)date {
    let &NSDateFormatterHostObject {
        date_format
    } = env.objc.borrow(this);
    let format = ns_string::to_rust_string(env, date_format.unwrap());

    let ti: NSTimeInterval = msg![env; date timeIntervalSinceReferenceDate];
    let greg_date = CFAbsoluteTimeGetGregorianDate(env, ti, nil);

    let mut res = String::new();
    for token in tokenize(&format) {
        let (value, length): (i64, usize) = match token {
            Token::Literal(c) => {
                res.push(c);
                continue;
            }
            Token::Field('y' | 'Y', 2) => (i64::from(greg_date.year) % 100, 2),
            Token::Field('y' | 'Y', length) => (greg_date.year.into(), length),
            Token::Field('M', length @ (1 | 2)) => (greg_date.month.into(), length),
            Token::Field('d', length @ (1 | 2)) => (greg_date.day.into(), length),
            Token::Field('H', length @ (1 | 2)) => (greg_date.hours.into(), length),
            Token::Field('m', length @ (1 | 2)) => (greg_date.minutes.into(), length),
            Token::Field('s', length @ (1 | 2)) => (greg_date.seconds as i64, length),
            Token::Field('S', length) => {
                let fraction = greg_date.seconds - greg_date.seconds.floor();
                ((fraction * 10f64.powi(length as i32)) as i64, length)
            }
            Token::Field('h', length @ (1 | 2)) => {
                let hours = i64::from(greg_date.hours) % 12;
                (if hours == 0 { 12 } else { hours }, length)
            }
            Token::Field('a', _) => {
                res.push_str(if greg_date.hours < 12 { "AM" } else { "PM" });
                continue;
            }
            Token::Field('E', length) => {
                const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
                // The reference date, 1 January 2001, was a Monday.
                let day = DAYS[(ti / 86400.0).floor().rem_euclid(7.0) as usize];
                res.push_str(if length >= 4 { day } else { &day[..3] });
                continue;
            }
            Token::Field('M', length @ 3..) => {
                const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
                let month = MONTHS[(greg_date.month - 1) as usize];
                res.push_str(if length >= 4 { month } else { &month[..3] });
                continue;
            }
            // Dates are formatted in UTC.
            Token::Field('Z', _) => {
                res.push_str("+0000");
                continue;
            }
            Token::Field(pattern, _) => {
                unimplemented!("date string contains unsubstituted format pattern: {pattern}")
            }
        };
        res.push_str(&format!("{value:0length$}"));
    }
    log_dbg!("stringFromDate: {:?} => {:?}", format, res);

    let res = ns_string::from_rust_string(env, res);
    autorelease(env, res)
}

- (id)dateFromString:(id)string { // NSString *
    let &NSDateFormatterHostObject {
        date_format
    } = env.objc.borrow(this);
    if string == nil {
        return nil;
    }
    let format = ns_string::to_rust_string(env, date_format.unwrap());
    let string = ns_string::to_rust_string(env, string);
    match parse_date(&format, &string) {
        Some(time_interval) => {
            msg_class![env; NSDate dateWithTimeIntervalSinceReferenceDate:time_interval]
        }
        None => nil,
    }
}

@end

};

#[cfg(test)]
mod tests {
    use super::parse_date;

    #[test]
    fn test_parse_date() {
        assert_eq!(
            parse_date("yyyy-MM-dd'T'HH:mm:ss'Z'", "2011-03-11T21:57:35Z"),
            Some(321573455.0)
        );
        assert_eq!(
            parse_date("yyyy-MM-dd HH:mm:ss Z", "2001-01-01 01:00:00 +0100"),
            Some(0.0)
        );
        assert_eq!(parse_date("dd/MM/yy", "02/01/01"), Some(86400.0));
        assert_eq!(parse_date("yyyy-MM-dd", "2011-03"), None);
        assert_eq!(parse_date("yyyy-MM-dd", "2011-03-11 "), None);
    }
}
