/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Grand Central Dispatch (`libdispatch`).
//!
//! Every queue runs its work on the main thread. Work given to `dispatch_async`
//! or `dispatch_after`, for any queue, runs on a later turn of the main run
//! loop, in the order it was given; `dispatch_sync` runs it at once. Queues and
//! groups are never freed.
//!
//! Waiting on the main thread for work that can only run there would never
//! end, so `dispatch_group_wait` runs the waiting work itself.

use super::blocks::{block_copy, block_function, block_release, invoke_block};
use crate::abi::{CallFromHost, GuestFunction};
use crate::dyld::{export_c_func, ConstantExports, FunctionExports, HostConstant};
use crate::libc::semaphore::{sem_init, sem_post, sem_t};
use crate::mem::{
    guest_size_of, ConstPtr, ConstVoidPtr, GuestISize, GuestUSize, MutPtr, MutVoidPtr, Ptr,
};
use crate::Environment;
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

/// Large enough for the start of Apple's queue structure, which inline code in
/// apps may read.
const QUEUE_SIZE: GuestUSize = 64;

type DispatchTime = u64;
const DISPATCH_TIME_NOW: DispatchTime = 0;
const DISPATCH_TIME_FOREVER: DispatchTime = !0;

#[derive(Copy, Clone)]
enum Work {
    Block(MutVoidPtr),
    /// A block that takes one `BOOL`.
    BlockWithBool(MutVoidPtr, bool),
    Function(GuestFunction, MutVoidPtr),
}

struct Item {
    work: Work,
    group: Option<MutVoidPtr>,
    due: Option<Instant>,
}

#[derive(Default)]
struct Group {
    outstanding: u32,
    notify: Vec<Work>,
}

#[derive(Default)]
pub struct State {
    main_queue: Option<MutVoidPtr>,
    global_queue: Option<MutVoidPtr>,
    labels: HashMap<MutVoidPtr, MutVoidPtr>,
    pending: VecDeque<Item>,
    groups: HashMap<MutVoidPtr, Group>,
    sources: HashMap<MutVoidPtr, Source>,
    source_type_timer: Option<ConstVoidPtr>,
}

fn state(env: &mut Environment) -> &mut State {
    &mut env.libc_state.dispatch
}

fn new_queue(env: &mut Environment) -> MutVoidPtr {
    let queue = env.mem.alloc(QUEUE_SIZE);
    env.mem.bytes_at_mut(queue.cast(), QUEUE_SIZE).fill(0);
    queue
}

fn main_queue(env: &mut Environment) -> MutVoidPtr {
    if let Some(queue) = state(env).main_queue {
        return queue;
    }
    let queue = new_queue(env);
    state(env).main_queue = Some(queue);
    queue
}

fn copy_work(env: &mut Environment, work: Work) -> Work {
    match work {
        Work::Block(block) => Work::Block(block_copy(env, block)),
        Work::BlockWithBool(block, value) => Work::BlockWithBool(block_copy(env, block), value),
        function => function,
    }
}

fn run_work(env: &mut Environment, work: Work) {
    match work {
        Work::Block(block) => {
            invoke_block(env, block);
            block_release(env, block);
        }
        Work::BlockWithBool(block, value) => {
            let function = block_function(env, block);
            let (): () = function.call_from_host(env, (block, value));
            block_release(env, block);
        }
        Work::Function(function, context) => {
            let (): () = function.call_from_host(env, (context,));
        }
    }
}

fn enqueue(env: &mut Environment, work: Work, group: Option<MutVoidPtr>, due: Option<Instant>) {
    let work = copy_work(env, work);
    if let Some(group) = group {
        state(env).groups.entry(group).or_default().outstanding += 1;
    }
    state(env).pending.push_back(Item { work, group, due });
}

fn leave_group(env: &mut Environment, group: MutVoidPtr) {
    let entry = state(env).groups.entry(group).or_default();
    entry.outstanding = entry.outstanding.saturating_sub(1);
    if entry.outstanding == 0 {
        let notify = std::mem::take(&mut entry.notify);
        for work in notify {
            state(env).pending.push_back(Item {
                work,
                group: None,
                due: None,
            });
        }
    }
}

