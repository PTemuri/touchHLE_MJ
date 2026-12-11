/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Weak references (`__weak` under ARC) and associated objects.
//!
//! A weak reference is a guest pointer-sized location that holds an object
//! without retaining it, and that becomes nil when the object is deallocated.

use super::{autorelease, id, msg, nil, release, retain, ObjC};
use crate::dyld::{export_c_func, FunctionExports};
use crate::mem::{ConstVoidPtr, Mem, MutPtr};
use crate::Environment;
use std::collections::HashMap;

#[allow(non_camel_case_types)]
type objc_AssociationPolicy = u32;
const OBJC_ASSOCIATION_ASSIGN: objc_AssociationPolicy = 0;
const OBJC_ASSOCIATION_RETAIN_NONATOMIC: objc_AssociationPolicy = 1;
const OBJC_ASSOCIATION_COPY_NONATOMIC: objc_AssociationPolicy = 3;
const OBJC_ASSOCIATION_RETAIN: objc_AssociationPolicy = 0o1401;
const OBJC_ASSOCIATION_COPY: objc_AssociationPolicy = 0o1403;

struct Association {
    key: ConstVoidPtr,
    value: id,
    /// Whether the value was retained or copied, and so must be released.
    owned: bool,
}

#[derive(Default)]
pub struct State {
    /// The weak locations that point at each object.
    weak_locations: HashMap<id, Vec<MutPtr<id>>>,
    associations: HashMap<id, Vec<Association>>,
}

impl ObjC {
    /// Called when `object` is deallocated: every weak reference to it
    /// becomes nil.
    pub(super) fn clear_weak_references(&mut self, object: id, mem: &mut Mem) {
        if self.weak.weak_locations.is_empty() {
            return;
        }
        for location in self.weak.weak_locations.remove(&object).unwrap_or_default() {
            if mem.read(location) == object {
                mem.write(location, nil);
            }
        }
    }

    fn register_weak(&mut self, location: MutPtr<id>, object: id) {
        if object != nil {
            self.weak
                .weak_locations
                .entry(object)
                .or_default()
                .push(location);
        }
    }

    fn unregister_weak(&mut self, location: MutPtr<id>, object: id) {
        if let Some(locations) = self.weak.weak_locations.get_mut(&object) {
            locations.retain(|&other| other != location);
            if locations.is_empty() {
                self.weak.weak_locations.remove(&object);
            }
        }
    }
}

/// Release the values associated with `object`. Called once it has been
/// deallocated.
pub fn release_associated_objects(env: &mut Environment, object: id) {
    if env.objc.weak.associations.is_empty() {
        return;
    }
    for association in env
        .objc
        .weak
        .associations
        .remove(&object)
        .unwrap_or_default()
    {
        if association.owned {
            release(env, association.value);
        }
    }
}

fn objc_initWeak(env: &mut Environment, location: MutPtr<id>, object: id) -> id {
    env.mem.write(location, object);
    env.objc.register_weak(location, object);
    object
}

fn objc_storeWeak(env: &mut Environment, location: MutPtr<id>, object: id) -> id {
    let old = env.mem.read(location);
    env.objc.unregister_weak(location, old);
    env.mem.write(location, object);
    env.objc.register_weak(location, object);
    object
}

fn objc_destroyWeak(env: &mut Environment, location: MutPtr<id>) {
    objc_storeWeak(env, location, nil);
}

fn objc_loadWeakRetained(env: &mut Environment, location: MutPtr<id>) -> id {
    let object = env.mem.read(location);
    retain(env, object)
}

fn objc_loadWeak(env: &mut Environment, location: MutPtr<id>) -> id {
    let object = objc_loadWeakRetained(env, location);
    autorelease(env, object)
}

fn objc_copyWeak(env: &mut Environment, destination: MutPtr<id>, source: MutPtr<id>) {
    let object = env.mem.read(source);
    objc_initWeak(env, destination, object);
}

fn objc_moveWeak(env: &mut Environment, destination: MutPtr<id>, source: MutPtr<id>) {
    let object = env.mem.read(source);
    objc_initWeak(env, destination, object);
    objc_destroyWeak(env, source);
}

fn objc_setAssociatedObject(
    env: &mut Environment,
    object: id,
    key: ConstVoidPtr,
    value: id,
    policy: objc_AssociationPolicy,
) {
    let (value, owned) = match policy {
        OBJC_ASSOCIATION_ASSIGN => (value, false),
        OBJC_ASSOCIATION_RETAIN_NONATOMIC | OBJC_ASSOCIATION_RETAIN => {
            (retain(env, value), value != nil)
        }
        OBJC_ASSOCIATION_COPY_NONATOMIC | OBJC_ASSOCIATION_COPY => {
            let copy: id = if value == nil {
                nil
            } else {
                msg![env; value copy]
            };
            (copy, copy != nil)
        }
        _ => unimplemented!("objc_setAssociatedObject policy {:#o}", policy),
    };
    let associations = env.objc.weak.associations.entry(object).or_default();
    let old = associations
        .iter()
        .position(|association| association.key == key)
        .map(|index| associations.remove(index));
    if value != nil {
        associations.push(Association { key, value, owned });
    }
    if let Some(old) = old {
        if old.owned {
            release(env, old.value);
        }
    }
}

fn objc_getAssociatedObject(env: &mut Environment, object: id, key: ConstVoidPtr) -> id {
    env.objc
        .weak
        .associations
        .get(&object)
        .and_then(|associations| {
            associations
                .iter()
                .find(|association| association.key == key)
        })
        .map_or(nil, |association| association.value)
}

fn objc_removeAssociatedObjects(env: &mut Environment, object: id) {
    release_associated_objects(env, object);
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(objc_initWeak(_, _)),
    export_c_func!(objc_storeWeak(_, _)),
    export_c_func!(objc_destroyWeak(_)),
    export_c_func!(objc_loadWeakRetained(_)),
    export_c_func!(objc_loadWeak(_)),
    export_c_func!(objc_copyWeak(_, _)),
    export_c_func!(objc_moveWeak(_, _)),
    export_c_func!(objc_setAssociatedObject(_, _, _, _)),
    export_c_func!(objc_getAssociatedObject(_, _)),
    export_c_func!(objc_removeAssociatedObjects(_)),
];
