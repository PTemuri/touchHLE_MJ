/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `CFHTTPMessage`

use crate::abi::GuestFunction;
use crate::dyld::{export_c_func, ConstantExports, FunctionExports, HostConstant};
use crate::frameworks::core_foundation::cf_allocator::{kCFAllocatorDefault, CFAllocatorRef};
use crate::frameworks::core_foundation::cf_data::CFDataRef;
use crate::frameworks::core_foundation::cf_string::CFStringRef;
use crate::frameworks::core_foundation::cf_url::CFURLRef;
use crate::frameworks::core_foundation::{CFIndex, CFOptionFlags, CFTypeRef};
use crate::frameworks::foundation::ns_string;
use crate::mem::{MutVoidPtr, Ptr};
use crate::objc::msg;
use crate::Environment;

// Note: on iOS SDK side this type is defined as a pointer to an opaque struct
type CFHTTPMessageRef = CFTypeRef;
type CFReadStreamRef = CFTypeRef;

fn CFHTTPMessageCreateRequest(
    env: &mut Environment,
    allocator: CFAllocatorRef,
    request_method: CFStringRef,
    url: CFURLRef,
    http_version: CFStringRef,
) -> CFHTTPMessageRef {
    assert!(allocator == kCFAllocatorDefault || env.mem.read(allocator).is_system_default()); // unimplemented
    let url_desc = msg![env; url description];
    log!(
        "TODO: CFHTTPMessageCreateRequest({}, '{}', {}) -> NULL",
        ns_string::to_rust_string(env, request_method),
        ns_string::to_rust_string(env, url_desc),
        ns_string::to_rust_string(env, http_version),
    );
    Ptr::null()
}

fn CFHTTPMessageSetHeaderFieldValue(
    env: &mut Environment,
    message: CFHTTPMessageRef,
    header_field: CFStringRef,
    value: CFStringRef,
) {
    if !message.is_null() {
        todo!(
            "CFHTTPMessageSetHeaderFieldValue({:?}, {}, {})",
            message,
            ns_string::to_rust_string(env, header_field),
            ns_string::to_rust_string(env, value)
        );
    }
}

fn CFHTTPMessageSetBody(_env: &mut Environment, message: CFHTTPMessageRef, body_data: CFDataRef) {
    if !message.is_null() {
        todo!("CFHTTPMessageSetBody({:?}, {:?})", message, body_data);
    }
}

fn CFReadStreamCreateForHTTPRequest(
    env: &mut Environment,
    allocator: CFAllocatorRef,
    message: CFHTTPMessageRef,
) -> CFReadStreamRef {
    assert!(allocator == kCFAllocatorDefault || env.mem.read(allocator).is_system_default()); // unimplemented
    if !message.is_null() {
        todo!(
            "CFReadStreamCreateForHTTPRequest({:?}, {:?})",
            allocator,
            message,
        );
    }
    Ptr::null()
}

fn CFReadStreamSetProperty(
    env: &mut Environment,
    stream: CFReadStreamRef,
    property_name: CFStringRef,
    property_value: CFTypeRef,
) -> bool {
    if !stream.is_null() {
        log!(
            "TODO: CFReadStreamSetProperty({:?}, {}, {:?})",
            stream,
            ns_string::to_rust_string(env, property_name),
            property_value
        );
        return true;
    }
    false
}
fn CFReadStreamSetClient(
    _env: &mut Environment,
    stream: CFReadStreamRef,
    _stream_events: CFOptionFlags,
    _client_callback: GuestFunction, // TODO: CFReadStreamClientCallBack
    _client_context: MutVoidPtr,     // TODO: CFStreamClientContext *
) -> bool {
    !stream.is_null()
}

const kCFHTTPVersion1_0: &str = "kCFHTTPVersion1_0";
const kCFHTTPVersion1_1: &str = "kCFHTTPVersion1_1";

// TODO: move to correct location
const kCFStreamPropertySSLSettings: &str = "kCFStreamPropertySSLSettings";
const kCFStreamPropertyHTTPResponseHeader: &str = "kCFStreamPropertyHTTPResponseHeader";

