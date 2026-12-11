/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `GKLeaderboard`.

use super::gk_score::{new_score, DEFAULT_CATEGORY};
use super::score_service::{Entry, Request, Scope};
use super::Pending;
use crate::frameworks::foundation::{ns_array, NSInteger, NSRange, NSUInteger};
use crate::libc::blocks;
use crate::mem::MutVoidPtr;
use crate::objc::{
    id, msg, nil, objc_classes, release, retain, ClassExports, HostObject, NSZonePtr,
};
use crate::Environment;

pub(super) type GKLeaderboardTimeScope = NSInteger;
pub(super) const GKLeaderboardTimeScopeToday: GKLeaderboardTimeScope = 0;
pub(super) const GKLeaderboardTimeScopeWeek: GKLeaderboardTimeScope = 1;
pub(super) const GKLeaderboardTimeScopeAllTime: GKLeaderboardTimeScope = 2;

type GKLeaderboardPlayerScope = NSInteger;

pub(super) const MAX_SCORES: NSUInteger = 100;

struct GKLeaderboardHostObject {
    /// `NSString*`, retained.
    category: id,
    time_scope: GKLeaderboardTimeScope,
    /// Every player on the score server counts as a friend, so this changes
    /// nothing.
    player_scope: GKLeaderboardPlayerScope,
    /// Ranks to load. The first rank is 1.
    range: NSRange,
    /// `NSArray*` of `GKScore*`, retained.
    scores: id,
    /// `GKScore*`, retained.
    local_player_score: id,
    loading: bool,
}
impl HostObject for GKLeaderboardHostObject {}
impl Default for GKLeaderboardHostObject {
    fn default() -> Self {
        GKLeaderboardHostObject {
            category: nil,
            time_scope: GKLeaderboardTimeScopeAllTime,
            player_scope: 0,
            range: NSRange {
                location: 1,
                length: 25,
            },
            scores: nil,
            local_player_score: nil,
            loading: false,
        }
    }
}

pub(super) fn scope(time_scope: GKLeaderboardTimeScope) -> Scope {
    match time_scope {
        GKLeaderboardTimeScopeToday => Scope::Today,
        GKLeaderboardTimeScopeWeek => Scope::Week,
        _ => Scope::All,
    }
}

/// Store what the server listed: the top of the leaderboard and, if it is
/// not among them, the local player's own score. Returns the scores in the
/// leaderboard's range, an `NSArray*` the leaderboard owns, or `nil` if
/// there are none, which is what apps get from Game Center for an empty
/// leaderboard.
pub(super) fn set_entries(
    env: &mut Environment,
    leaderboard: id,
    entries: &[Entry],
    own: Option<&Entry>,
) -> id {
    let host_object = env.objc.borrow::<GKLeaderboardHostObject>(leaderboard);
    let category = host_object.category;
    let first_rank = host_object.range.location.max(1) as i64;
    let rank_count = host_object.range.length as i64;
    let local_player_id = super::local_player_id(env);

    let mut scores = Vec::new();
    let mut local_player_score = match own {
        Some(own) => new_score(env, own, category),
        None => nil,
    };
    for entry in entries {
        if Some(&entry.player_id) == local_player_id.as_ref() && local_player_score == nil {
            local_player_score = new_score(env, entry, category);
        }
        if entry.rank >= first_rank && entry.rank < first_rank + rank_count {
            scores.push(new_score(env, entry, category));
        }
    }
    let scores = if scores.is_empty() {
        nil
    } else {
        ns_array::from_vec(env, scores)
    };

    let host_object = env.objc.borrow_mut::<GKLeaderboardHostObject>(leaderboard);
    host_object.loading = false;
    let old_scores = std::mem::replace(&mut host_object.scores, scores);
    let old_local_player_score =
        std::mem::replace(&mut host_object.local_player_score, local_player_score);
    release(env, old_scores);
    release(env, old_local_player_score);
    scores
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation GKLeaderboard: NSObject

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = Box::<GKLeaderboardHostObject>::default();
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

- (id)init {
    this
}
- (id)initWithPlayerIDs:(id)_player_ids { // NSArray* of NSString*
    this
}

- (())dealloc {
    let &GKLeaderboardHostObject {
        category,
        scores,
        local_player_score,
        ..
    } = env.objc.borrow(this);
    release(env, category);
    release(env, scores);
    release(env, local_player_score);
    env.objc.dealloc_object(this, &mut env.mem)
}

- (id)category {
    env.objc.borrow::<GKLeaderboardHostObject>(this).category
}
- (())setCategory:(id)category { // NSString*
    let category: id = msg![env; category copy];
    let host_object = env.objc.borrow_mut::<GKLeaderboardHostObject>(this);
    let old_category = std::mem::replace(&mut host_object.category, category);
    release(env, old_category);
}
- (GKLeaderboardTimeScope)timeScope {
    env.objc.borrow::<GKLeaderboardHostObject>(this).time_scope
}
- (())setTimeScope:(GKLeaderboardTimeScope)time_scope {
    env.objc.borrow_mut::<GKLeaderboardHostObject>(this).time_scope = time_scope;
}
- (GKLeaderboardPlayerScope)playerScope {
    env.objc.borrow::<GKLeaderboardHostObject>(this).player_scope
}
- (())setPlayerScope:(GKLeaderboardPlayerScope)player_scope {
    env.objc.borrow_mut::<GKLeaderboardHostObject>(this).player_scope = player_scope;
}
- (NSRange)range {
    let &NSRange { location, length } = &env.objc.borrow::<GKLeaderboardHostObject>(this).range;
    NSRange { location, length }
}
- (())setRange:(NSRange)range {
    env.objc.borrow_mut::<GKLeaderboardHostObject>(this).range = range;
}
- (id)scores {
    env.objc.borrow::<GKLeaderboardHostObject>(this).scores
}
- (id)localPlayerScore {
    env.objc.borrow::<GKLeaderboardHostObject>(this).local_player_score
}
- (bool)isLoading {
    env.objc.borrow::<GKLeaderboardHostObject>(this).loading
}
- (NSUInteger)maxRange {
    MAX_SCORES
}
- (id)title {
    nil
}

// The handler is a block taking an NSArray* of GKScore* and an NSError*.
- (())loadScoresWithCompletionHandler:(MutVoidPtr)handler {
    if !super::is_authenticated(env) {
        let error = super::make_error(env, super::GKErrorNotAuthenticated);
        super::defer(env, handler, vec![nil, error]);
        return;
    }
    let host_object = env.objc.borrow::<GKLeaderboardHostObject>(this);
    let category = host_object.category;
    let time_scope = host_object.time_scope;
    let last_rank = host_object.range.location.max(1) + host_object.range.length - 1;
    let category = super::string_or_none(env, category)
        .unwrap_or(DEFAULT_CATEGORY.to_string());
    super::state(env).last_category = Some(category.clone());
    env.objc.borrow_mut::<GKLeaderboardHostObject>(this).loading = true;

    // Only the ranks up to the end of the range are asked for. The server
    // adds the local player's score if it lies beyond them.
    retain(env, this);
    let handler = blocks::block_copy(env, handler);
    super::start(
        env,
        Request::Board {
            category,
            scope: scope(time_scope),
            limit: last_rank.clamp(1, MAX_SCORES),
        },
        Pending::Load {
            leaderboard: this,
            handler,
        },
    );
}

@end

};
