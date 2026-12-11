/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `NSURL`.

use super::ns_string::{from_rust_string, get_static_str, to_rust_string};
use super::NSUInteger;
use crate::fs::{GuestPath, GuestPathBuf};
use crate::mem::MutPtr;
use crate::objc::{
    autorelease, id, msg, msg_class, nil, objc_classes, release, retain, ClassExports, HostObject,
    NSZonePtr,
};
use crate::Environment;
use std::borrow::Cow;

/// It seems like there's two kinds of NSURLs: ones for file paths, and others.
/// So far only the former is implemented (TODO).
enum NSURLHostObject {
    /// This is a file URL. The NSString is a system path (no `file:///`).
    ///
    /// This is a wrapper around NSString so that conversions between NSURL
    /// and NSString, which happen often, can be simple and efficient.
    FileURL {
        ns_string: id,
        // Relative file URL save the working directory at the time of creation
        // At the moment, used in the description selector.
        working_directory: GuestPathBuf,
    },
    /// Non-file URL.
    OtherURL { ns_string: id },
}
impl HostObject for NSURLHostObject {}

/// The host and port of a URL like `scheme://user@host:port/path`.
fn url_host_and_port(url: &str) -> Option<(&str, Option<i32>)> {
    let (_, rest) = url.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next().unwrap();
    let host_and_port = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    let (host, port) = match host_and_port.strip_prefix('[') {
        Some(ipv6) => {
            let (host, after) = ipv6.split_once(']')?;
            (host, after.strip_prefix(':'))
        }
        None => match host_and_port.split_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (host_and_port, None),
        },
    };
    if host.is_empty() {
        return None;
    }
    Some((host, port.and_then(|port| port.parse().ok())))
}

/// The `user:password` part of a URL like `scheme://user:password@host/path`.
fn url_user_info(url: &str) -> Option<&str> {
    let (_, rest) = url.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next().unwrap();
    authority.rsplit_once('@').map(|(user_info, _)| user_info)
}

/// A part of a non-file URL as a new string, or nil.
fn url_part(env: &mut Environment, url: id, part: impl Fn(&str) -> Option<&str>) -> id {
    let NSURLHostObject::OtherURL { ns_string } = *env.objc.borrow(url) else {
        return nil;
    };
    let string = to_rust_string(env, ns_string);
    let Some(part) = part(&string) else {
        return nil;
    };
    let part = from_rust_string(env, part.to_string());
    autorelease(env, part)
}

fn url_path(url: &str) -> &str {
    let end = url.find(['?', '#']).unwrap_or(url.len());
    let url = &url[..end];
    let Some(scheme_end) = url.find(':') else {
        return url;
    };
    if url[..scheme_end].contains('/') {
        return url;
    }
    let rest = &url[scheme_end + 1..];
    match rest.strip_prefix("//") {
        Some(authority_and_path) => authority_and_path
            .find('/')
            .map_or("", |path_start| &authority_and_path[path_start..]),
        None => rest,
    }
}

fn percent_decode(string: &str) -> String {
    let bytes = string.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let escaped = (bytes[i] == b'%')
            .then(|| string.get(i + 1..i + 3))
            .flatten()
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        if let Some(byte) = escaped {
            decoded.push(byte);
            i += 3;
        } else {
            decoded.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation NSURL: NSObject

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = NSURLHostObject::FileURL { ns_string: nil, working_directory: env.fs.working_directory().into() };
    env.objc.alloc_object(this, Box::new(host_object), &mut env.mem)
}

+ (id)URLWithString:(id)url { // NSString*
    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithString:url];
    autorelease(env, new)
}

+ (id)fileURLWithPath:(id)path { // NSString*
    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initFileURLWithPath:path];
    autorelease(env, new)
}

+ (id)fileURLWithPath:(id)path // NSString*
          isDirectory:(bool)is_dir {
    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initFileURLWithPath:path isDirectory:is_dir];
    autorelease(env, new)
}

- (())dealloc {
    match *env.objc.borrow(this) {
        NSURLHostObject::FileURL { ns_string, .. } => release(env, ns_string),
        NSURLHostObject::OtherURL { ns_string } => release(env, ns_string),
    }
    env.objc.dealloc_object(this, &mut env.mem)
}

// NSCopying implementation
- (id)copyWithZone:(NSZonePtr)_zone {
    retain(env, this)
}

