/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `NSNumberFormatter`.

use super::{ns_string, NSInteger, NSUInteger};
use crate::objc::{
    autorelease, id, msg, msg_class, nil, objc_classes, todo_objc_setter, ClassExports, HostObject,
    NSZonePtr,
};

type NSNumberFormatterStyle = NSUInteger;
const NSNumberFormatterNoStyle: NSNumberFormatterStyle = 0;
const NSNumberFormatterDecimalStyle: NSNumberFormatterStyle = 1;
const NSNumberFormatterCurrencyStyle: NSNumberFormatterStyle = 2;
const NSNumberFormatterPercentStyle: NSNumberFormatterStyle = 3;

#[derive(Default)]
struct NSNumberFormatterHostObject {
    style: NSNumberFormatterStyle,
    maximum_fraction_digits: Option<usize>,
}
impl HostObject for NSNumberFormatterHostObject {}

fn group_digits(digits: &str) -> String {
    let mut grouped = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i != 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

fn format_number(
    value: f64,
    style: NSNumberFormatterStyle,
    maximum_fraction_digits: Option<usize>,
) -> String {
    let (value, default_fraction_digits, prefix, suffix) = match style {
        NSNumberFormatterNoStyle => (value, 0, "", ""),
        NSNumberFormatterCurrencyStyle => (value, 2, "$", ""),
        NSNumberFormatterPercentStyle => (value * 100.0, 0, "", "%"),
        NSNumberFormatterDecimalStyle => (value, 3, "", ""),
        _ => {
            log!(
                "TODO: NSNumberFormatterStyle {}, using the decimal style",
                style
            );
            (value, 3, "", "")
        }
    };
    let fraction_digits = maximum_fraction_digits.unwrap_or(default_fraction_digits);
    let formatted = format!("{:.*}", fraction_digits, value.abs());
    let (integer, fraction) = formatted.split_once('.').unwrap_or((&formatted, ""));
    let fraction = if style == NSNumberFormatterCurrencyStyle {
        fraction
    } else {
        fraction.trim_end_matches('0')
    };
    let integer = if style == NSNumberFormatterNoStyle {
        integer.to_string()
    } else {
        group_digits(integer)
    };
    let is_zero = integer.chars().chain(fraction.chars()).all(|c| c == '0');
    let sign = if value < 0.0 && !is_zero { "-" } else { "" };
    let separator = if fraction.is_empty() { "" } else { "." };
    format!("{sign}{prefix}{integer}{separator}{fraction}{suffix}")
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation NSNumberFormatter: NSObject

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = Box::<NSNumberFormatterHostObject>::default();
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

- (NSNumberFormatterStyle)numberStyle {
    env.objc.borrow::<NSNumberFormatterHostObject>(this).style
}
- (())setNumberStyle:(NSNumberFormatterStyle)style {
    env.objc.borrow_mut::<NSNumberFormatterHostObject>(this).style = style;
}

- (())setMaximumFractionDigits:(NSUInteger)digits {
    env.objc.borrow_mut::<NSNumberFormatterHostObject>(this).maximum_fraction_digits =
        Some(digits as usize);
}

- (())setFormatterBehavior:(NSInteger)behavior {
    todo_objc_setter!(this, behavior);
}

- (())setLocale:(id)locale { // NSLocale *
    todo_objc_setter!(this, locale);
}

- (id)stringFromNumber:(id)number { // NSNumber *
    if number == nil {
        return nil;
    }
    let &NSNumberFormatterHostObject { style, maximum_fraction_digits } = env.objc.borrow(this);
    let value: f64 = msg![env; number doubleValue];
    let string = format_number(value, style, maximum_fraction_digits);
    let string = ns_string::from_rust_string(env, string);
    autorelease(env, string)
}

- (id)numberFromString:(id)string { // NSString *
    if string == nil {
        return nil;
    }
    let string = ns_string::to_rust_string(env, string);
    let string: String = string
        .trim()
        .chars()
        .filter(|&c| c != ',' && c != '$')
        .collect();
    let (string, scale) = match string.strip_suffix('%') {
        Some(percentage) => (percentage, 0.01),
        None => (string.as_str(), 1.0),
    };
    match string.parse::<f64>() {
        Ok(value) => msg_class![env; NSNumber numberWithDouble:(value * scale)],
        Err(_) => nil,
    }
}

@end

};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_number() {
        let decimal = NSNumberFormatterDecimalStyle;
        assert_eq!(format_number(0.0, decimal, None), "0");
        assert_eq!(format_number(999.0, decimal, None), "999");
        assert_eq!(format_number(1000.0, decimal, None), "1,000");
        assert_eq!(format_number(-1234567.5, decimal, None), "-1,234,567.5");
        assert_eq!(format_number(1.23456, decimal, None), "1.235");
        assert_eq!(format_number(-0.0001, decimal, None), "0");
        assert_eq!(
            format_number(1234.5, NSNumberFormatterNoStyle, None),
            "1234"
        );
        assert_eq!(
            format_number(1234.5, NSNumberFormatterCurrencyStyle, None),
            "$1,234.50"
        );
        assert_eq!(
            format_number(0.25, NSNumberFormatterPercentStyle, None),
            "25%"
        );
        assert_eq!(format_number(1.5, decimal, Some(0)), "2");
    }
}
