/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `GKAchievement`. Achievements are reported to the score server.

use crate::mem::MutVoidPtr;
use crate::objc::{
    id, msg, msg_class, nil, objc_classes, release, ClassExports, HostObject, NSZonePtr,
};

#[derive(Default)]
struct GKAchievementHostObject {
    /// `NSString*`, retained.
    identifier: id,
    percent_complete: f64,
    shows_completion_banner: bool,
}
impl HostObject for GKAchievementHostObject {}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation GKAchievement: NSObject

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = Box::<GKAchievementHostObject>::default();
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

+ (())loadAchievementsWithCompletionHandler:(MutVoidPtr)handler {
    let achievements: id = msg_class![env; NSArray array];
    super::defer(env, handler, vec![achievements, nil]);
}

+ (())resetAchievementsWithCompletionHandler:(MutVoidPtr)handler {
    super::defer(env, handler, vec![nil]);
}

- (id)initWithIdentifier:(id)identifier {
    () = msg![env; this setIdentifier:identifier];
    this
}

- (())dealloc {
    let identifier = env.objc.borrow::<GKAchievementHostObject>(this).identifier;
    release(env, identifier);
    env.objc.dealloc_object(this, &mut env.mem)
}

- (id)identifier {
    env.objc.borrow::<GKAchievementHostObject>(this).identifier
}
- (())setIdentifier:(id)identifier {
    let identifier: id = msg![env; identifier copy];
    let old = std::mem::replace(
        &mut env.objc.borrow_mut::<GKAchievementHostObject>(this).identifier,
        identifier,
    );
    release(env, old);
}

- (f64)percentComplete {
    env.objc.borrow::<GKAchievementHostObject>(this).percent_complete
}
- (())setPercentComplete:(f64)percent {
    env.objc.borrow_mut::<GKAchievementHostObject>(this).percent_complete = percent;
}
- (bool)isCompleted {
    env.objc.borrow::<GKAchievementHostObject>(this).percent_complete >= 100.0
}
- (bool)isHidden {
    false
}
- (id)lastReportedDate {
    nil
}

- (bool)showsCompletionBanner {
    env.objc.borrow::<GKAchievementHostObject>(this).shows_completion_banner
}
- (())setShowsCompletionBanner:(bool)shows {
    env.objc.borrow_mut::<GKAchievementHostObject>(this).shows_completion_banner = shows;
}

- (())reportAchievementWithCompletionHandler:(MutVoidPtr)handler {
    let &GKAchievementHostObject {
        identifier,
        percent_complete,
        ..
    } = env.objc.borrow(this);
    match super::string_or_none(env, identifier) {
        Some(identifier) => super::report_achievement(env, identifier, percent_complete, handler),
        None => {
            let error = super::make_error(env, super::GKErrorCommunicationsFailure);
            super::defer(env, handler, vec![error]);
        }
    }
}

@end

};