type CFStreamErrorDomain = CFIndex;
const kCFStreamErrorDomainHTTP: CFStreamErrorDomain = 4;
const kCFStreamErrorDomainSOCKS: CFStreamErrorDomain = 5;
const kCFStreamErrorDomainSSL: CFStreamErrorDomain = 3;
const kCFStreamErrorDomainNetDB: CFStreamErrorDomain = 12;
const kCFStreamErrorDomainSystemConfiguration: CFStreamErrorDomain = 13;
const kCFStreamErrorDomainMach: CFStreamErrorDomain = 11;
const kCFStreamErrorDomainNetServices: CFStreamErrorDomain = 10;

pub const CONSTANTS: ConstantExports = &[
    (
        "_kCFStreamPropertyShouldCloseNativeSocket",
        HostConstant::NSString("kCFStreamPropertyShouldCloseNativeSocket"),
    ),
    (
        "_kCFStreamPropertySocketNativeHandle",
        HostConstant::NSString("kCFStreamPropertySocketNativeHandle"),
    ),
    (
        "_kCFStreamPropertyHTTPAttemptPersistentConnection",
        HostConstant::NSString("kCFStreamPropertyHTTPAttemptPersistentConnection"),
    ),
    (
        "_kCFStreamPropertyHTTPProxy",
        HostConstant::NSString("kCFStreamPropertyHTTPProxy"),
    ),
    (
        "_kCFStreamPropertyHTTPProxyHost",
        HostConstant::NSString("HTTPProxy"),
    ),
    (
        "_kCFStreamPropertyHTTPProxyPort",
        HostConstant::NSString("HTTPPort"),
    ),
    (
        "_kCFStreamPropertyHTTPSProxyHost",
        HostConstant::NSString("HTTPSProxy"),
    ),
    (
        "_kCFStreamPropertyHTTPSProxyPort",
        HostConstant::NSString("HTTPSPort"),
    ),
    (
        "_kCFStreamPropertySOCKSProxy",
        HostConstant::NSString("kCFStreamPropertySOCKSProxy"),
    ),
    (
        "_kCFStreamPropertySOCKSProxyHost",
        HostConstant::NSString("SOCKSProxy"),
    ),
    (
        "_kCFStreamPropertySOCKSProxyPort",
        HostConstant::NSString("SOCKSPort"),
    ),
    (
        "_kCFStreamPropertyHTTPRequestBytesWrittenCount",
        HostConstant::NSString("kCFStreamPropertyHTTPRequestBytesWrittenCount"),
    ),
    (
        "_kCFStreamSSLCertificates",
        HostConstant::NSString("kCFStreamSSLCertificates"),
    ),
    (
        "_kCFProxyAutoConfigurationURLKey",
        HostConstant::NSString("kCFProxyAutoConfigurationURLKey"),
    ),
    (
        "_kCFProxyHostNameKey",
        HostConstant::NSString("kCFProxyHostNameKey"),
    ),
    (
        "_kCFProxyPortNumberKey",
        HostConstant::NSString("kCFProxyPortNumberKey"),
    ),
    (
        "_kCFProxyTypeKey",
        HostConstant::NSString("kCFProxyTypeKey"),
    ),
    (
        "_kCFProxyTypeHTTP",
        HostConstant::NSString("kCFProxyTypeHTTP"),
    ),
    (
        "_kCFProxyTypeSOCKS",
        HostConstant::NSString("kCFProxyTypeSOCKS"),
    ),
    (
        "_kCFHTTPAuthenticationAccountDomain",
        HostConstant::NSString("kCFHTTPAuthenticationAccountDomain"),
    ),
    (
        "_kCFHTTPAuthenticationPassword",
        HostConstant::NSString("kCFHTTPAuthenticationPassword"),
    ),
    (
        "_kCFHTTPAuthenticationUsername",
        HostConstant::NSString("kCFHTTPAuthenticationUsername"),
    ),
    (
        "_kCFHTTPAuthenticationSchemeBasic",
        HostConstant::NSString("Basic"),
    ),
    (
        "_kCFHTTPAuthenticationSchemeNTLM",
        HostConstant::NSString("NTLM"),
    ),
    (
        "_kCFErrorDomainCFNetwork",
        HostConstant::NSString("kCFErrorDomainCFNetwork"),
    ),
    (
        "_kCFStreamErrorDomainHTTP",
        HostConstant::Custom(|env| {
            env.mem
                .alloc_and_write(kCFStreamErrorDomainHTTP)
                .cast_void()
                .cast_const()
        }),
    ),
    (
        "_kCFStreamErrorDomainSOCKS",
        HostConstant::Custom(|env| {
            env.mem
                .alloc_and_write(kCFStreamErrorDomainSOCKS)
                .cast_void()
                .cast_const()
        }),
    ),
    (
        "_kCFStreamErrorDomainSSL",
        HostConstant::Custom(|env| {
            env.mem
                .alloc_and_write(kCFStreamErrorDomainSSL)
                .cast_void()
                .cast_const()
        }),
    ),
    (
        "_kCFStreamErrorDomainNetDB",
        HostConstant::Custom(|env| {
            env.mem
                .alloc_and_write(kCFStreamErrorDomainNetDB)
                .cast_void()
                .cast_const()
        }),
    ),
    (
        "_kCFStreamErrorDomainSystemConfiguration",
        HostConstant::Custom(|env| {
            env.mem
                .alloc_and_write(kCFStreamErrorDomainSystemConfiguration)
                .cast_void()
                .cast_const()
        }),
    ),
    (
        "_kCFStreamErrorDomainMach",
        HostConstant::Custom(|env| {
            env.mem
                .alloc_and_write(kCFStreamErrorDomainMach)
                .cast_void()
                .cast_const()
        }),
    ),
    (
        "_kCFStreamErrorDomainNetServices",
        HostConstant::Custom(|env| {
            env.mem
                .alloc_and_write(kCFStreamErrorDomainNetServices)
                .cast_void()
                .cast_const()
        }),
    ),
    (
        "_kCFHTTPVersion1_0",
        HostConstant::NSString(kCFHTTPVersion1_0),
    ),
    (
        "_kCFHTTPVersion1_1",
        HostConstant::NSString(kCFHTTPVersion1_1),
    ),
    (
        "_kCFStreamPropertySSLSettings",
        HostConstant::NSString(kCFStreamPropertySSLSettings),
    ),
    (
        "_kCFStreamPropertyHTTPResponseHeader",
        HostConstant::NSString(kCFStreamPropertyHTTPResponseHeader),
    ),
    // TODO: move to correct location
    (
        "_kCFStreamSocketSecurityLevelNegotiatedSSL",
        HostConstant::NSString("kCFStreamSocketSecurityLevelNegotiatedSSL"),
    ),
    (
        "_kCFStreamSSLValidatesCertificateChain",
        HostConstant::NSString("kCFStreamSSLValidatesCertificateChain"),
    ),
    (
        "_kCFStreamSSLPeerName",
        HostConstant::NSString("kCFStreamSSLPeerName"),
    ),
    (
        "_kCFStreamSSLLevel",
        HostConstant::NSString("kCFStreamSSLLevel"),
    ),
    (
        "_kCFStreamSSLAllowsExpiredRoots",
        HostConstant::NSString("kCFStreamSSLAllowsExpiredRoots"),
    ),
    (
        "_kCFStreamSSLAllowsExpiredCertificates",
        HostConstant::NSString("_kCFStreamSSLAllowsExpiredCertificates"),
    ),
    (
        "_kCFStreamSSLAllowsAnyRoot",
        HostConstant::NSString("kCFStreamSSLAllowsAnyRoot"),
    ),
];

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(CFHTTPMessageCreateRequest(_, _, _, _)),
    export_c_func!(CFHTTPMessageSetHeaderFieldValue(_, _, _)),
    export_c_func!(CFHTTPMessageSetBody(_, _)),
    export_c_func!(CFReadStreamCreateForHTTPRequest(_, _)),
    // TODO: move to correct location
    export_c_func!(CFReadStreamSetProperty(_, _, _)),
    export_c_func!(CFReadStreamSetClient(_, _, _, _)),
];
