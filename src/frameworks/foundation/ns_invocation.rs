/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `NSInvocation`.

use crate::abi::{extend_stack_for_args, write_next_arg, GuestArg};
use crate::cpu::Cpu;
use crate::frameworks::foundation::{NSInteger, NSUInteger};
use crate::libc::string::strdup;
use crate::mem::{ConstPtr, MutPtr, MutVoidPtr};
use crate::msg;
use crate::objc::{
    autorelease, id, msg_send, nil, objc_classes, objc_msgSend, release, retain,
    send_from_registers, Class, ClassExports, HostObject, SEL,
};
use crate::Environment;

/// How many words of the stack a forwarded message keeps, beyond the four
/// arguments that go in registers.
const FORWARDED_STACK_WORDS: u32 = 8;

/// A message that its receiver forwards: the registers and stack words it
/// was sent with, and the result once it has been invoked.
struct Forwarded {
    stret: bool,
    registers: [u32; 4],
    stack: Vec<u32>,
    result: [u32; 2],
}

struct NSInvocationHostObject {
    /// `NSMethodSignature *`
    sig: id,
    /// Argument type strings resolved from `sig` at creation time
    argument_types: Vec<String>,
    target: id,
    selector: Option<SEL>,
    /// Per-slot owned buffer for each argument.
    /// Option denotes if argument was set with `setArgument:atIndex:`
    arguments: Vec<Option<MutVoidPtr>>,
    arguments_retained: bool,
    /// Objects retained by `retainArguments`
    retained_objects: Vec<id>,
    /// C string copies made by `retainArguments`
    copied_strings: Vec<MutPtr<u8>>,
    forwarded: Option<Forwarded>,
}
impl HostObject for NSInvocationHostObject {}

