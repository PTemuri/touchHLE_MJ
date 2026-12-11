/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! CommonCrypto and friends

#![allow(non_upper_case_globals)]

use crate::dyld::FunctionExports;
use crate::mem::{ConstVoidPtr, GuestUSize, MutPtr, MutVoidPtr};
use crate::{export_c_func, Environment};
use aes::cipher::{BlockCipherDecrypt, BlockCipherEncrypt, KeyInit};
use md5::Md5;
use sha1::Sha1;
use sha2::{Digest, Sha256, Sha384, Sha512};
use std::collections::HashMap;

// TODO: struct definition
#[allow(non_camel_case_types)]
struct CC_MD5_CTX {}

#[derive(Default)]
pub struct State {
    md5_contexts: HashMap<MutPtr<CC_MD5_CTX>, Md5>,
    sha1_contexts: HashMap<MutVoidPtr, Sha1>,
    hmac_contexts: HashMap<MutVoidPtr, HmacContext>,
}

struct HmacContext {
    algorithm: CCHmacAlgorithm,
    key: Vec<u8>,
    data: Vec<u8>,
}
impl State {
    fn get_mut(env: &mut Environment) -> &mut Self {
        &mut env.libc_state.crypto
    }
}

/// The bytes a function was given. C allows a null pointer with a length of
/// zero, as NSData gives for empty data.
fn input(env: &Environment, data: ConstVoidPtr, len: GuestUSize) -> Vec<u8> {
    if len == 0 {
        Vec::new()
    } else {
        env.mem.bytes_at(data.cast(), len).to_vec()
    }
}

fn CC_MD5_Init(env: &mut Environment, ctx: MutPtr<CC_MD5_CTX>) -> i32 {
    log_once!("Warning: CC_MD5_Init doesn't update side effects! (internal changes to CC_MD5_CTX are not done)");
    assert!(!State::get_mut(env).md5_contexts.contains_key(&ctx));
    State::get_mut(env).md5_contexts.insert(ctx, Md5::new());
    1 // success
}

fn CC_MD5_Update(
    env: &mut Environment,
    ctx: MutPtr<CC_MD5_CTX>,
    data: ConstVoidPtr,
    len: u32,
) -> i32 {
    log_once!("Warning: CC_MD5_Update doesn't update side effects! (internal changes to CC_MD5_CTX are not done)");
    let data = input(env, data, len);
    let hasher = env.libc_state.crypto.md5_contexts.get_mut(&ctx).unwrap();
    hasher.update(data);
    1 // success
}

fn CC_MD5_Final(env: &mut Environment, md: MutPtr<u8>, ctx: MutPtr<CC_MD5_CTX>) -> i32 {
    log_once!("Warning: CC_MD5_Final doesn't update side effects! (internal changes to CC_MD5_CTX are not done)");
    let hasher = State::get_mut(env).md5_contexts.remove(&ctx).unwrap();
    let digest = hasher.finalize();
    env.mem.bytes_at_mut(md, 16).copy_from_slice(&digest[..]);
    1 // success
}

fn CC_MD5(env: &mut Environment, data: ConstVoidPtr, len: u32, md: MutPtr<u8>) -> MutPtr<u8> {
    let mut hasher = Md5::new();
    hasher.update(input(env, data, len));
    let digest = hasher.finalize();
    env.mem.bytes_at_mut(md, 16).copy_from_slice(&digest[..]);
    md
}

fn CC_SHA1_Init(env: &mut Environment, ctx: MutVoidPtr) -> i32 {
    State::get_mut(env).sha1_contexts.insert(ctx, Sha1::new());
    1
}

fn CC_SHA1_Update(env: &mut Environment, ctx: MutVoidPtr, data: ConstVoidPtr, len: u32) -> i32 {
    let data = input(env, data, len);
    let hasher = env.libc_state.crypto.sha1_contexts.get_mut(&ctx).unwrap();
    hasher.update(data);
    1
}

fn CC_SHA1_Final(env: &mut Environment, md: MutPtr<u8>, ctx: MutVoidPtr) -> i32 {
    let hasher = State::get_mut(env).sha1_contexts.remove(&ctx).unwrap();
    let digest = hasher.finalize();
    env.mem.bytes_at_mut(md, 20).copy_from_slice(&digest[..]);
    1
}

