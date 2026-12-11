/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `GKPlayer` and `GKLocalPlayer`.

use crate::dyld::{ConstantExports, HostConstant};
use crate::frameworks::foundation::ns_array;
use crate::frameworks::foundation::ns_string::to_rust_string;
use crate::frameworks::foundation::NSUInteger;
use crate::mem::MutVoidPtr;
use crate::objc::{
    id, msg, msg_class, nil, objc_classes, release, ClassExports, HostObject, NSZonePtr,
};
use crate::Environment;

#[derive(Default)]
struct GKPlayerHostObject {
    /// `NSString*`, retained.
    player_id: id,
    /// `NSString*`, retained.
    alias: id,
}
impl HostObject for GKPlayerHostObject {}

pub(super) fn set_player(env: &mut Environment, player: id, player_id: &str, alias: &str) {
    let player_id = super::new_string(env, player_id);
    let alias = super::new_string(env, alias);
    let host_object = env.objc.borrow_mut::<GKPlayerHostObject>(player);
    let old_player_id = std::mem::replace(&mut host_object.player_id, player_id);
    let old_alias = std::mem::replace(&mut host_object.alias, alias);
    release(env, old_player_id);
    release(env, old_alias);
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation GKPlayer: NSObject

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = Box::<GKPlayerHostObject>::default();
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

// The handler is a block taking an NSArray* of GKPlayer* and an NSError*.
+ (())loadPlayersForIdentifiers:(id)identifiers // NSArray* of NSString*
          withCompletionHandler:(MutVoidPtr)handler {
    let count: NSUInteger = if identifiers == nil { 0 } else { msg![env; identifiers count] };
    let mut players = Vec::new();
    for index in 0..count {
        let identifier: id = msg![env; identifiers objectAtIndex:index];
        let identifier = to_rust_string(env, identifier).to_string();
        let alias = super::player_name(env, &identifier);
        let player: id = msg_class![env; GKPlayer new];
        set_player(env, player, &identifier, &alias);
        players.push(player);
    }
    let players = ns_array::from_vec(env, players);
    super::defer(env, handler, vec![players, nil]);
    release(env, players);
}

- (())dealloc {
    let &GKPlayerHostObject { player_id, alias } = env.objc.borrow(this);
    release(env, player_id);
    release(env, alias);
    env.objc.dealloc_object(this, &mut env.mem)
}

- (id)playerID {
    env.objc.borrow::<GKPlayerHostObject>(this).player_id
}
- (id)alias {
    env.objc.borrow::<GKPlayerHostObject>(this).alias
}
- (bool)isFriend {
    true
}

@end

@implementation GKLocalPlayer: GKPlayer

+ (id)localPlayer {
    super::local_player(env)
}

- (bool)isAuthenticated {
    super::is_authenticated(env)
}
- (bool)isUnderage {
    false
}

// The handler is a block taking an NSError*.
- (())authenticateWithCompletionHandler:(MutVoidPtr)handler {
    super::authenticate(env, handler);
}

- (id)friends {
    nil
}
// The handler is a block taking an NSArray* of NSString* and an NSError*.
- (())loadFriendsWithCompletionHandler:(MutVoidPtr)handler {
    let friends = ns_array::from_vec(env, Vec::new());
    super::defer(env, handler, vec![friends, nil]);
    release(env, friends);
}

@end

};

pub const GKPlayerAuthenticationDidChangeNotificationName: &str =
    "GKPlayerAuthenticationDidChangeNotificationName";

/// `NSNotificationName` values.
pub const CONSTANTS: ConstantExports = &[(
    "_GKPlayerAuthenticationDidChangeNotificationName",
    HostConstant::NSString(GKPlayerAuthenticationDidChangeNotificationName),
)];
