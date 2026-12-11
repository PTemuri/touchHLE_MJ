/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `GKScore`.

use super::score_service::Entry;
use crate::frameworks::foundation::{NSInteger, NSTimeInterval};
use crate::mem::MutVoidPtr;
use crate::objc::{
    autorelease, id, msg, msg_class, nil, objc_classes, release, retain, ClassExports, HostObject,
    NSZonePtr,
};
use crate::Environment;

pub(super) const DEFAULT_CATEGORY: &str = "default";

#[derive(Default)]
struct GKScoreHostObject {
    /// `NSString*`, retained.
    category: id,
    value: i64,
    context: u64,
    /// `NSString*`, retained.
    player_id: id,
    /// `NSDate*`, retained.
    date: id,
    rank: NSInteger,
}
impl HostObject for GKScoreHostObject {}

/// A score as the server listed it. The caller owns the result.
pub(super) fn new_score(env: &mut Environment, entry: &Entry, category: id) -> id {
    let score: id = msg_class![env; GKScore alloc];
    let player_id = super::new_string(env, &entry.player_id);
    let time: NSTimeInterval = entry.time;
    let date: id = msg_class![env; NSDate dateWithTimeIntervalSince1970:time];
    retain(env, date);
    retain(env, category);
    *env.objc.borrow_mut(score) = GKScoreHostObject {
        category,
        value: entry.value,
        context: entry.context,
        player_id,
        date,
        rank: entry.rank as NSInteger,
    };
    score
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation GKScore: NSObject

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = Box::<GKScoreHostObject>::default();
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

- (id)init {
    msg![env; this initWithCategory:nil]
}
// A score of the local player, to be reported.
- (id)initWithCategory:(id)category { // NSString*
    let category: id = msg![env; category copy];
    let player_id = match super::local_player_id(env) {
        Some(player_id) => super::new_string(env, &player_id),
        None => nil,
    };
    let date: id = msg_class![env; NSDate date];
    retain(env, date);
    *env.objc.borrow_mut(this) = GKScoreHostObject {
        category,
        player_id,
        date,
        ..Default::default()
    };
    this
}

- (())dealloc {
    let &GKScoreHostObject { category, player_id, date, .. } = env.objc.borrow(this);
    release(env, category);
    release(env, player_id);
    release(env, date);
    env.objc.dealloc_object(this, &mut env.mem)
}

- (id)category {
    env.objc.borrow::<GKScoreHostObject>(this).category
}
- (())setCategory:(id)category { // NSString*
    let category: id = msg![env; category copy];
    let host_object = env.objc.borrow_mut::<GKScoreHostObject>(this);
    let old_category = std::mem::replace(&mut host_object.category, category);
    release(env, old_category);
}
- (i64)value {
    env.objc.borrow::<GKScoreHostObject>(this).value
}
- (())setValue:(i64)value {
    env.objc.borrow_mut::<GKScoreHostObject>(this).value = value;
}
- (u64)context {
    env.objc.borrow::<GKScoreHostObject>(this).context
}
- (())setContext:(u64)context {
    env.objc.borrow_mut::<GKScoreHostObject>(this).context = context;
}
- (id)playerID {
    env.objc.borrow::<GKScoreHostObject>(this).player_id
}
- (id)date {
    env.objc.borrow::<GKScoreHostObject>(this).date
}
- (NSInteger)rank {
    env.objc.borrow::<GKScoreHostObject>(this).rank
}
- (id)formattedValue {
    let value = env.objc.borrow::<GKScoreHostObject>(this).value;
    let formatted = super::new_string(env, &value.to_string());
    autorelease(env, formatted)
}
- (())setShouldSetDefaultLeaderboard:(bool)_should {
}

// The handler is a block taking an NSError*.
- (())reportScoreWithCompletionHandler:(MutVoidPtr)handler {
    let &GKScoreHostObject { category, value, context, .. } = env.objc.borrow(this);
    let category = super::string_or_none(env, category)
        .unwrap_or(DEFAULT_CATEGORY.to_string());
    super::report_score(env, Some(category), value, context, handler);
}

@end

};
