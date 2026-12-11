/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Key-value observing (`NSKeyValueObserving.h`).
//!
//! Observers hear of a change when the observed object announces it with
//! `willChangeValueForKey:` and `didChangeValueForKey:`, and when one of its
//! synthesized object properties is set through `objc_setProperty`. Other
//! setters are not watched. Only key paths of one key are supported.

use super::ns_string;
use super::NSUInteger;
use crate::mem::MutVoidPtr;
use crate::objc::{id, msg, msg_class, nil, release, retain};
use crate::Environment;
use std::collections::HashMap;

type NSKeyValueObservingOptions = NSUInteger;
const NSKeyValueObservingOptionNew: NSKeyValueObservingOptions = 1 << 0;
const NSKeyValueObservingOptionOld: NSKeyValueObservingOptions = 1 << 1;
const NSKeyValueObservingOptionInitial: NSKeyValueObservingOptions = 1 << 2;
const NSKeyValueObservingOptionPrior: NSKeyValueObservingOptions = 1 << 3;

const NSKeyValueChangeSetting: NSUInteger = 1;

struct Observation {
    /// Not retained, as on iOS.
    observer: id,
    key: String,
    options: NSKeyValueObservingOptions,
    context: MutVoidPtr,
}

#[derive(Default)]
pub struct State {
    observations: HashMap<id, Vec<Observation>>,
    /// Old values saved by `willChangeValueForKey:`, retained.
    old_values: HashMap<(id, String), id>,
}

fn state(env: &mut Environment) -> &mut State {
    &mut env.framework_state.foundation.ns_key_value_observing
}

pub fn add_observer(
    env: &mut Environment,
    observed: id,
    observer: id,
    key_path: id,
    options: NSKeyValueObservingOptions,
    context: MutVoidPtr,
) {
    let key = ns_string::to_rust_string(env, key_path).to_string();
    assert!(
        !key.contains('.'),
        "Key-value observing of key path {key:?}"
    );
    state(env)
        .observations
        .entry(observed)
        .or_default()
        .push(Observation {
            observer,
            key: key.clone(),
            options,
            context,
        });
    if options & NSKeyValueObservingOptionInitial != 0 {
        let new: id = if options & NSKeyValueObservingOptionNew != 0 {
            msg![env; observed valueForKey:key_path]
        } else {
            nil
        };
        notify_one(
            env, observed, observer, &key, options, context, nil, new, false,
        );
    }
}

pub fn remove_observer(env: &mut Environment, observed: id, observer: id, key_path: id) {
    let key = ns_string::to_rust_string(env, key_path).to_string();
    if let Some(observations) = state(env).observations.get_mut(&observed) {
        if let Some(index) = observations
            .iter()
            .rposition(|o| o.observer == observer && o.key == key)
        {
            observations.remove(index);
        }
    }
}

/// Forget an object's observations once it has been deallocated.
pub fn forget_object(env: &mut Environment, object: id) {
    if state(env).observations.is_empty() {
        return;
    }
    state(env).observations.remove(&object);
}

fn observations_of(
    env: &mut Environment,
    observed: id,
    key: &str,
) -> Vec<(id, NSKeyValueObservingOptions, MutVoidPtr)> {
    state(env)
        .observations
        .get(&observed)
        .map(|observations| {
            observations
                .iter()
                .filter(|o| o.key == key)
                .map(|o| (o.observer, o.options, o.context))
                .collect()
        })
        .unwrap_or_default()
}

pub fn has_observers(env: &mut Environment, observed: id) -> bool {
    state(env).observations.contains_key(&observed)
}

pub fn is_observed(env: &mut Environment, observed: id, key: &str) -> bool {
    !observations_of(env, observed, key).is_empty()
}

#[allow(clippy::too_many_arguments)]
fn notify_one(
    env: &mut Environment,
    observed: id,
    observer: id,
    key: &str,
    options: NSKeyValueObservingOptions,
    context: MutVoidPtr,
    old: id,
    new: id,
    prior: bool,
) {
    let change: id = msg_class![env; NSMutableDictionary dictionary];
    let kind: id = msg_class![env; NSNumber numberWithUnsignedInt:NSKeyValueChangeSetting];
    let kind_key = ns_string::get_static_str(env, "kind");
    () = msg![env; change setObject:kind forKey:kind_key];
    let null: id = msg_class![env; NSNull null];
    if prior {
        let prior_key = ns_string::get_static_str(env, "notificationIsPrior");
        let yes: id = msg_class![env; NSNumber numberWithBool:true];
        () = msg![env; change setObject:yes forKey:prior_key];
    } else if options & NSKeyValueObservingOptionNew != 0 {
        let new_key = ns_string::get_static_str(env, "new");
        let new = if new == nil { null } else { new };
        () = msg![env; change setObject:new forKey:new_key];
    }
    if options & NSKeyValueObservingOptionOld != 0 {
        let old_key = ns_string::get_static_str(env, "old");
        let old = if old == nil { null } else { old };
        () = msg![env; change setObject:old forKey:old_key];
    }
    let key_path = ns_string::from_rust_string(env, key.to_string());
    () = msg![env; observer observeValueForKeyPath:key_path
                                          ofObject:observed
                                            change:change
                                           context:context];
    release(env, key_path);
}

/// `willChangeValueForKey:`: saves the old value if anyone wants it.
pub fn will_change(env: &mut Environment, observed: id, key: &str) {
    let observations = observations_of(env, observed, key);
    if observations.is_empty() {
        return;
    }
    let key_string = ns_string::from_rust_string(env, key.to_string());
    let old: id = msg![env; observed valueForKey:key_string];
    release(env, key_string);
    retain(env, old);
    if let Some(previous) = state(env)
        .old_values
        .insert((observed, key.to_string()), old)
    {
        release(env, previous);
    }
    for (observer, options, context) in observations {
        if options & NSKeyValueObservingOptionPrior != 0 {
            notify_one(
                env, observed, observer, key, options, context, old, nil, true,
            );
        }
    }
}

/// `didChangeValueForKey:`: tells the observers.
pub fn did_change(env: &mut Environment, observed: id, key: &str) {
    let observations = observations_of(env, observed, key);
    if observations.is_empty() {
        return;
    }
    let old = state(env)
        .old_values
        .remove(&(observed, key.to_string()))
        .unwrap_or(nil);
    let key_string = ns_string::from_rust_string(env, key.to_string());
    let new: id = msg![env; observed valueForKey:key_string];
    release(env, key_string);
    for (observer, options, context) in observations {
        notify_one(
            env, observed, observer, key, options, context, old, new, false,
        );
    }
    release(env, old);
}
