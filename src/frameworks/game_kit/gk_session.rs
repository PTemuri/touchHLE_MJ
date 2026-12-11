/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `GKSession`, `GKMatchRequest` and `GKMatchmakerViewController`.
//! touchHLE has no connections between devices, so sessions and matches
//! cannot be made, and the player is told so.

use crate::frameworks::foundation::{NSInteger, NSUInteger};
use crate::frameworks::uikit::ui_view::ui_alert_view::show_host_alert;
use crate::objc::{id, nil, objc_classes, release, ClassExports};

const NO_CONNECTIONS: &str = "touchHLE cannot connect devices to each other, so playing across two devices is not available.";

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation GKSession: NSObject

- (id)initWithSessionID:(id)session_id // NSString *
            displayName:(id)name // NSString *
            sessionMode:(NSInteger)mode {
    log!(
        "[(GKSession*){:?} initWithSessionID:{:?} displayName:{:?} sessionMode:{}] -> nil",
        this,
        session_id,
        name,
        mode
    );
    show_host_alert(env, "Two devices", NO_CONNECTIONS);
    release(env, this);
    nil
}

@end

@implementation GKMatchRequest: NSObject

- (())setMinPlayers:(NSUInteger)_count {
}
- (())setMaxPlayers:(NSUInteger)_count {
}
- (())setPlayerGroup:(NSUInteger)_group {
}
- (())setPlayerAttributes:(u32)_attributes {
}
- (())setPlayersToInvite:(id)_players {
}
- (())setInviteMessage:(id)_message {
}

@end

@implementation GKMatchmakerViewController: UIViewController

- (id)initWithMatchRequest:(id)_request {
    log!("[(GKMatchmakerViewController*){:?} initWithMatchRequest:] -> nil", this);
    show_host_alert(env, "Multiplayer", NO_CONNECTIONS);
    release(env, this);
    nil
}
- (id)initWithInvite:(id)_invite {
    show_host_alert(env, "Multiplayer", NO_CONNECTIONS);
    release(env, this);
    nil
}

@end

};
