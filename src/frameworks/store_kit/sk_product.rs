/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */

use crate::frameworks::foundation::{ns_string, NSInteger, NSTimeInterval};
use crate::objc::{
    id, msg, msg_class, nil, objc_classes, release, retain, ClassExports, HostObject, NSZonePtr,
};

const SKErrorDomain: &str = "SKErrorDomain";
const SKErrorUnknown: NSInteger = 0;

#[derive(Default)]
struct SKProductsRequestHostObject {
    /// `NSSet*`
    product_identifiers: id,
    /// Weak reference
    delegate: id,
}
impl HostObject for SKProductsRequestHostObject {}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation SKProduct: NSObject
// TODO
@end

@implementation SKProductsRequest: NSObject

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = Box::<SKProductsRequestHostObject>::default();
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

- (id)initWithProductIdentifiers:(id)identifiers { // NSSet *
    retain(env, identifiers);
    env.objc.borrow_mut::<SKProductsRequestHostObject>(this).product_identifiers = identifiers;
    this
}

- (())dealloc {
    let identifiers = env.objc.borrow::<SKProductsRequestHostObject>(this).product_identifiers;
    release(env, identifiers);
    env.objc.dealloc_object(this, &mut env.mem)
}

- (id)delegate {
    env.objc.borrow::<SKProductsRequestHostObject>(this).delegate
}
- (())setDelegate:(id)delegate {
    env.objc.borrow_mut::<SKProductsRequestHostObject>(this).delegate = delegate;
}

- (())start {
    log!("TODO: [(SKProductsRequest*){:?} start] (the request will fail)", this);
    let selector = env.objc.lookup_selector("_touchHLE_fail").unwrap();
    let delay: NSTimeInterval = 0.0;
    () = msg![env; this performSelector:selector withObject:nil afterDelay:delay];
}

- (())cancel {
    env.objc.borrow_mut::<SKProductsRequestHostObject>(this).delegate = nil;
}

- (())_touchHLE_fail {
    let delegate = env.objc.borrow::<SKProductsRequestHostObject>(this).delegate;
    if delegate == nil || !env.objc.class_has_method_named(
        crate::objc::ObjC::read_isa(delegate, &env.mem),
        "request:didFailWithError:",
    ) {
        return;
    }
    let domain = ns_string::get_static_str(env, SKErrorDomain);
    let error: id = msg_class![env; NSError alloc];
    let error: id = msg![env; error initWithDomain:domain code:SKErrorUnknown userInfo:nil];
    () = msg![env; delegate request:this didFailWithError:error];
    release(env, error);
}

@end

};