macro_rules! with_argument_type {
    ($arg_type:expr, $with:ident) => {
        match $arg_type {
            "c" | "C" | "B" => $with!(u8),
            "s" | "S" => $with!(u16),
            "i" | "I" | "l" | "L" => $with!(u32),
            "q" | "Q" => $with!(u64),
            "f" => $with!(f32),
            "d" => $with!(f64),
            "@" | "#" => $with!(id),
            ":" => $with!(ConstPtr<u8>),
            "*" => $with!(MutPtr<u8>),
            pointer if pointer.starts_with('^') => $with!(MutVoidPtr),
            other => unimplemented!("unhandled argument type {other}"),
        }
    };
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation NSInvocation: NSObject

+ (id)invocationWithMethodSignature:(id)sig { // NSMethodSignature *
    retain(env, sig);
    let num_of_args: NSUInteger = msg![env; sig numberOfArguments];
    let mut argument_types: Vec<String> = Vec::with_capacity(num_of_args as usize);
    for i in 0..num_of_args {
        let type_ptr: ConstPtr<u8> = msg![env; sig getArgumentTypeAtIndex:i];
        argument_types.push(env.mem.cstr_at_utf8(type_ptr).unwrap().to_string());
    }
    let host_object = Box::new(NSInvocationHostObject {
        sig,
        argument_types,
        target: nil,
        selector: None,
        arguments: vec![None; num_of_args as usize],
        arguments_retained: false,
        retained_objects: Vec::new(),
        copied_strings: Vec::new(),
        forwarded: None,
    });
    let res = env.objc.alloc_object(this, host_object, &mut env.mem);
    autorelease(env, res)
}

- (id)target {
    env.objc.borrow::<NSInvocationHostObject>(this).target
}
- (())setTarget:(id)target {
    let old_target = env.objc.borrow::<NSInvocationHostObject>(this).target;
    let arguments_retained = env.objc.borrow::<NSInvocationHostObject>(this).arguments_retained;
    env.objc.borrow_mut::<NSInvocationHostObject>(this).target = target;
    if arguments_retained {
        retain(env, target);
        release(env, old_target);
    }
}

- (SEL)selector {
    env.objc.borrow::<NSInvocationHostObject>(this).selector.unwrap()
}

- (())setSelector:(SEL)selector {
    assert!(env.objc.borrow_mut::<NSInvocationHostObject>(this).selector.is_none()); // TODO
    env.objc.borrow_mut::<NSInvocationHostObject>(this).selector = Some(selector);
}

- (())retainArguments {
    // TODO: handle return val
    // TODO: copy blocks
    assert!(!env.objc.borrow::<NSInvocationHostObject>(this).arguments_retained); // TODO

    let target = env.objc.borrow::<NSInvocationHostObject>(this).target;
    retain(env, target);

    let mut retained_objects: Vec<id> = Vec::new();
    let mut copied_strings: Vec<MutPtr<u8>> = Vec::new();

    // Skip index 0 (self) and 1 (SEL): handled via target/selector fields.
    let num_of_args = env.objc.borrow::<NSInvocationHostObject>(this).argument_types.len();
    for i in 2..num_of_args {
        let host = env.objc.borrow::<NSInvocationHostObject>(this);
        let Some(arg_loc) = host.arguments[i] else { continue };
        match host.argument_types[i].as_str() {
            "@" => {
                let obj: id = env.mem.read(arg_loc.cast().cast_const());
                retain(env, obj);
                retained_objects.push(obj);
            }
            "*" => {
                let str: MutPtr<u8> = env.mem.read(arg_loc.cast().cast_const());
                let str_copy = strdup(env, str.cast_const());
                env.mem.write(arg_loc.cast(), str_copy);
                copied_strings.push(str_copy);
            }
            _ => {}
        }
    }

    let host = env.objc.borrow_mut::<NSInvocationHostObject>(this);
    host.retained_objects = retained_objects;
    host.copied_strings = copied_strings;
    host.arguments_retained = true;
}

- (())setArgument:(MutVoidPtr)arg_loc
          atIndex:(NSInteger)idx {
    let &NSInvocationHostObject {
        ref arguments,
        arguments_retained,
        ..
    } = env.objc.borrow::<NSInvocationHostObject>(this);

    // 0 and 1 are reserved for `self` and `_cmd`
    // TODO: can they be set too?
    assert!(1 < idx && idx < arguments.len() as NSInteger);

    if let Some(prev_arg) = arguments[idx as usize] {
        env.mem.free(prev_arg.cast());
    }

    let argument_types: &Vec<String> = env.objc.borrow::<NSInvocationHostObject>(this).argument_types.as_ref();
    let arg_type = argument_types.get(idx as usize).unwrap();
    if arg_type == "@" || arg_type == "*" {
        assert!(!arguments_retained); // TODO
    }
    macro_rules! copy_argument {
        ($type:ty) => {{
            let arg_loc: MutPtr<$type> = arg_loc.cast();
            let arg = env.mem.read(arg_loc);
            env.mem.alloc_and_write(arg).cast()
        }};
    }
    let new: MutVoidPtr = with_argument_type!(arg_type.as_str(), copy_argument);

    env.objc.borrow_mut::<NSInvocationHostObject>(this).arguments[idx as usize] = Some(new);
}

- (())invokeWithTarget:(id)target {
    () = msg![env; this setTarget:target];
    () = msg![env; this invoke];
}

- (())invoke {
    if env.objc.borrow::<NSInvocationHostObject>(this).forwarded.is_some() {
        invoke_forwarded(env, this);
        return;
    }
    // Safeguard: all arguments must be set (except first two)
    let arguments: &Vec<Option<MutVoidPtr>> = env.objc.borrow::<NSInvocationHostObject>(this).arguments.as_ref();
    let set_count = arguments.iter().flatten().count();
    let all_count = arguments.len();
    assert_eq!(set_count + 2, all_count);

    let sig = env.objc.borrow::<NSInvocationHostObject>(this).sig;
    let ret_type: ConstPtr<u8> = msg![env; sig methodReturnType];
    assert!(env.mem.read(ret_type) == b'v'); // TODO

    // `call_from_host` re-use
    // TODO: retval_ptr
    // TODO: cross check against frame length from NSMethodSignature
    let mut reg_count = 0;
    let argument_types: &Vec<String> = env.objc.borrow::<NSInvocationHostObject>(this).argument_types.as_ref();
    macro_rules! reg_count {
        ($type:ty) => {
            <$type as GuestArg>::REG_COUNT
        };
    }
    for arg_type in argument_types.iter() {
        reg_count += with_argument_type!(arg_type.as_str(), reg_count);
    }
    let regs = env.cpu.regs_mut();
    let old_sp = extend_stack_for_args(
        reg_count,
        regs,
    );

    let arguments: &Vec<Option<MutVoidPtr>> = env.objc.borrow::<NSInvocationHostObject>(this).arguments.as_ref();
    let mut reg_offset = 0;
    for i in 0..arguments.len() {
        // TODO: do not handle target and sel as special cases
        if i == 0 {
            assert!(argument_types[i] == "@");
            // target
            let target = env.objc.borrow::<NSInvocationHostObject>(this).target;
            let regs = env.cpu.regs_mut();
            write_next_arg::<id>(&mut reg_offset, regs, &mut env.mem, target);
            continue;
        }
        if i == 1 {
            assert!(argument_types[i] == ":");
            // selector
            let selector = env.objc.borrow::<NSInvocationHostObject>(this).selector.unwrap();
            let regs = env.cpu.regs_mut();
            write_next_arg::<SEL>(&mut reg_offset, regs, &mut env.mem, selector);
            continue;
        }
        let arg_slot = arguments[i].unwrap();
        macro_rules! write_argument {
            ($type:ty) => {{
                let arg: ConstPtr<$type> = arg_slot.cast().cast_const();
                let arg_val = env.mem.read(arg);
                let regs = env.cpu.regs_mut();
                write_next_arg::<$type>(&mut reg_offset, regs, &mut env.mem, arg_val);
            }};
        }
        with_argument_type!(argument_types[i].as_str(), write_argument);
    }

    // actual invocation
    let &NSInvocationHostObject { target, selector, .. } = env.objc.borrow::<NSInvocationHostObject>(this);
    objc_msgSend(env, target, selector.unwrap());

    let regs = env.cpu.regs_mut(); // re-borrow
    regs[Cpu::SP] = old_sp;
    // TODO: non-void return
}

- (())dealloc {
    let &NSInvocationHostObject { sig, target, arguments_retained, .. } = env.objc.borrow::<NSInvocationHostObject>(this);
    release(env, sig);
    if arguments_retained {
        release(env, target);
        let retained_objects = std::mem::take(
            &mut env.objc.borrow_mut::<NSInvocationHostObject>(this).retained_objects
        );
        for obj in retained_objects {
            release(env, obj);
        }
        let copied_strings = std::mem::take(
            &mut env.objc.borrow_mut::<NSInvocationHostObject>(this).copied_strings
        );
        for s in copied_strings {
            env.mem.free(s.cast());
        }
    } else {
        assert!(env.objc.borrow::<NSInvocationHostObject>(this).retained_objects.is_empty());
        assert!(env.objc.borrow::<NSInvocationHostObject>(this).copied_strings.is_empty());
    }
    for ptr in env.objc.borrow::<NSInvocationHostObject>(this).arguments.iter().flatten() {
        env.mem.free(ptr.cast());
    }
    env.objc.dealloc_object(this, &mut env.mem)
}

@end

};

