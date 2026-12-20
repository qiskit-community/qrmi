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

use std::os::raw::{c_char, c_int, c_uint, c_void};

/// `MUNGE_OPT_UID_RESTRICTION` from `munge.h`.
pub(crate) const MUNGE_OPT_UID_RESTRICTION: c_int = 9;

extern "C" {
    fn free(ptr: *mut c_void);
}

/// Releases a credential string allocated by `munge_encode`.
pub(crate) unsafe fn free_cred(ptr: *mut c_char) {
    free(ptr as *mut c_void);
}

// Requires libmunge headers/lib at build time.
#[cfg(feature = "munge")]
mod linked {
    use super::*;
    use std::sync::Once;

    #[link(name = "munge")]
    extern "C" {
        fn munge_encode(
            cred: *mut *mut c_char,
            ctx: *mut c_void,
            data: *const c_void,
            len: c_int,
        ) -> c_int;

        fn munge_strerror(err: c_int) -> *const c_char;

        fn munge_ctx_create() -> *mut c_void;
        fn munge_ctx_set(ctx: *mut c_void, opt: c_int, ...) -> c_int;
        fn munge_ctx_destroy(ctx: *mut c_void);
    }

    static LOG_ONCE: Once = Once::new();

    pub(crate) unsafe fn call_munge_encode(
        cred: *mut *mut c_char,
        ctx: *mut c_void,
        data: *const c_void,
        len: c_int,
    ) -> Result<c_int, String> {
        LOG_ONCE.call_once(|| {
            log::debug!(
                "munge: using build-time dynamically linked libmunge (feature = \"munge\")"
            );
        });
        Ok(munge_encode(cred, ctx, data, len))
    }

    pub(crate) unsafe fn call_munge_strerror(err: c_int) -> Result<*const c_char, String> {
        Ok(munge_strerror(err))
    }

    pub(crate) unsafe fn call_munge_ctx_create() -> Result<*mut c_void, String> {
        Ok(munge_ctx_create())
    }

    pub(crate) unsafe fn call_munge_ctx_set_uint(
        ctx: *mut c_void,
        opt: c_int,
        value: c_uint,
    ) -> Result<c_int, String> {
        Ok(munge_ctx_set(ctx, opt, value))
    }

    pub(crate) unsafe fn call_munge_ctx_destroy(ctx: *mut c_void) -> Result<(), String> {
        munge_ctx_destroy(ctx);
        Ok(())
    }
}

// Fallback: dlopen libmunge at runtime so the client works on hosts that have qrmi
// installed without a special build or the munge-devel package installed.
#[cfg(not(feature = "munge"))]
mod dynamic {
    use super::*;
    use libloading::Library;
    use std::sync::OnceLock;

    type MungeEncodeFn =
        unsafe extern "C" fn(*mut *mut c_char, *mut c_void, *const c_void, c_int) -> c_int;
    type MungeStrerrorFn = unsafe extern "C" fn(c_int) -> *const c_char;
    type MungeCtxCreateFn = unsafe extern "C" fn() -> *mut c_void;
    type MungeCtxSetFn = unsafe extern "C" fn(*mut c_void, c_int, ...) -> c_int;
    type MungeCtxDestroyFn = unsafe extern "C" fn(*mut c_void);

    struct Munge {
        // `encode`, `strerror` and the others are raw fn pointers copied out of `Symbol<'lib, _>`,
        // so the borrow checker no longer ties them to the library. Owning the `Library` here
        // defers its `dlclose` until this struct is dropped, keeping them valid.
        _lib: Library,
        encode: MungeEncodeFn,
        strerror: MungeStrerrorFn,
        ctx_create: MungeCtxCreateFn,
        ctx_set: MungeCtxSetFn,
        ctx_destroy: MungeCtxDestroyFn,
    }

    static MUNGE: OnceLock<Munge> = OnceLock::new();

