/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `SKPayment`, `SKPaymentTransaction` and `SKPaymentQueue`, as on a device
//! that cannot reach the App Store: payments are allowed, and every one of
//! them fails, except where [super::unlocks] sells the item for the game's own
//! points.

use crate::frameworks::foundation::{ns_string, NSInteger, NSTimeInterval};
use crate::objc::{
    autorelease, id, msg, msg_class, nil, objc_classes, release, retain, ClassExports, HostObject,
    NSZonePtr, SEL,
};
use crate::Environment;

const SKErrorDomain: &str = "SKErrorDomain";
const SKErrorUnknown: NSInteger = 0;
const SKErrorPaymentCancelled: NSInteger = 2;
const SKPaymentTransactionStatePurchased: NSInteger = 1;
const SKPaymentTransactionStateFailed: NSInteger = 2;
const CANNOT_CONNECT: &str = "Cannot connect to iTunes Store";
const CANCELLED: &str = "The purchase was cancelled.";

#[derive(Default)]
pub struct State {
    default_queue: Option<id>,
}

#[derive(Default)]
struct SKPaymentHostObject {
    /// `NSString*`
    product_identifier: id,
    quantity: NSInteger,
}
impl HostObject for SKPaymentHostObject {}

#[derive(Default)]
struct SKPaymentTransactionHostObject {
    /// `SKPayment*`
    payment: id,
    /// `NSError*`
    error: id,
    state: NSInteger,
}
impl HostObject for SKPaymentTransactionHostObject {}

#[derive(Default)]
struct SKPaymentQueueHostObject {
    /// Weak references
    observers: Vec<id>,
    /// `SKPaymentTransaction*`s
    transactions: Vec<id>,
}
impl HostObject for SKPaymentQueueHostObject {}

fn cannot_connect_error(env: &mut Environment) -> id {
    error(env, CANNOT_CONNECT, SKErrorUnknown)
}

fn error(env: &mut Environment, description: &'static str, code: NSInteger) -> id {
    let description = ns_string::get_static_str(env, description);
    let key = ns_string::get_static_str(env, "NSLocalizedDescription");
    let user_info: id = msg_class![env; NSMutableDictionary dictionary];
    () = msg![env; user_info setObject:description forKey:key];
    let domain = ns_string::get_static_str(env, SKErrorDomain);
    let error: id = msg_class![env; NSError alloc];
    msg![env; error initWithDomain:domain code:code userInfo:user_info]
}

