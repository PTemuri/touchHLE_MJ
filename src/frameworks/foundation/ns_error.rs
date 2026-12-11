/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */

use crate::dyld::{ConstantExports, HostConstant};
use crate::frameworks::foundation::{ns_string, NSInteger};
use crate::objc::{
    autorelease, id, msg, nil, objc_classes, release, retain, ClassExports, HostObject, NSZonePtr,
};

/// `NSString*`
pub type NSErrorDomain = id;

pub const NSCocoaErrorDomain: &str = "NSCocoaErrorDomain";
pub const NSOSStatusErrorDomain: &str = "NSOSStatusErrorDomain";

const NSLocalizedDescriptionKey: &str = "NSLocalizedDescriptionKey";
const NSLocalizedFailureReasonErrorKey: &str = "NSLocalizedFailureReasonErrorKey";

pub const NSFileReadNoSuchFileError: NSInteger = 260;

struct ErrorHostObject {
    domain: NSErrorDomain,
    code: NSInteger,
    user_info: id,
}
impl HostObject for ErrorHostObject {}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

// TODO: Return errors in all methods that are supposed to do it.
@implementation NSError: NSObject

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = Box::new(ErrorHostObject {
        domain: nil,
        code: 0,
        user_info: nil
    });
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

+ (id)errorWithDomain:(NSErrorDomain)domain
                 code:(NSInteger)code
             userInfo:(id)user_info {
    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithDomain:domain code:code userInfo:user_info];
    autorelease(env, new)
}

- (id)initWithDomain:(NSErrorDomain)domain
                code:(NSInteger)code
            userInfo:(id)user_info {
    retain(env, domain);
    retain(env, user_info);
    let host_object = env.objc.borrow_mut::<ErrorHostObject>(this);
    host_object.domain = domain;
    host_object.code = code;
    host_object.user_info = user_info;
    this
}

- (id)localizedDescription {
    let user_info =  env.objc.borrow::<ErrorHostObject>(this).user_info;
    let key = ns_string::get_static_str(env, NSLocalizedDescriptionKey);
    let localized = msg![env; user_info objectForKey:key];
    if localized != nil {
        return localized;
    }
    let &ErrorHostObject{ domain, code, .. } = env.objc.borrow(this);
    let domain = ns_string::to_rust_string(env, domain);
    let error_str = format!("Error Domain={} Code={}", domain, code);
    // TODO: cache the result?
    let res = ns_string::from_rust_string(env, error_str);
    autorelease(env, res)
}

- (id)localizedFailureReason {
    let user_info =  env.objc.borrow::<ErrorHostObject>(this).user_info;
    let key = ns_string::get_static_str(env, NSLocalizedFailureReasonErrorKey);
    msg![env; user_info objectForKey:key]
}

- (())dealloc {
    let &ErrorHostObject{ domain, user_info, .. } = env.objc.borrow(this);
    release(env, domain);
    release(env, user_info);

    env.objc.dealloc_object(this, &mut env.mem);
}

- (NSInteger)code {
    env.objc.borrow::<ErrorHostObject>(this).code
}

- (id)domain {
    env.objc.borrow::<ErrorHostObject>(this).domain
}

- (id)userInfo {
    env.objc.borrow::<ErrorHostObject>(this).user_info
}

- (id)description {
    let &ErrorHostObject{ domain, code, user_info } = env.objc.borrow(this);
    let domain = ns_string::to_rust_string(env, domain);
    let user_info_description: id = msg![env; user_info description];
    let description = if user_info_description == nil {
        format!("Error Domain={} Code={}", domain, code)
    } else {
        let user_info_description = ns_string::to_rust_string(env, user_info_description);
        format!("Error Domain={} Code={} UserInfo={}", domain, code, user_info_description)
    };
    let res = ns_string::from_rust_string(env, description);
    autorelease(env, res)
}

@end

};