- (id)initFileURLWithPath:(id)path { // NSString*
    // FIXME: this should guess whether the path is a directory
    msg![env; this initFileURLWithPath:path isDirectory:false]
}

- (id)initFileURLWithPath:(id)path // NSString*
              isDirectory:(bool)_is_dir {
    // FIXME: this does not resolve relative paths to be absolute!
    // TODO: this does not strip the file:/// prefix!
    assert!(!to_rust_string(env, path).starts_with("file:"));
    let path = msg![env; path stringByExpandingTildeInPath];
    let path: id = msg![env; path copy];
    *env.objc.borrow_mut(this) = NSURLHostObject::FileURL { ns_string: path, working_directory: env.fs.working_directory().into() };
    this
}

- (id)initWithString:(id)url { // NSString*
    if url == nil {
        return nil;
    }

    // FIXME: this should parse the URL
    assert!(!to_rust_string(env, url).starts_with("file:")); // TODO
    let url: id = msg![env; url copy];
    *env.objc.borrow_mut(this) = NSURLHostObject::OtherURL { ns_string: url };
    this
}

- (bool)isFileURL {
    match env.objc.borrow(this) {
        NSURLHostObject::FileURL { .. } => true,
        NSURLHostObject::OtherURL { .. } => false,
    }
}

- (id)description {
    match env.objc.borrow(this) {
        NSURLHostObject::FileURL { ns_string, working_directory } => {
            let working_directory = working_directory.as_str().to_string();
            let mut description = to_rust_string(env, *ns_string).to_string().clone();
            if !description.starts_with('/') {
                description = format!("{} -- file://localhost{}", description.trim_start_matches("./"), working_directory );
            }
            let desc = from_rust_string(env, description);
            autorelease(env, desc)
        },
        NSURLHostObject::OtherURL { ns_string } => *ns_string,
    }
}

- (id)path {
    match *env.objc.borrow(this) {
        NSURLHostObject::FileURL { ns_string, .. } => ns_string,
        NSURLHostObject::OtherURL { ns_string } => {
            // TODO: Avoid copy.
            let url = to_rust_string(env, ns_string);
            let path = percent_decode(url_path(&url));
            let path = from_rust_string(env, path);
            autorelease(env, path)
        },
    }
}

- (id)relativePath {
    // FIXME: don't assume URL is already absolute
    msg![env; this path]
}

- (id)scheme {
    match *env.objc.borrow(this) {
        NSURLHostObject::FileURL { .. } => get_static_str(env, "file"),
        NSURLHostObject::OtherURL { ns_string } => {
            let url = to_rust_string(env, ns_string);
            let Some((scheme, _)) = url.split_once(':') else {
                return nil;
            };
            let scheme = from_rust_string(env, scheme.to_string());
            autorelease(env, scheme)
        },
    }
}

- (id)host {
    let NSURLHostObject::OtherURL { ns_string } = *env.objc.borrow(this) else {
        return nil;
    };
    let url = to_rust_string(env, ns_string);
    let Some((host, _)) = url_host_and_port(&url) else {
        return nil;
    };
    let host = from_rust_string(env, host.to_string());
    autorelease(env, host)
}

- (id)port { // NSNumber *
    let NSURLHostObject::OtherURL { ns_string } = *env.objc.borrow(this) else {
        return nil;
    };
    let url = to_rust_string(env, ns_string);
    let Some((_, Some(port))) = url_host_and_port(&url) else {
        return nil;
    };
    msg_class![env; NSNumber numberWithInt:port]
}

- (id)query {
    url_part(env, this, |url| {
        let before_fragment = url.split('#').next().unwrap();
        before_fragment.split_once('?').map(|(_, query)| query)
    })
}

- (id)fragment {
    url_part(env, this, |url| url.split_once('#').map(|(_, fragment)| fragment))
}

- (id)user {
    url_part(env, this, |url| url_user_info(url).map(|info| info.split(':').next().unwrap()))
}

- (id)password {
    url_part(env, this, |url| url_user_info(url)?.split_once(':').map(|(_, password)| password))
}

- (id)resourceSpecifier {
    url_part(env, this, |url| url.split_once(':').map(|(_, rest)| rest))
}

- (id)lastPathComponent {
    let path: id = msg![env; this path];
    msg![env; path lastPathComponent]
}

