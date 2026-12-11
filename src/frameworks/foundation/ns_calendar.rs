/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `NSCalendar` and `NSDateComponents`.

use super::{NSInteger, NSTimeInterval, NSUInteger};
use crate::frameworks::core_foundation::time::SECS_FROM_UNIX_TO_APPLE_EPOCHS;
use crate::libc::time::{calendar_date_to_timestamp, timestamp_to_calendar_date, tm};
use crate::objc::{
    autorelease, id, msg, msg_class, objc_classes, todo_objc_setter, ClassExports, HostObject,
    NSZonePtr,
};

const NSUndefinedDateComponent: NSInteger = NSInteger::MAX;

type NSCalendarUnit = NSUInteger;
const NSYearCalendarUnit: NSCalendarUnit = 1 << 2;
const NSMonthCalendarUnit: NSCalendarUnit = 1 << 3;
const NSDayCalendarUnit: NSCalendarUnit = 1 << 4;
const NSHourCalendarUnit: NSCalendarUnit = 1 << 5;
const NSMinuteCalendarUnit: NSCalendarUnit = 1 << 6;
const NSSecondCalendarUnit: NSCalendarUnit = 1 << 7;
const NSWeekdayCalendarUnit: NSCalendarUnit = 1 << 9;

#[derive(Copy, Clone)]
struct NSDateComponentsHostObject {
    year: NSInteger,
    month: NSInteger,
    day: NSInteger,
    hour: NSInteger,
    minute: NSInteger,
    second: NSInteger,
    weekday: NSInteger,
}
impl HostObject for NSDateComponentsHostObject {}
impl Default for NSDateComponentsHostObject {
    fn default() -> Self {
        NSDateComponentsHostObject {
            year: NSUndefinedDateComponent,
            month: NSUndefinedDateComponent,
            day: NSUndefinedDateComponent,
            hour: NSUndefinedDateComponent,
            minute: NSUndefinedDateComponent,
            second: NSUndefinedDateComponent,
            weekday: NSUndefinedDateComponent,
        }
    }
}

