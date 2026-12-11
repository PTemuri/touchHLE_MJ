/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Runtime functions that look at and change a class's methods
//! (`class_getInstanceMethod`, `method_exchangeImplementations` and so on),
//! as apps use them to replace a method with their own ("swizzling").
//!
//! A `Method` is a small record in guest memory standing for one selector of
//! one class. Its fields (name, types, implementation) are filled in when it
//! is created, but the class's own method table is what counts.

use super::methods::IMP;
use super::{nil, Class, ObjC, SEL};
use crate::dyld::{export_c_func, FunctionExports};
use crate::mem::{ConstPtr, GuestUSize, MutVoidPtr, Ptr};
use crate::Environment;
use std::collections::HashMap;

type Method = MutVoidPtr;

const METHOD_SIZE: GuestUSize = 12;

#[derive(Default)]
pub struct State {
    handles: HashMap<(Class, SEL), Method>,
    methods: HashMap<Method, (Class, SEL)>,
}

impl ObjC {
    /// The class in `class`'s chain that defines `sel`, if any.
    fn defining_class(&self, class: Class, sel: SEL) -> Option<Class> {
        let mut class = class;
        while class != nil {
            if self.class_has_uninherited_method(class, sel) {
                return Some(class);
            }
            class = self.borrow::<super::ClassHostObject>(class).superclass;
        }
        None
    }
}

fn method_handle(env: &mut Environment, class: Class, sel: SEL) -> Method {
    if let Some(&method) = env.objc.introspection.handles.get(&(class, sel)) {
        return method;
    }
    let method: Method = env.mem.alloc(METHOD_SIZE);
    let types = env
        .objc
        .borrow::<super::ClassHostObject>(class)
        .guest_method_signatures
        .get(&sel)
        .copied()
        .unwrap_or(Ptr::null());
    env.mem.write(method.cast(), sel);
    env.mem.write((method + 4).cast(), types);
    let state = &mut env.objc.introspection;
    state.handles.insert((class, sel), method);
    state.methods.insert(method, (class, sel));
    method
}

fn class_getInstanceMethod(env: &mut Environment, class: Class, sel: SEL) -> Method {
    if class == nil {
        return Ptr::null();
    }
    match env.objc.defining_class(class, sel) {
        Some(class) => method_handle(env, class, sel),
        None => Ptr::null(),
    }
}

fn class_getClassMethod(env: &mut Environment, class: Class, sel: SEL) -> Method {
    if class == nil {
        return Ptr::null();
    }
    let metaclass = ObjC::read_isa(class, &env.mem);
    class_getInstanceMethod(env, metaclass, sel)
}

fn method_getName(env: &mut Environment, method: Method) -> SEL {
    env.objc.introspection.methods[&method].1
}

fn method_getTypeEncoding(env: &mut Environment, method: Method) -> ConstPtr<u8> {
    env.mem.read((method + 4).cast())
}

fn method_getImplementation(env: &mut Environment, method: Method) -> IMP {
    let (class, sel) = env.objc.introspection.methods[&method];
    match env
        .objc
        .borrow::<super::ClassHostObject>(class)
        .methods
        .get(&sel)
    {
        Some(IMP::Guest(imp)) => IMP::Guest(*imp),
        Some(IMP::Host(_)) => unimplemented!(
            "method_getImplementation for touchHLE's own implementation of {}",
            sel.as_str(&env.mem)
        ),
        None => IMP::guest_null(),
    }
}

fn set_implementation(env: &mut Environment, class: Class, sel: SEL, imp: IMP) -> Option<IMP> {
    env.objc
        .borrow_mut::<super::ClassHostObject>(class)
        .methods
        .insert(sel, imp)
}

fn method_setImplementation(env: &mut Environment, method: Method, imp: IMP) -> IMP {
    let (class, sel) = env.objc.introspection.methods[&method];
    match set_implementation(env, class, sel, imp) {
        Some(IMP::Guest(old)) => IMP::Guest(old),
        _ => IMP::guest_null(),
    }
}

/// Swaps the implementations, whether they are the app's or touchHLE's.
fn method_exchangeImplementations(env: &mut Environment, first: Method, second: Method) {
    if first.is_null() || second.is_null() {
        return;
    }
    let (class1, sel1) = env.objc.introspection.methods[&first];
    let (class2, sel2) = env.objc.introspection.methods[&second];
    let methods1 = &mut env
        .objc
        .borrow_mut::<super::ClassHostObject>(class1)
        .methods;
    let imp1 = methods1.remove(&sel1).unwrap();
    let methods2 = &mut env
        .objc
        .borrow_mut::<super::ClassHostObject>(class2)
        .methods;
    let imp2 = methods2.remove(&sel2).unwrap();
    set_implementation(env, class1, sel1, imp2);
    set_implementation(env, class2, sel2, imp1);
    let types1: ConstPtr<u8> = env.mem.read((first + 4).cast());
    let types2: ConstPtr<u8> = env.mem.read((second + 4).cast());
    for (class, sel, types) in [(class1, sel1, types2), (class2, sel2, types1)] {
        let signatures = &mut env
            .objc
            .borrow_mut::<super::ClassHostObject>(class)
            .guest_method_signatures;
        if types.is_null() {
            signatures.remove(&sel);
        } else {
            signatures.insert(sel, types);
        }
    }
}

/// Adds a method the class does not define itself. Returns whether it did.
fn class_addMethod(
    env: &mut Environment,
    class: Class,
    sel: SEL,
    imp: IMP,
    types: ConstPtr<u8>,
) -> bool {
    if env.objc.class_has_uninherited_method(class, sel) {
        return false;
    }
    set_implementation(env, class, sel, imp);
    if !types.is_null() {
        env.objc
            .borrow_mut::<super::ClassHostObject>(class)
            .guest_method_signatures
            .insert(sel, types);
    }
    true
}

fn class_respondsToSelector(env: &mut Environment, class: Class, sel: SEL) -> bool {
    class != nil && env.objc.class_has_method(class, sel)
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(class_getInstanceMethod(_, _)),
    export_c_func!(class_getClassMethod(_, _)),
    export_c_func!(method_getName(_)),
    export_c_func!(method_getTypeEncoding(_)),
    export_c_func!(method_getImplementation(_)),
    export_c_func!(method_setImplementation(_, _)),
    export_c_func!(method_exchangeImplementations(_, _)),
    export_c_func!(class_addMethod(_, _, _, _)),
    export_c_func!(class_respondsToSelector(_, _)),
];