    unsafe fn load(name: &str) -> Result<Munge, libloading::Error> {
        let lib = Library::new(name)?;
        let encode = *lib.get::<MungeEncodeFn>(b"munge_encode\0")?;
        let strerror = *lib.get::<MungeStrerrorFn>(b"munge_strerror\0")?;
        let ctx_create = *lib.get::<MungeCtxCreateFn>(b"munge_ctx_create\0")?;
        let ctx_set = *lib.get::<MungeCtxSetFn>(b"munge_ctx_set\0")?;
        let ctx_destroy = *lib.get::<MungeCtxDestroyFn>(b"munge_ctx_destroy\0")?;
        Ok(Munge {
            _lib: lib,
            encode,
            strerror,
            ctx_create,
            ctx_set,
            ctx_destroy,
        })
    }

    fn munge() -> Result<&'static Munge, String> {
        // Munge has no Windows port and the sonames below are Linux-only.
        if cfg!(not(target_os = "linux")) {
            return Err("munge is only supported on Linux.".into());
        }
        if let Some(m) = MUNGE.get() {
            return Ok(m);
        }
        // The fn pointer types above match ABI 2, so prefer the versioned soname and only
        // fall back to the unversioned devel symlink.
        let m = unsafe { load_first(&["libmunge.so.2", "libmunge.so"]) }?;
        // A concurrent caller may have won the race; either result is equivalent.
        Ok(MUNGE.get_or_init(|| m))
    }

    /// Loads the first library of `names` that provides the munge symbols.
    ///
    /// # Safety
    ///
    /// Loading a library runs its initialisation routines, so `names` must only
    /// refer to trusted libraries.
    unsafe fn load_first(names: &[&str]) -> Result<Munge, String> {
        let mut errors = Vec::new();
        for name in names {
            match load(name) {
                Ok(m) => {
                    log::debug!("munge: loaded {name} dynamically at runtime (dlopen)");
                    return Ok(m);
                }
                Err(e) => errors.push(format!("{name}: {e}")),
            }
        }
        Err(format!(
            "libmunge could not be loaded ({}). Install munge (the package providing \
             libmunge.so.2) on this host.",
            errors.join("; ")
        ))
    }

    pub(crate) unsafe fn call_munge_encode(
        cred: *mut *mut c_char,
        ctx: *mut c_void,
        data: *const c_void,
        len: c_int,
    ) -> Result<c_int, String> {
        Ok((munge()?.encode)(cred, ctx, data, len))
    }

    pub(crate) unsafe fn call_munge_strerror(err: c_int) -> Result<*const c_char, String> {
        Ok((munge()?.strerror)(err))
    }

    pub(crate) unsafe fn call_munge_ctx_create() -> Result<*mut c_void, String> {
        Ok((munge()?.ctx_create)())
    }

    pub(crate) unsafe fn call_munge_ctx_set_uint(
        ctx: *mut c_void,
        opt: c_int,
        value: c_uint,
    ) -> Result<c_int, String> {
        Ok((munge()?.ctx_set)(ctx, opt, value))
    }

    pub(crate) unsafe fn call_munge_ctx_destroy(ctx: *mut c_void) -> Result<(), String> {
        (munge()?.ctx_destroy)(ctx);
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn load_first_reports_every_library_that_failed() {
            let names = ["libmunge-missing-a.so", "libmunge-missing-b.so"];
            let err = unsafe { load_first(&names) }
                .err()
                .expect("loading missing libraries should fail");

            assert!(err.contains("libmunge could not be loaded"), "{err}");
            for name in names {
                assert!(err.contains(name), "{err}");
            }
        }
    }
}

#[cfg(feature = "munge")]
pub(crate) use linked::{
    call_munge_ctx_create as munge_ctx_create, call_munge_ctx_destroy as munge_ctx_destroy,
    call_munge_ctx_set_uint as munge_ctx_set_uint, call_munge_encode as munge_encode,
    call_munge_strerror as munge_strerror,
};

#[cfg(not(feature = "munge"))]
pub(crate) use dynamic::{
    call_munge_ctx_create as munge_ctx_create, call_munge_ctx_destroy as munge_ctx_destroy,
    call_munge_ctx_set_uint as munge_ctx_set_uint, call_munge_encode as munge_encode,
    call_munge_strerror as munge_strerror,
};