fn run_item(env: &mut Environment, item: Item) {
    run_work(env, item.work);
    if let Some(group) = item.group {
        leave_group(env, group);
    }
}

/// Run the work that was due when this was called. To be called on the main
/// thread by its run loop. Returns when the next delayed work is due.
pub fn run_pending(env: &mut Environment) -> Option<Instant> {
    let now = env.clock.now();
    let (due, waiting): (VecDeque<Item>, VecDeque<Item>) = std::mem::take(&mut state(env).pending)
        .into_iter()
        .partition(|item| item.due.is_none_or(|due| due <= now));
    state(env).pending = waiting;
    for item in due {
        run_item(env, item);
    }
    run_due_sources(env, now);
    let next_item = state(env).pending.iter().filter_map(|item| item.due).min();
    match (next_item, next_source_due(env)) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

/// Run a block that takes one `BOOL` on the main thread after `delay`, as
/// UIKit does with animation completion blocks.
pub fn run_block_with_bool_after(
    env: &mut Environment,
    block: MutVoidPtr,
    value: bool,
    delay: Duration,
) {
    let due = env.clock.now() + delay;
    enqueue(env, Work::BlockWithBool(block, value), None, Some(due));
}

fn instant_for(env: &mut Environment, when: DispatchTime) -> Option<Instant> {
    match when {
        DISPATCH_TIME_NOW => Some(env.clock.now()),
        DISPATCH_TIME_FOREVER => None,
        nanoseconds => Some(env.startup_time + Duration::from_nanos(nanoseconds - 1)),
    }
}

fn dispatch_time(env: &mut Environment, when: DispatchTime, delta: i64) -> DispatchTime {
    if when == DISPATCH_TIME_FOREVER {
        return DISPATCH_TIME_FOREVER;
    }
    let base = if when == DISPATCH_TIME_NOW {
        let since_start = env.clock.now_for_app().duration_since(env.startup_time);
        since_start.as_nanos() as u64 + 1
    } else {
        when
    };
    base.saturating_add_signed(delta).max(1)
}

fn dispatch_get_global_queue(env: &mut Environment, _priority: i32, _flags: u32) -> MutVoidPtr {
    if let Some(queue) = state(env).global_queue {
        return queue;
    }
    let queue = new_queue(env);
    state(env).global_queue = Some(queue);
    queue
}

fn dispatch_get_current_queue(env: &mut Environment) -> MutVoidPtr {
    main_queue(env)
}

fn dispatch_queue_create(
    env: &mut Environment,
    label: ConstPtr<u8>,
    _attr: ConstVoidPtr,
) -> MutVoidPtr {
    let queue = new_queue(env);
    if !label.is_null() {
        let copy = super::string::strdup(env, label);
        state(env).labels.insert(queue, copy.cast());
    }
    queue
}

fn dispatch_queue_get_label(env: &mut Environment, queue: MutVoidPtr) -> ConstPtr<u8> {
    state(env)
        .labels
        .get(&queue)
        .map_or(Ptr::null(), |label| label.cast().cast_const())
}

fn dispatch_retain(_env: &mut Environment, _object: MutVoidPtr) {}

fn dispatch_release(_env: &mut Environment, _object: MutVoidPtr) {}

fn dispatch_set_target_queue(_env: &mut Environment, _object: MutVoidPtr, _queue: MutVoidPtr) {}

fn dispatch_async(env: &mut Environment, _queue: MutVoidPtr, block: MutVoidPtr) {
    enqueue(env, Work::Block(block), None, None);
}

fn dispatch_async_f(
    env: &mut Environment,
    _queue: MutVoidPtr,
    context: MutVoidPtr,
    function: GuestFunction,
) {
    enqueue(env, Work::Function(function, context), None, None);
}

fn dispatch_sync(env: &mut Environment, _queue: MutVoidPtr, block: MutVoidPtr) {
    invoke_block(env, block);
}

fn dispatch_sync_f(
    env: &mut Environment,
    _queue: MutVoidPtr,
    context: MutVoidPtr,
    function: GuestFunction,
) {
    let (): () = function.call_from_host(env, (context,));
}

fn dispatch_after(
    env: &mut Environment,
    when: DispatchTime,
    _queue: MutVoidPtr,
    block: MutVoidPtr,
) {
    let Some(due) = instant_for(env, when) else {
        return;
    };
    enqueue(env, Work::Block(block), None, Some(due));
}

fn dispatch_after_f(
    env: &mut Environment,
    when: DispatchTime,
    _queue: MutVoidPtr,
    context: MutVoidPtr,
    function: GuestFunction,
) {
    let Some(due) = instant_for(env, when) else {
        return;
    };
    enqueue(env, Work::Function(function, context), None, Some(due));
}

/// `predicate` is 0 before the first call, and `!0` once the work has run.
fn dispatch_once_inner(env: &mut Environment, predicate: MutPtr<i32>, work: Work) {
    if env.mem.read(predicate) != 0 {
        return;
    }
    env.mem.write(predicate, 1);
    match work {
        Work::Block(block) => invoke_block(env, block),
        function => run_work(env, function),
    }
    env.mem.write(predicate, !0);
}

fn dispatch_once(env: &mut Environment, predicate: MutPtr<i32>, block: MutVoidPtr) {
    dispatch_once_inner(env, predicate, Work::Block(block));
}

fn dispatch_once_f(
    env: &mut Environment,
    predicate: MutPtr<i32>,
    context: MutVoidPtr,
    function: GuestFunction,
) {
    dispatch_once_inner(env, predicate, Work::Function(function, context));
}

fn dispatch_group_create(env: &mut Environment) -> MutVoidPtr {
    let group = env.mem.alloc(4);
    state(env).groups.insert(group, Group::default());
    group
}

fn dispatch_group_enter(env: &mut Environment, group: MutVoidPtr) {
    state(env).groups.entry(group).or_default().outstanding += 1;
}

fn dispatch_group_leave(env: &mut Environment, group: MutVoidPtr) {
    leave_group(env, group);
}

fn dispatch_group_async(
    env: &mut Environment,
    group: MutVoidPtr,
    _queue: MutVoidPtr,
    block: MutVoidPtr,
) {
    enqueue(env, Work::Block(block), Some(group), None);
}

fn dispatch_group_notify(
    env: &mut Environment,
    group: MutVoidPtr,
    _queue: MutVoidPtr,
    block: MutVoidPtr,
) {
    let work = copy_work(env, Work::Block(block));
    let entry = state(env).groups.entry(group).or_default();
    if entry.outstanding == 0 {
        state(env).pending.push_back(Item {
            work,
            group: None,
            due: None,
        });
    } else {
        entry.notify.push(work);
    }
}

/// Returns 0 once the group's work is done, or non-zero if it cannot finish,
/// because it waits for something only another thread would do.
fn dispatch_group_wait(env: &mut Environment, group: MutVoidPtr, _timeout: DispatchTime) -> i32 {
    loop {
        if state(env)
            .groups
            .get(&group)
            .is_none_or(|group| group.outstanding == 0)
        {
            return 0;
        }
        let position = state(env)
            .pending
            .iter()
            .position(|item| item.group == Some(group));
        let Some(position) = position else {
            return 1;
        };
        let item = state(env).pending.remove(position).unwrap();
        run_item(env, item);
    }
}

/// A dispatch source. Only timers exist.
struct Source {
    handler: Option<MutVoidPtr>,
    cancel_handler: Option<MutVoidPtr>,
    next_due: Option<Instant>,
    /// `None` for a timer that fires once.
    interval: Option<Duration>,
    suspended: bool,
    cancelled: bool,
}

fn run_due_sources(env: &mut Environment, now: Instant) {
    let due: Vec<(MutVoidPtr, MutVoidPtr)> = state(env)
        .sources
        .iter()
        .filter(|(_, source)| !source.suspended && !source.cancelled)
        .filter(|(_, source)| source.next_due.is_some_and(|due| due <= now))
        .filter_map(|(&object, source)| source.handler.map(|handler| (object, handler)))
        .collect();
    for (object, handler) in due {
        let source = state(env).sources.get_mut(&object).unwrap();
        source.next_due = match source.interval {
            Some(interval) => Some(source.next_due.unwrap().max(now - interval) + interval),
            None => None,
        };
        invoke_block(env, handler);
    }
}

fn next_source_due(env: &mut Environment) -> Option<Instant> {
    state(env)
        .sources
        .values()
        .filter(|source| !source.suspended && !source.cancelled && source.handler.is_some())
        .filter_map(|source| source.next_due)
        .min()
}

fn dispatch_source_create(
    env: &mut Environment,
    source_type: ConstVoidPtr,
    _handle: GuestUSize,
    _mask: GuestUSize,
    _queue: MutVoidPtr,
) -> MutVoidPtr {
    let timer = state(env).source_type_timer;
    assert_eq!(
        Some(source_type),
        timer,
        "Only timer dispatch sources exist"
    );
    let object = new_queue(env);
    state(env).sources.insert(
        object,
        Source {
            handler: None,
            cancel_handler: None,
            next_due: None,
            interval: None,
            suspended: true,
            cancelled: false,
        },
    );
    object
}

fn dispatch_source_set_timer(
    env: &mut Environment,
    source: MutVoidPtr,
    start: DispatchTime,
    interval: u64,
    _leeway: u64,
) {
    let next_due = instant_for(env, start);
    let interval = (interval != DISPATCH_TIME_FOREVER).then(|| Duration::from_nanos(interval));
    let source = state(env).sources.get_mut(&source).unwrap();
    source.next_due = next_due;
    source.interval = interval;
}

fn dispatch_source_set_event_handler(
    env: &mut Environment,
    source: MutVoidPtr,
    handler: MutVoidPtr,
) {
    let handler = (!handler.is_null()).then(|| block_copy(env, handler));
    let old = std::mem::replace(
        &mut state(env).sources.get_mut(&source).unwrap().handler,
        handler,
    );
    if let Some(old) = old {
        block_release(env, old);
    }
}

fn dispatch_source_set_cancel_handler(
    env: &mut Environment,
    source: MutVoidPtr,
    handler: MutVoidPtr,
) {
    let handler = (!handler.is_null()).then(|| block_copy(env, handler));
    let old = std::mem::replace(
        &mut state(env).sources.get_mut(&source).unwrap().cancel_handler,
        handler,
    );
    if let Some(old) = old {
        block_release(env, old);
    }
}

fn dispatch_source_cancel(env: &mut Environment, source: MutVoidPtr) {
    let source = state(env).sources.get_mut(&source).unwrap();
    if source.cancelled {
        return;
    }
    source.cancelled = true;
    if let Some(cancel_handler) = source.cancel_handler.take() {
        state(env).pending.push_back(Item {
            work: Work::Block(cancel_handler),
            group: None,
            due: None,
        });
    }
}

fn dispatch_source_testcancel(env: &mut Environment, source: MutVoidPtr) -> GuestUSize {
    state(env)
        .sources
        .get(&source)
        .is_some_and(|source| source.cancelled)
        .into()
}

fn dispatch_resume(env: &mut Environment, object: MutVoidPtr) {
    if let Some(source) = state(env).sources.get_mut(&object) {
        source.suspended = false;
    }
}

fn dispatch_suspend(env: &mut Environment, object: MutVoidPtr) {
    if let Some(source) = state(env).sources.get_mut(&object) {
        source.suspended = true;
    }
}

/// A semaphore is a libc semaphore in guest memory. Waiting on the main
/// thread first runs the work that is waiting there, since that is often what
/// will signal it.
fn dispatch_semaphore_create(env: &mut Environment, value: GuestISize) -> MutVoidPtr {
    if value < 0 {
        return MutVoidPtr::null();
    }
    let semaphore: MutPtr<sem_t> = env.mem.alloc(guest_size_of::<sem_t>()).cast();
    sem_init(env, semaphore, 0, value as u32);
    semaphore.cast()
}

fn dispatch_semaphore_signal(env: &mut Environment, semaphore: MutVoidPtr) -> GuestISize {
    sem_post(env, semaphore.cast());
    0
}

fn dispatch_semaphore_wait(
    env: &mut Environment,
    semaphore: MutVoidPtr,
    timeout: DispatchTime,
) -> GuestISize {
    loop {
        if env.sem_decrement(semaphore.cast(), false) {
            return 0;
        }
        if env.current_thread == 0 {
            if let Some(item) = state(env).pending.pop_front() {
                if item.due.is_none_or(|due| due <= env.clock.now()) {
                    run_item(env, item);
                    continue;
                }
                state(env).pending.push_front(item);
            }
        }
        if timeout != DISPATCH_TIME_FOREVER {
            return 1;
        }
        env.sem_decrement(semaphore.cast(), true);
        return 0;
    }
}

pub const CONSTANTS: ConstantExports = &[
    (
        "__dispatch_main_q",
        HostConstant::Custom(|env: &mut Environment| -> ConstVoidPtr {
            main_queue(env).cast_const()
        }),
    ),
    (
        "__dispatch_source_type_timer",
        HostConstant::Custom(|env: &mut Environment| -> ConstVoidPtr {
            let timer = env.mem.alloc(4).cast_const();
            state(env).source_type_timer = Some(timer);
            timer
        }),
    ),
    (
        "__dispatch_queue_attr_concurrent",
        HostConstant::Custom(|env: &mut Environment| -> ConstVoidPtr {
            env.mem.alloc(4).cast_const()
        }),
    ),
];

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(dispatch_time(_, _)),
    export_c_func!(dispatch_get_global_queue(_, _)),
    export_c_func!(dispatch_get_current_queue()),
    export_c_func!(dispatch_queue_create(_, _)),
    export_c_func!(dispatch_queue_get_label(_)),
    export_c_func!(dispatch_retain(_)),
    export_c_func!(dispatch_release(_)),
    export_c_func!(dispatch_set_target_queue(_, _)),
    export_c_func!(dispatch_async(_, _)),
    export_c_func!(dispatch_async_f(_, _, _)),
    export_c_func!(dispatch_sync(_, _)),
    export_c_func!(dispatch_sync_f(_, _, _)),
    export_c_func!(dispatch_after(_, _, _)),
    export_c_func!(dispatch_after_f(_, _, _, _)),
    export_c_func!(dispatch_once(_, _)),
    export_c_func!(dispatch_once_f(_, _, _)),
    export_c_func!(dispatch_group_create()),
    export_c_func!(dispatch_group_enter(_)),
    export_c_func!(dispatch_group_leave(_)),
    export_c_func!(dispatch_group_async(_, _, _)),
    export_c_func!(dispatch_group_notify(_, _, _)),
    export_c_func!(dispatch_group_wait(_, _)),
    export_c_func!(dispatch_source_create(_, _, _, _)),
    export_c_func!(dispatch_source_set_timer(_, _, _, _)),
    export_c_func!(dispatch_source_set_event_handler(_, _)),
    export_c_func!(dispatch_source_set_cancel_handler(_, _)),
    export_c_func!(dispatch_source_cancel(_)),
    export_c_func!(dispatch_source_testcancel(_)),
    export_c_func!(dispatch_resume(_)),
    export_c_func!(dispatch_suspend(_)),
    export_c_func!(dispatch_semaphore_create(_)),
    export_c_func!(dispatch_semaphore_signal(_)),
    export_c_func!(dispatch_semaphore_wait(_, _)),
];