pub const CONSTANTS: ConstantExports = &[
    (
        "_NSURLErrorDomain",
        HostConstant::NSString("NSURLErrorDomain"),
    ),
    (
        "_NSPOSIXErrorDomain",
        HostConstant::NSString("NSPOSIXErrorDomain"),
    ),
    (
        "_NSMachErrorDomain",
        HostConstant::NSString("NSMachErrorDomain"),
    ),
    (
        "_NSUnderlyingErrorKey",
        HostConstant::NSString("NSUnderlyingError"),
    ),
    (
        "_NSURLErrorFailingURLStringErrorKey",
        HostConstant::NSString("NSErrorFailingURLStringKey"),
    ),
    ("_NSHTTPCookieDomain", HostConstant::NSString("Domain")),
    ("_NSHTTPCookieExpires", HostConstant::NSString("Expires")),
    ("_NSHTTPCookieName", HostConstant::NSString("Name")),
    ("_NSHTTPCookiePath", HostConstant::NSString("Path")),
    ("_NSHTTPCookieValue", HostConstant::NSString("Value")),
    (
        "_NSURLAuthenticationMethodDefault",
        HostConstant::NSString("NSURLAuthenticationMethodDefault"),
    ),
    (
        "_NSURLAuthenticationMethodServerTrust",
        HostConstant::NSString("NSURLAuthenticationMethodServerTrust"),
    ),
    (
        "_NSURLProtectionSpaceHTTPProxy",
        HostConstant::NSString("NSURLProtectionSpaceHTTPProxy"),
    ),
    (
        "_NSLocalizedDescriptionKey",
        HostConstant::NSString(NSLocalizedDescriptionKey),
    ),
    (
        "_NSLocalizedFailureReasonErrorKey",
        HostConstant::NSString(NSLocalizedFailureReasonErrorKey),
    ),
    (
        "_NSCocoaErrorDomain",
        HostConstant::NSString(NSCocoaErrorDomain),
    ),
    (
        "_NSOSStatusErrorDomain",
        HostConstant::NSString(NSOSStatusErrorDomain),
    ),
    (
        "_NSLocalizedRecoverySuggestionErrorKey",
        HostConstant::NSString("NSLocalizedRecoverySuggestionErrorKey"),
    ),
    (
        "_NSURLErrorFailingURLErrorKey",
        HostConstant::NSString("NSURLErrorFailingURLErrorKey"),
    ),
    (
        "_NSURLAuthenticationMethodClientCertificate",
        HostConstant::NSString("NSURLAuthenticationMethodClientCertificate"),
    ),
    (
        "_NSURLIsExcludedFromBackupKey",
        HostConstant::NSString("NSURLIsExcludedFromBackupKey"),
    ),
    (
        "_NSStreamDataWrittenToMemoryStreamKey",
        HostConstant::NSString("NSStreamDataWrittenToMemoryStreamKey"),
    ),
    (
        "_NSStreamFileCurrentOffsetKey",
        HostConstant::NSString("NSStreamFileCurrentOffsetKey"),
    ),
    (
        "_NSFileProtectionKey",
        HostConstant::NSString("NSFileProtectionKey"),
    ),
    (
        "_NSFileProtectionNone",
        HostConstant::NSString("NSFileProtectionNone"),
    ),
    (
        "_NSFileProtectionComplete",
        HostConstant::NSString("NSFileProtectionComplete"),
    ),
    ("_NSFontAttributeName", HostConstant::NSString("NSFont")),
    (
        "_NSForegroundColorAttributeName",
        HostConstant::NSString("NSColor"),
    ),
    (
        "_NSParagraphStyleAttributeName",
        HostConstant::NSString("NSParagraphStyle"),
    ),
    ("_NSShadowAttributeName", HostConstant::NSString("NSShadow")),
    ("_NSKeyValueChangeKindKey", HostConstant::NSString("kind")),
    ("_NSKeyValueChangeNewKey", HostConstant::NSString("new")),
    ("_NSKeyValueChangeOldKey", HostConstant::NSString("old")),
    (
        "_NSKeyValueChangeNotificationIsPriorKey",
        HostConstant::NSString("notificationIsPrior"),
    ),
    (
        "_NSLocaleGroupingSeparator",
        HostConstant::NSString("grouping"),
    ),
    (
        "_NSURLCreationDateKey",
        HostConstant::NSString("NSURLCreationDateKey"),
    ),
    (
        "_NSURLLocalizedNameKey",
        HostConstant::NSString("NSURLLocalizedNameKey"),
    ),
    (
        "_NSURLLocalizedTypeDescriptionKey",
        HostConstant::NSString("NSURLLocalizedTypeDescriptionKey"),
    ),
    (
        "_NSFoundationVersionNumber",
        // iOS 5.0, the oldest version 21.0.4 runs on.
        HostConstant::Custom(|env| env.mem.alloc_and_write(881.0f64).cast().cast_const()),
    ),
];