fn tell_observers(env: &mut Environment, queue: id, selector_name: &str, argument: id) {
    let observers = env
        .objc
        .borrow::<SKPaymentQueueHostObject>(queue)
        .observers
        .clone();
    let selector: SEL = env
        .objc
        .register_host_selector(selector_name.to_string(), &mut env.mem);
    for observer in observers {
        let responds: bool = msg![env; observer respondsToSelector:selector];
        if responds {
            () = crate::objc::msg_send(env, (observer, selector, queue, argument));
        }
    }
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation SKPayment: NSObject

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = Box::new(SKPaymentHostObject {
        product_identifier: nil,
        quantity: 1,
    });
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

+ (id)paymentWithProductIdentifier:(id)identifier {
    let payment: id = msg![env; this alloc];
    let identifier: id = msg![env; identifier copy];
    env.objc.borrow_mut::<SKPaymentHostObject>(payment).product_identifier = identifier;
    autorelease(env, payment)
}

+ (id)paymentWithProduct:(id)product {
    let identifier: id = msg![env; product productIdentifier];
    msg![env; this paymentWithProductIdentifier:identifier]
}

- (())dealloc {
    let identifier = env.objc.borrow::<SKPaymentHostObject>(this).product_identifier;
    release(env, identifier);
    env.objc.dealloc_object(this, &mut env.mem)
}

- (id)productIdentifier {
    env.objc.borrow::<SKPaymentHostObject>(this).product_identifier
}
- (NSInteger)quantity {
    env.objc.borrow::<SKPaymentHostObject>(this).quantity
}
- (id)requestData {
    nil
}

@end

@implementation SKMutablePayment: SKPayment

- (())setProductIdentifier:(id)identifier {
    let identifier: id = msg![env; identifier copy];
    let old = std::mem::replace(
        &mut env.objc.borrow_mut::<SKPaymentHostObject>(this).product_identifier,
        identifier,
    );
    release(env, old);
}
- (())setQuantity:(NSInteger)quantity {
    env.objc.borrow_mut::<SKPaymentHostObject>(this).quantity = quantity;
}

@end

@implementation SKPaymentTransaction: NSObject

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = Box::<SKPaymentTransactionHostObject>::default();
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

- (())dealloc {
    let &SKPaymentTransactionHostObject { payment, error, .. } = env.objc.borrow(this);
    release(env, payment);
    release(env, error);
    env.objc.dealloc_object(this, &mut env.mem)
}

- (id)payment {
    env.objc.borrow::<SKPaymentTransactionHostObject>(this).payment
}
- (id)error {
    env.objc.borrow::<SKPaymentTransactionHostObject>(this).error
}
- (NSInteger)transactionState {
    env.objc.borrow::<SKPaymentTransactionHostObject>(this).state
}
- (id)transactionIdentifier {
    nil
}
- (id)transactionDate {
    nil
}
- (id)transactionReceipt {
    nil
}
- (id)originalTransaction {
    nil
}

@end

@implementation SKPaymentQueue: NSObject

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = Box::<SKPaymentQueueHostObject>::default();
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

+ (id)defaultQueue {
    if let Some(queue) = env.framework_state.store_kit.default_queue {
        return queue;
    }
    let queue: id = msg![env; this alloc];
    let queue: id = msg![env; queue init];
    env.framework_state.store_kit.default_queue = Some(queue);
    queue
}

+ (bool)canMakePayments {
    true
}

- (())addTransactionObserver:(id)observer {
    let observers = &mut env.objc.borrow_mut::<SKPaymentQueueHostObject>(this).observers;
    if !observers.contains(&observer) {
        observers.push(observer);
    }
}
- (())removeTransactionObserver:(id)observer {
    env.objc
        .borrow_mut::<SKPaymentQueueHostObject>(this)
        .observers
        .retain(|&existing| existing != observer);
}

- (id)transactions {
    let transactions = env.objc.borrow::<SKPaymentQueueHostObject>(this).transactions.clone();
    for &transaction in &transactions {
        retain(env, transaction);
    }
    let array = crate::frameworks::foundation::ns_array::from_vec(env, transactions);
    autorelease(env, array)
}

- (())addPayment:(id)payment {
    retain(env, payment);
    let transaction: id = msg_class![env; SKPaymentTransaction alloc];
    *env.objc.borrow_mut::<SKPaymentTransactionHostObject>(transaction) =
        SKPaymentTransactionHostObject {
            payment,
            error: nil,
            state: SKPaymentTransactionStateFailed,
        };
    env.objc
        .borrow_mut::<SKPaymentQueueHostObject>(this)
        .transactions
        .push(transaction);
    let selector = env.objc.lookup_selector("_touchHLE_report:").unwrap();
    let delay: NSTimeInterval = 0.0;
    () = msg![env; this performSelector:selector withObject:transaction afterDelay:delay];
}

- (())_touchHLE_report:(id)transaction {
    let still_queued = env
        .objc
        .borrow::<SKPaymentQueueHostObject>(this)
        .transactions
        .contains(&transaction);
    if !still_queued {
        return;
    }
    let payment = env.objc.borrow::<SKPaymentTransactionHostObject>(transaction).payment;
    let identifier: id = msg![env; payment productIdentifier];
    let identifier = if identifier == nil {
        String::new()
    } else {
        ns_string::to_rust_string(env, identifier).into_owned()
    };
    let (state, error) = match super::unlocks::buy_with_coins(env, &identifier) {
        Some(true) => (SKPaymentTransactionStatePurchased, nil),
        Some(false) => (
            SKPaymentTransactionStateFailed,
            error(env, CANCELLED, SKErrorPaymentCancelled),
        ),
        None => {
            echo!("The app asks to buy {:?}, which fails: there is no App Store.", identifier);
            (SKPaymentTransactionStateFailed, cannot_connect_error(env))
        }
    };
    let host = env.objc.borrow_mut::<SKPaymentTransactionHostObject>(transaction);
    host.state = state;
    host.error = error;
    let array: id = msg_class![env; NSArray arrayWithObject:transaction];
    tell_observers(env, this, "paymentQueue:updatedTransactions:", array);
}

- (())finishTransaction:(id)transaction {
    let transactions = &mut env.objc.borrow_mut::<SKPaymentQueueHostObject>(this).transactions;
    let Some(index) = transactions.iter().position(|&existing| existing == transaction) else {
        return;
    };
    transactions.remove(index);
    let array: id = msg_class![env; NSArray arrayWithObject:transaction];
    tell_observers(env, this, "paymentQueue:removedTransactions:", array);
    release(env, transaction);
}

- (())restoreCompletedTransactions {
    let selector = env
        .objc
        .lookup_selector("_touchHLE_failRestore")
        .unwrap();
    let delay: NSTimeInterval = 0.0;
    () = msg![env; this performSelector:selector withObject:nil afterDelay:delay];
}

- (())_touchHLE_failRestore {
    let error = cannot_connect_error(env);
    tell_observers(env, this, "paymentQueue:restoreCompletedTransactionsFailedWithError:", error);
    release(env, error);
}

@end

};