fn component_or(value: NSInteger, default: NSInteger) -> NSInteger {
    if value == NSUndefinedDateComponent {
        default
    } else {
        value
    }
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation NSCalendar: NSObject

+ (id)currentCalendar {
    let new: id = msg![env; this new];
    autorelease(env, new)
}
+ (id)autoupdatingCurrentCalendar {
    msg![env; this currentCalendar]
}

- (id)initWithCalendarIdentifier:(id)_identifier { // NSString *
    this
}

- (())setTimeZone:(id)time_zone { // NSTimeZone *
    todo_objc_setter!(this, time_zone);
}

- (id)dateFromComponents:(id)components { // NSDateComponents *
    let components = *env.objc.borrow::<NSDateComponentsHostObject>(components);
    let months = component_or(components.year, 1) * 12 + component_or(components.month, 1) - 1;
    let month_start = tm::from(
        months.div_euclid(12).try_into().unwrap(),
        (months.rem_euclid(12) + 1).try_into().unwrap(),
        1,
        0,
        0,
        0,
    );
    let timestamp = i64::from(calendar_date_to_timestamp(month_start))
        + i64::from(component_or(components.day, 1) - 1) * 86400
        + i64::from(component_or(components.hour, 0)) * 3600
        + i64::from(component_or(components.minute, 0)) * 60
        + i64::from(component_or(components.second, 0));
    let time_interval = (timestamp - SECS_FROM_UNIX_TO_APPLE_EPOCHS as i64) as NSTimeInterval;
    msg_class![env; NSDate dateWithTimeIntervalSinceReferenceDate:time_interval]
}

- (id)dateByAddingComponents:(id)components // NSDateComponents *
                      toDate:(id)date // NSDate *
                     options:(NSUInteger)_options {
    let add = *env.objc.borrow::<NSDateComponentsHostObject>(components);
    let time_interval: NSTimeInterval = msg![env; date timeIntervalSince1970];
    let whole_seconds = time_interval.floor();
    let fraction = time_interval - whole_seconds;
    let tm = timestamp_to_calendar_date(whole_seconds as _);

    let months = NSInteger::from(tm.tm_year + 1900) * 12
        + NSInteger::from(tm.tm_mon)
        + component_or(add.year, 0) * 12
        + component_or(add.month, 0);
    let month_start = |months: NSInteger| {
        i64::from(calendar_date_to_timestamp(tm::from(
            months.div_euclid(12).try_into().unwrap(),
            (months.rem_euclid(12) + 1).try_into().unwrap(),
            1,
            0,
            0,
            0,
        )))
    };
    let start = month_start(months);
    let days_in_month = (month_start(months + 1) - start) / 86400;
    let day = i64::from(tm.tm_mday).min(days_in_month);

    let timestamp = start
        + (day - 1 + i64::from(component_or(add.day, 0))) * 86400
        + i64::from(tm.tm_hour + component_or(add.hour, 0)) * 3600
        + i64::from(tm.tm_min + component_or(add.minute, 0)) * 60
        + i64::from(tm.tm_sec + component_or(add.second, 0));
    let time_interval = timestamp as NSTimeInterval + fraction;
    msg_class![env; NSDate dateWithTimeIntervalSince1970:time_interval]
}

- (id)components:(NSCalendarUnit)units
        fromDate:(id)date { // NSDate *
    let time_interval: NSTimeInterval = msg![env; date timeIntervalSince1970];
    let tm = timestamp_to_calendar_date(time_interval.floor() as _);
    let mut host_object = NSDateComponentsHostObject::default();
    if units & NSYearCalendarUnit != 0 {
        host_object.year = tm.tm_year + 1900;
    }
    if units & NSMonthCalendarUnit != 0 {
        host_object.month = tm.tm_mon + 1;
    }
    if units & NSDayCalendarUnit != 0 {
        host_object.day = tm.tm_mday;
    }
    if units & NSHourCalendarUnit != 0 {
        host_object.hour = tm.tm_hour;
    }
    if units & NSMinuteCalendarUnit != 0 {
        host_object.minute = tm.tm_min;
    }
    if units & NSSecondCalendarUnit != 0 {
        host_object.second = tm.tm_sec;
    }
    if units & NSWeekdayCalendarUnit != 0 {
        host_object.weekday = tm.tm_wday + 1;
    }
    let components: id = msg_class![env; NSDateComponents new];
    *env.objc.borrow_mut(components) = host_object;
    autorelease(env, components)
}

@end

@implementation NSDateComponents: NSObject

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = Box::<NSDateComponentsHostObject>::default();
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

- (NSInteger)year {
    env.objc.borrow::<NSDateComponentsHostObject>(this).year
}
- (())setYear:(NSInteger)year {
    env.objc.borrow_mut::<NSDateComponentsHostObject>(this).year = year;
}
- (NSInteger)month {
    env.objc.borrow::<NSDateComponentsHostObject>(this).month
}
- (())setMonth:(NSInteger)month {
    env.objc.borrow_mut::<NSDateComponentsHostObject>(this).month = month;
}
- (NSInteger)day {
    env.objc.borrow::<NSDateComponentsHostObject>(this).day
}
- (())setDay:(NSInteger)day {
    env.objc.borrow_mut::<NSDateComponentsHostObject>(this).day = day;
}
- (NSInteger)hour {
    env.objc.borrow::<NSDateComponentsHostObject>(this).hour
}
- (())setHour:(NSInteger)hour {
    env.objc.borrow_mut::<NSDateComponentsHostObject>(this).hour = hour;
}
- (NSInteger)minute {
    env.objc.borrow::<NSDateComponentsHostObject>(this).minute
}
- (())setMinute:(NSInteger)minute {
    env.objc.borrow_mut::<NSDateComponentsHostObject>(this).minute = minute;
}
- (NSInteger)second {
    env.objc.borrow::<NSDateComponentsHostObject>(this).second
}
- (())setSecond:(NSInteger)second {
    env.objc.borrow_mut::<NSDateComponentsHostObject>(this).second = second;
}
- (NSInteger)weekday {
    env.objc.borrow::<NSDateComponentsHostObject>(this).weekday
}
- (())setWeekday:(NSInteger)weekday {
    env.objc.borrow_mut::<NSDateComponentsHostObject>(this).weekday = weekday;
}

@end

};