- (id)pathExtension {
    let path: id = msg![env; this path];
    msg![env; path pathExtension]
}

- (id)absoluteString {
    match *env.objc.borrow(this) {
        // FIXME: don't assume URL is already absolute
        NSURLHostObject::FileURL { ns_string, .. } => ns_string,
        NSURLHostObject::OtherURL { ns_string } => {
            // TODO: full RFC 1808 resolution
            assert!(to_rust_string(env, ns_string).starts_with("http"));
            ns_string
        },
    }
}

- (id)standardizedURL {
    // TODO: resolve "." and ".." path components
    this
}

- (id)absoluteURL {
    // FIXME: don't assume URL is already absolute
    let &NSURLHostObject::OtherURL { .. } = env.objc.borrow(this) else {
        unimplemented!(); // TODO
    };
    this
}

- (bool)getFileSystemRepresentation:(MutPtr<u8>)buffer
                          maxLength:(NSUInteger)buffer_size {
    let &NSURLHostObject::FileURL { ns_string, .. } = env.objc.borrow(this) else {
        unimplemented!(); // TODO
    };
    msg![env; ns_string getFileSystemRepresentation:buffer maxLength:buffer_size]
}

- (id)URLByAppendingPathComponent:(id)path_component { // NSString *
    let NSURLHostObject::OtherURL { ns_string } = *env.objc.borrow(this) else {
        return msg![env; this URLByAppendingPathComponent:path_component isDirectory:false];
    };
    let url = to_rust_string(env, ns_string);
    let component = to_rust_string(env, path_component);
    let end = url.find(['?', '#']).unwrap_or(url.len());
    let (base, rest) = url.split_at(end);
    let separator = if base.ends_with('/') { "" } else { "/" };
    let new = format!("{}{}{}{}", base, separator, component.trim_start_matches('/'), rest);
    let new = from_rust_string(env, new);
    msg_class![env; NSURL URLWithString:new]
}

- (id)URLByAppendingPathComponent:(id)path_component // NSString *
                      isDirectory:(bool)is_directory {
    let &NSURLHostObject::FileURL { ns_string, .. } = env.objc.borrow(this) else {
        unimplemented!(); // TODO
    };
    let mut path: id = msg![env; ns_string stringByAppendingPathComponent:path_component];
    if is_directory {
        path = msg![env; path stringByAppendingString:(get_static_str(env, "/"))];
    }
    msg_class![env; NSURL fileURLWithPath:path]
}

- (id)URLByDeletingLastPathComponent {
    let &NSURLHostObject::FileURL { ns_string, .. } = env.objc.borrow(this) else {
        unimplemented!(); // TODO
    };
    let path: id = msg![env; ns_string stringByDeletingLastPathComponent];
    msg_class![env; NSURL fileURLWithPath:path]
}

// TODO: more constructors, more accessors

@end

// A caching layer a top of NSURL, it's OK to stub
// as we don't have yet a networking support
@implementation NSURLCache: NSObject
+ (id)sharedURLCache {
    // TODO
    nil
}
+ (())setSharedURLCache:(id)_cache {}

- (id)initWithMemoryCapacity:(NSUInteger)_memory_capacity
                diskCapacity:(NSUInteger)_disk_capacity
                    diskPath:(id)_path {
    this
}
@end

};

/// Shortcut for host code, provides a view of a URL as a path.
/// TODO: Try to avoid allocating a new GuestPathBuf in more cases.
pub fn to_rust_path(env: &mut Environment, url: id) -> Cow<'static, GuestPath> {
    let path_string: id = msg![env; url path];

    match to_rust_string(env, path_string) {
        Cow::Borrowed(path) => Cow::Borrowed(path.as_ref()),
        Cow::Owned(path_buf) => Cow::Owned(path_buf.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::{percent_decode, url_path};

    #[test]
    fn test_url_path() {
        assert_eq!(url_path("/a/b"), "/a/b");
        assert_eq!(url_path("a/b:c"), "a/b:c");
        assert_eq!(url_path("http://example.com"), "");
        assert_eq!(url_path("http://example.com:80/a/b?c=/d#e"), "/a/b");
        assert_eq!(url_path("mailto:someone"), "someone");
        assert_eq!(percent_decode("/a%20b%2Fc%"), "/a b/c%");
    }
}