fn CC_SHA256(env: &mut Environment, data: ConstVoidPtr, len: u32, md: MutPtr<u8>) -> MutPtr<u8> {
    let mut hasher = Sha256::new();
    hasher.update(input(env, data, len));
    let digest = hasher.finalize();
    env.mem.bytes_at_mut(md, 32).copy_from_slice(&digest[..]);
    md
}

fn CC_SHA1(env: &mut Environment, data: ConstVoidPtr, len: u32, md: MutPtr<u8>) -> MutPtr<u8> {
    let mut hasher = Sha1::new();
    hasher.update(input(env, data, len));
    let digest = hasher.finalize();
    env.mem.bytes_at_mut(md, 20).copy_from_slice(&digest[..]);
    md
}

fn CC_SHA512(env: &mut Environment, data: ConstVoidPtr, len: u32, md: MutPtr<u8>) -> MutPtr<u8> {
    let digest = Sha512::digest(input(env, data, len));
    env.mem.bytes_at_mut(md, 64).copy_from_slice(&digest[..]);
    md
}

type CCHmacAlgorithm = u32;
#[allow(non_upper_case_globals)]
const kCCHmacAlgSHA1: CCHmacAlgorithm = 0;
#[allow(non_upper_case_globals)]
const kCCHmacAlgMD5: CCHmacAlgorithm = 1;
#[allow(non_upper_case_globals)]
const kCCHmacAlgSHA256: CCHmacAlgorithm = 2;
#[allow(non_upper_case_globals)]
const kCCHmacAlgSHA384: CCHmacAlgorithm = 3;
#[allow(non_upper_case_globals)]
const kCCHmacAlgSHA512: CCHmacAlgorithm = 4;

fn hmac<D: Digest>(key: &[u8], data: &[u8], block_size: usize) -> Vec<u8> {
    const INNER_PAD: u8 = 0x36;
    const OUTER_PAD: u8 = 0x5c;

    let mut block_key = vec![0u8; block_size];
    if key.len() > block_size {
        let hashed_key = D::digest(key);
        block_key[..hashed_key.len()].copy_from_slice(&hashed_key);
    } else {
        block_key[..key.len()].copy_from_slice(key);
    }

    let inner_digest = D::new()
        .chain_update(
            block_key
                .iter()
                .map(|byte| byte ^ INNER_PAD)
                .collect::<Vec<_>>(),
        )
        .chain_update(data)
        .finalize();
    D::new()
        .chain_update(
            block_key
                .iter()
                .map(|byte| byte ^ OUTER_PAD)
                .collect::<Vec<_>>(),
        )
        .chain_update(inner_digest)
        .finalize()
        .to_vec()
}

fn CCHmac(
    env: &mut Environment,
    algorithm: CCHmacAlgorithm,
    key: ConstVoidPtr,
    key_length: GuestUSize,
    data: ConstVoidPtr,
    data_length: GuestUSize,
    mac_out: MutVoidPtr,
) {
    let key = input(env, key, key_length);
    let data = input(env, data, data_length);
    write_hmac(env, algorithm, &key, &data, mac_out);
}

fn write_hmac(
    env: &mut Environment,
    algorithm: CCHmacAlgorithm,
    key: &[u8],
    data: &[u8],
    mac_out: MutVoidPtr,
) {
    #[allow(non_upper_case_globals)]
    let mac = match algorithm {
        kCCHmacAlgSHA1 => hmac::<Sha1>(key, data, 64),
        kCCHmacAlgMD5 => hmac::<Md5>(key, data, 64),
        kCCHmacAlgSHA256 => hmac::<Sha256>(key, data, 64),
        kCCHmacAlgSHA384 => hmac::<Sha384>(key, data, 128),
        kCCHmacAlgSHA512 => hmac::<Sha512>(key, data, 128),
        _ => unimplemented!("CCHmac algorithm {}", algorithm),
    };
    env.mem
        .bytes_at_mut(mac_out.cast(), mac.len() as GuestUSize)
        .copy_from_slice(&mac);
}

/// The context is kept on the host, keyed by its guest address. Apps treat
/// `CCHmacContext` as opaque.
fn CCHmacInit(
    env: &mut Environment,
    ctx: MutVoidPtr,
    algorithm: CCHmacAlgorithm,
    key: ConstVoidPtr,
    key_length: GuestUSize,
) {
    let key = input(env, key, key_length);
    State::get_mut(env).hmac_contexts.insert(
        ctx,
        HmacContext {
            algorithm,
            key,
            data: Vec::new(),
        },
    );
}

