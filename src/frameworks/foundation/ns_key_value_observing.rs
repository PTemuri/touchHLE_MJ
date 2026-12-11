/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Key-value observing (`NSKeyValueObserving.h`).
//!
//! Observers hear of a change when the observed object announces it with
//! `willChangeValueForKey:` and `didChangeValueForKey:`, when one of its
//! synthesized object properties is set through `objc_setProperty`, and, as on
//! iOS, when the app's own setter for the key (`setKey:`) is called. Only key
//! paths of one key are supported.

use super::ns_string;
use super::NSUInteger;
use crate::mem::MutVoidPtr;
use crate::objc::{
    id, msg, msg_class, nil, release, retain, send_from_registers, Class, ObjC, SEL,
};
use crate::Environment;
use std::collections::{HashMap, HashSet};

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
    /// Setters of the app's classes that now tell observers, with their key.
    watched_setters: HashMap<SEL, String>,
    /// The classes whose setters were made to tell observers.
    watched_classes: HashSet<(Class, SEL)>,
    /// Calls of watched setters that have not returned yet. A setter that
    /// calls its superclass's watched setter shows up twice.
    setter_calls: Vec<(id, SEL)>,
}

static NOTIFYING_SETTER: fn(&mut Environment, id, SEL) = notifying_setter;

/// Make the app's setter for `key`, in the class of `observed` or the
/// superclass that implements it, tell observers when it is called.
fn watch_setter(env: &mut Environment, observed: id, key: &str) {
    let mut chars = key.chars();
    let Some(first) = chars.next() else {
        return;
    };
    let setter = format!("set{}{}:", first.to_uppercase(), chars.as_str());
    let Some(sel) = env.objc.lookup_selector(&setter) else {
        return;
    };
    let class = ObjC::read_isa(observed, &env.mem);
    if let Some(class) = env
        .objc
        .wrap_bin_method_of(&mut env.mem, class, sel, &NOTIFYING_SETTER)
    {
        let state = state(env);
        state.watched_setters.insert(sel, key.to_string());
        state.watched_classes.insert((class, sel));
    }
}

fn notifying_setter(env: &mut Environment, this: id, sel: SEL) {
    let key = state(env).watched_setters[&sel].clone();
    let depth = state(env)
        .setter_calls
        .iter()
        .filter(|&&call| call == (this, sel))
        .count();
    let mut class = ObjC::read_isa(this, &env.mem);
    let mut skip = depth;
    let class = loop {
        class = env.objc.class_implementing(class, sel).unwrap();
        if state(env).watched_classes.contains(&(class, sel)) {
            if skip == 0 {
                break class;
            }
            skip -= 1;
        }
        class = env.objc.get_superclass(class);
    };
    let original =
        ObjC::original_selector_name(env.objc.get_class_name(class), sel.as_str(&env.mem));
    let original = env.objc.lookup_selector(&original).unwrap();

    let regs = env.cpu.regs();
    let arguments = [regs[2], regs[3]];
    let notify = depth == 0 && is_observed(env, this, &key);
    if notify {
        will_change(env, this, &key);
    }
    state(env).setter_calls.push((this, sel));
    let regs = env.cpu.regs_mut();
    regs[0] = this.to_bits();
    <SEL as crate::abi::GuestArg>::to_regs(original, &mut regs[1..2]);
    regs[2..4].copy_from_slice(&arguments);
    send_from_registers(env, false);
    state(env).setter_calls.pop();
    if notify {
        did_change(env, this, &key);
    }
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
    watch_setter(env, observed, &key);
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
    let wants_old = observations
        .iter()
        .any(|&(_, options, _)| options & NSKeyValueObservingOptionOld != 0);
    let old: id = if wants_old {
        let key_string = ns_string::from_rust_string(env, key.to_string());
        let old: id = msg![env; observed valueForKey:key_string];
        release(env, key_string);
        old
    } else {
        nil
    };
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
    let wants_new = observations
        .iter()
        .any(|&(_, options, _)| options & NSKeyValueObservingOptionNew != 0);
    let new: id = if wants_new {
        let key_string = ns_string::from_rust_string(env, key.to_string());
        let new: id = msg![env; observed valueForKey:key_string];
        release(env, key_string);
        new
    } else {
        nil
    };
    for (observer, options, context) in observations {
        notify_one(
            env, observed, observer, key, options, context, old, new, false,
        );
    }
    release(env, old);
}
