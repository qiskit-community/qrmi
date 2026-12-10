//
// (C) Copyright Pasqal SAS 2026
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE.txt file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

mod error;
mod ffi;

use crate::munge::error::MungeError;

use std::ffi::CStr;
use std::os::raw::{c_int, c_void};
use std::ptr;

/// Mints a munge credential for `payload`.
///
/// With `uid_restriction`, only that UID can decode the credential.
pub fn encode(payload: &[u8], uid_restriction: Option<u32>) -> Result<String, MungeError> {
    let len = std::os::raw::c_int::try_from(payload.len())
        .map_err(|_| MungeError::EncodeFailed("payload too large for munge_encode".into()))?;

    let ctx = match uid_restriction {
        Some(uid) => Some(Ctx::with_uid_restriction(uid)?),
        None => None,
    };
    let ctx_ptr = ctx.as_ref().map_or(ptr::null_mut(), |c| c.0);

    let mut cred_ptr = ptr::null_mut();

    let rc =
        unsafe { ffi::munge_encode(&mut cred_ptr, ctx_ptr, payload.as_ptr() as *const _, len) }
            .map_err(MungeError::Unavailable)?;

    if rc != 0 {
        return Err(MungeError::EncodeFailed(strerror(rc)));
    }

    if cred_ptr.is_null() {
        return Err(MungeError::EncodeFailed("null credential".into()));
    }

    let token = unsafe { CStr::from_ptr(cred_ptr).to_string_lossy().into_owned() };
    unsafe { ffi::free_cred(cred_ptr) };

    Ok(token)
}

fn strerror(rc: c_int) -> String {
    unsafe {
        ffi::munge_strerror(rc)
            .map(|s| CStr::from_ptr(s).to_string_lossy().into_owned())
            .unwrap_or_else(|e| e)
    }
}

/// Owned `munge_ctx_t`, destroyed on drop.
struct Ctx(*mut c_void);

impl Ctx {
    fn with_uid_restriction(uid: u32) -> Result<Self, MungeError> {
        let raw = unsafe { ffi::munge_ctx_create() }.map_err(MungeError::Unavailable)?;
        if raw.is_null() {
            return Err(MungeError::EncodeFailed("munge_ctx_create failed".into()));
        }
        let ctx = Ctx(raw);
        let rc = unsafe { ffi::munge_ctx_set_uint(ctx.0, ffi::MUNGE_OPT_UID_RESTRICTION, uid) }
            .map_err(MungeError::Unavailable)?;
        if rc != 0 {
            return Err(MungeError::EncodeFailed(format!(
                "cannot restrict credential to uid {uid}: {}",
                strerror(rc)
            )));
        }
        Ok(ctx)
    }
}

impl Drop for Ctx {
    fn drop(&mut self) {
        // The library is already loaded since `munge_ctx_create` succeeded.
        let _ = unsafe { ffi::munge_ctx_destroy(self.0) };
    }
}

#[cfg(test)]
mod tests;