fn CCHmacUpdate(
    env: &mut Environment,
    ctx: MutVoidPtr,
    data: ConstVoidPtr,
    data_length: GuestUSize,
) {
    let data = input(env, data, data_length);
    State::get_mut(env)
        .hmac_contexts
        .get_mut(&ctx)
        .unwrap()
        .data
        .extend_from_slice(&data);
}

fn CCHmacFinal(env: &mut Environment, ctx: MutVoidPtr, mac_out: MutVoidPtr) {
    let context = State::get_mut(env).hmac_contexts.remove(&ctx).unwrap();
    write_hmac(env, context.algorithm, &context.key, &context.data, mac_out);
}

type CCCryptorStatus = i32;
const kCCSuccess: CCCryptorStatus = 0;
const kCCParamError: CCCryptorStatus = -4300;
const kCCBufferTooSmall: CCCryptorStatus = -4301;
const kCCAlignmentError: CCCryptorStatus = -4303;
const kCCDecodeError: CCCryptorStatus = -4304;

type CCOperation = u32;
const kCCEncrypt: CCOperation = 0;
const kCCDecrypt: CCOperation = 1;

type CCAlgorithm = u32;
const kCCAlgorithmAES128: CCAlgorithm = 0;

type CCOptions = u32;
const kCCOptionPKCS7Padding: CCOptions = 1;
const kCCOptionECBMode: CCOptions = 2;

const AES_BLOCK_SIZE: usize = 16;

fn aes_crypt<C: BlockCipherEncrypt + BlockCipherDecrypt + KeyInit>(
    operation: CCOperation,
    options: CCOptions,
    key: &[u8],
    iv: [u8; AES_BLOCK_SIZE],
    mut data: Vec<u8>,
) -> Result<Vec<u8>, CCCryptorStatus> {
    let cipher = C::new_from_slice(key).map_err(|_| kCCParamError)?;
    let padding = options & kCCOptionPKCS7Padding != 0;
    let chaining = options & kCCOptionECBMode == 0;
    let encrypting = operation == kCCEncrypt;

    if encrypting && padding {
        let count = AES_BLOCK_SIZE - data.len() % AES_BLOCK_SIZE;
        data.resize(data.len() + count, count as u8);
    }
    if !data.len().is_multiple_of(AES_BLOCK_SIZE) {
        return Err(kCCAlignmentError);
    }

    let mut previous = iv;
    for block in data.as_chunks_mut::<AES_BLOCK_SIZE>().0 {
        if encrypting {
            if chaining {
                block.iter_mut().zip(previous).for_each(|(a, b)| *a ^= b);
            }
            cipher.encrypt_block(block.as_mut_slice().try_into().unwrap());
            previous = *block;
        } else {
            let encrypted = *block;
            cipher.decrypt_block(block.as_mut_slice().try_into().unwrap());
            if chaining {
                block.iter_mut().zip(previous).for_each(|(a, b)| *a ^= b);
            }
            previous = encrypted;
        }
    }

    if !encrypting && padding {
        let count = usize::from(*data.last().ok_or(kCCDecodeError)?);
        if count == 0 || count > AES_BLOCK_SIZE {
            return Err(kCCDecodeError);
        }
        data.truncate(data.len() - count);
    }
    Ok(data)
}

