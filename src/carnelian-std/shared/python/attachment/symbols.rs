//! Functions of the running CPython that its stable ABI leaves out, by their names.
//!
//! They come from the library that this module is linked with, and from nowhere that Python can change.

use std::ffi::{c_void, CStr};

use pyo3::exceptions::PyImportError;
use pyo3::{ffi, PyResult};

/// The CPython that this module is linked with.
pub(super) struct Library(platform::Handle);

impl Library {
    /// Finds the library, and makes sure of it by a type that this module has from it already.
    pub(super) fn linked() -> PyResult<Self> {
        let known = (&raw const ffi::PyType_Type).cast::<c_void>();
        let library = platform::library_of(known).map(Self);

        let same = |one: &Self| one.find(c"PyType_Type").is_some_and(|found| found == known);
        library
            .filter(same)
            .ok_or_else(|| PyImportError::new_err("cannot tell which Python runs this"))
    }

    /// The first of these functions that it has.
    pub(super) fn function(&self, names: &[&CStr]) -> PyResult<*const c_void> {
        names.iter().find_map(|name| self.find(name)).ok_or_else(|| {
            let message = format!("this Python has no {}", names[0].to_string_lossy());
            PyImportError::new_err(message)
        })
    }

    /// The address of a name.
    fn find(&self, name: &CStr) -> Option<*const c_void> {
        Some(platform::find(self.0, name)).filter(|address| !address.is_null())
    }
}

#[cfg(windows)]
mod platform {
    use std::ffi::{c_void, CStr};
    use std::ptr::{null, null_mut};

    use windows_sys::Win32::Foundation::HMODULE;
    use windows_sys::Win32::System::LibraryLoader::{
        GetModuleHandleExW, GetProcAddress, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
        GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    };

    pub(super) type Handle = HMODULE;

    /// The library that has this address. It stays loaded, as this module needs it.
    pub(super) fn library_of(address: *const c_void) -> Option<Handle> {
        let how =
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
        let mut library = null_mut();
        // SAFETY: with this flag the name is an address, which may be any.
        let found = unsafe { GetModuleHandleExW(how, address.cast(), &mut library) };
        (found != 0).then_some(library)
    }

    /// The address of a name in it, or null.
    pub(super) fn find(library: Handle, name: &CStr) -> *const c_void {
        // SAFETY: the handle is that of a loaded library, and the name ends in a zero.
        let found = unsafe { GetProcAddress(library, name.as_ptr().cast()) };
        found.map_or(null(), |function| function as *const c_void)
    }
}

#[cfg(unix)]
mod platform {
    use std::ffi::{c_void, CStr};

    /// Everything that the names of this module were looked up in, too.
    pub(super) type Handle = *mut c_void;

    /// An extension module has no library of its own to name, so the names are looked up as its own were.
    pub(super) fn library_of(_: *const c_void) -> Option<Handle> {
        Some(libc::RTLD_DEFAULT)
    }

    /// The address of a name in it, or null.
    pub(super) fn find(library: Handle, name: &CStr) -> *const c_void {
        // SAFETY: the handle is one that `dlsym` knows, and the name ends in a zero.
        unsafe { libc::dlsym(library, name.as_ptr()) }
    }
}