/// Hand a message that `receiver`'s class does not implement to its
/// `forwardInvocation:` method, if it has one. The registers then hold the
/// result. Returns [false] if the class does not forward messages.
pub fn forward(env: &mut Environment, receiver: id, selector: SEL, class: Class) -> bool {
    let Some(forward_selector) = env.objc.lookup_selector("forwardInvocation:") else {
        return false;
    };
    if !env.objc.class_has_method(class, forward_selector) {
        return false;
    }
    let regs = env.cpu.regs();
    let stret =
        !(regs[0] == receiver.to_bits() && <SEL as GuestArg>::from_regs(&regs[1..2]) == selector);
    let registers = [regs[0], regs[1], regs[2], regs[3]];
    let stack_pointer = regs[Cpu::SP];
    let stack = (0..FORWARDED_STACK_WORDS)
        .map(|index| {
            env.mem
                .read(ConstPtr::<u32>::from_bits(stack_pointer + index * 4))
        })
        .collect();
    log_dbg!(
        "Forwarding {} sent to {:?}",
        selector.as_str(&env.mem),
        receiver
    );

    let invocation_class = env.objc.get_known_class("NSInvocation", &mut env.mem);
    let host_object = Box::new(NSInvocationHostObject {
        sig: nil,
        argument_types: Vec::new(),
        target: nil,
        selector: Some(selector),
        arguments: Vec::new(),
        arguments_retained: false,
        retained_objects: Vec::new(),
        copied_strings: Vec::new(),
        forwarded: Some(Forwarded {
            stret,
            registers,
            stack,
            result: [0, 0],
        }),
    });
    let invocation = env
        .objc
        .alloc_object(invocation_class, host_object, &mut env.mem);
    () = msg_send(env, (receiver, forward_selector, invocation));
    let result = env
        .objc
        .borrow::<NSInvocationHostObject>(invocation)
        .forwarded
        .as_ref()
        .unwrap()
        .result;
    release(env, invocation);
    let regs = env.cpu.regs_mut();
    regs[0] = result[0];
    regs[1] = result[1];
    true
}

fn invoke_forwarded(env: &mut Environment, invocation: id) {
    let host = env.objc.borrow::<NSInvocationHostObject>(invocation);
    let target = host.target;
    let forwarded = host.forwarded.as_ref().unwrap();
    let stret = forwarded.stret;
    let mut registers = forwarded.registers;
    let stack = forwarded.stack.clone();
    registers[usize::from(stret)] = target.to_bits();

    let old_stack_pointer = env.cpu.regs()[Cpu::SP];
    let stack_pointer = old_stack_pointer - FORWARDED_STACK_WORDS * 4;
    for (index, &word) in stack.iter().enumerate() {
        env.mem.write(
            MutPtr::<u32>::from_bits(stack_pointer + index as u32 * 4),
            word,
        );
    }
    let regs = env.cpu.regs_mut();
    regs[Cpu::SP] = stack_pointer;
    regs[0..4].copy_from_slice(&registers);
    send_from_registers(env, stret);
    let regs = env.cpu.regs_mut();
    let result = [regs[0], regs[1]];
    regs[Cpu::SP] = old_stack_pointer;
    env.objc
        .borrow_mut::<NSInvocationHostObject>(invocation)
        .forwarded
        .as_mut()
        .unwrap()
        .result = result;
}