#[allow(clippy::too_many_arguments)]
fn CCCrypt(
    env: &mut Environment,
    operation: CCOperation,
    algorithm: CCAlgorithm,
    options: CCOptions,
    key: ConstVoidPtr,
    key_length: GuestUSize,
    iv: ConstVoidPtr,
    data_in: ConstVoidPtr,
    data_in_length: GuestUSize,
    data_out: MutVoidPtr,
    data_out_available: GuestUSize,
    data_out_moved: MutPtr<GuestUSize>,
) -> CCCryptorStatus {
    assert!(operation == kCCEncrypt || operation == kCCDecrypt);
    if algorithm != kCCAlgorithmAES128 {
        unimplemented!("CCCrypt algorithm {}", algorithm);
    }
    let key = env.mem.bytes_at(key.cast(), key_length).to_vec();
    let iv = if iv.is_null() {
        [0; AES_BLOCK_SIZE]
    } else {
        env.mem
            .bytes_at(iv.cast(), AES_BLOCK_SIZE as GuestUSize)
            .try_into()
            .unwrap()
    };
    let data = env.mem.bytes_at(data_in.cast(), data_in_length).to_vec();
    let result = match key.len() {
        16 => aes_crypt::<aes::Aes128>(operation, options, &key, iv, data),
        24 => aes_crypt::<aes::Aes192>(operation, options, &key, iv, data),
        32 => aes_crypt::<aes::Aes256>(operation, options, &key, iv, data),
        _ => Err(kCCParamError),
    };
    let output = match result {
        Ok(output) => output,
        Err(status) => return status,
    };
    let output_length = output.len() as GuestUSize;
    if !data_out_moved.is_null() {
        env.mem.write(data_out_moved, output_length);
    }
    if output_length > data_out_available {
        return kCCBufferTooSmall;
    }
    env.mem
        .bytes_at_mut(data_out.cast(), output_length)
        .copy_from_slice(&output);
    kCCSuccess
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(CC_MD5_Init(_)),
    export_c_func!(CC_MD5_Update(_, _, _)),
    export_c_func!(CC_MD5_Final(_, _)),
    export_c_func!(CC_MD5(_, _, _)),
    export_c_func!(CC_SHA1_Init(_)),
    export_c_func!(CC_SHA1_Update(_, _, _)),
    export_c_func!(CC_SHA1_Final(_, _)),
    export_c_func!(CC_SHA1(_, _, _)),
    export_c_func!(CC_SHA256(_, _, _)),
    export_c_func!(CC_SHA512(_, _, _)),
    export_c_func!(CCHmac(_, _, _, _, _, _)),
    export_c_func!(CCHmacInit(_, _, _, _)),
    export_c_func!(CCHmacUpdate(_, _, _)),
    export_c_func!(CCHmacFinal(_, _)),
    export_c_func!(CCCrypt(_, _, _, _, _, _, _, _, _, _, _)),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    #[test]
    fn test_hmac() {
        // RFC 4231 test case 2
        let key = b"Jefe";
        let data = b"what do ya want for nothing?";
        assert_eq!(
            hex(&hmac::<Sha256>(key, data, 64)),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        assert_eq!(
            hex(&hmac::<Sha512>(key, data, 128)),
            "164b7a7bfcf819e2e395fbe73b56e0a387bd64222e831fd610270cd7ea250554\
             9758bf75c05a994a6d034f65f8f0e6fdcaeab1a34d4a6b4b636e070a38bce737"
        );
        // RFC 4231 test case 6, with a key longer than the block
        let key = [0xaa; 131];
        let data = b"Test Using Larger Than Block-Size Key - Hash Key First";
        assert_eq!(
            hex(&hmac::<Sha256>(&key, data, 64)),
            "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
        );
    }

    #[test]
    fn test_aes_crypt() {
        // FIPS 197 appendix C.3
        let key: Vec<u8> = (0..32).collect();
        let plaintext: Vec<u8> = (0..16).map(|i| i * 0x11).collect();
        let ciphertext = aes_crypt::<aes::Aes256>(
            kCCEncrypt,
            kCCOptionECBMode,
            &key,
            [0; AES_BLOCK_SIZE],
            plaintext.clone(),
        )
        .unwrap();
        assert_eq!(
            ciphertext,
            [
                0x8e, 0xa2, 0xb7, 0xca, 0x51, 0x67, 0x45, 0xbf, 0xea, 0xfc, 0x49, 0x90, 0x4b, 0x49,
                0x60, 0x89
            ]
        );

        let message = b"Mega Jump inventory, longer than one block".to_vec();
        let encrypted = aes_crypt::<aes::Aes256>(
            kCCEncrypt,
            kCCOptionPKCS7Padding,
            &key,
            [7; AES_BLOCK_SIZE],
            message.clone(),
        )
        .unwrap();
        assert_eq!(encrypted.len(), 48);
        let decrypted = aes_crypt::<aes::Aes256>(
            kCCDecrypt,
            kCCOptionPKCS7Padding,
            &key,
            [7; AES_BLOCK_SIZE],
            encrypted,
        )
        .unwrap();
        assert_eq!(decrypted, message);

        assert_eq!(
            aes_crypt::<aes::Aes256>(kCCDecrypt, 0, &key, [0; AES_BLOCK_SIZE], vec![0; 15]),
            Err(kCCAlignmentError)
        );
    }
}
