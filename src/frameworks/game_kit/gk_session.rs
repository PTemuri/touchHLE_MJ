/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `GKSession`.

use crate::frameworks::foundation::NSInteger;
use crate::objc::{id, nil, objc_classes, release, ClassExports};

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation GKSession: NSObject

- (id)initWithSessionID:(id)session_id // NSString *
            displayName:(id)name // NSString *
            sessionMode:(NSInteger)mode {
    log!(
        "TODO: [(GKSession*){:?} initWithSessionID:{:?} displayName:{:?} sessionMode:{}] -> nil",
        this,
        session_id,
        name,
        mode
    );
    release(env, this);
    nil
}

@end

};
