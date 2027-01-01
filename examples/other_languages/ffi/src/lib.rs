//! UTF-8 receipts for C callers. Release each reply with shop_free.

use std::{panic, ptr, slice, str};

/// Status zero means a receipt, one means bad input, two means an internal error.
#[repr(C)]
pub struct Reply {
    pub status: i32,
    pub data: *mut u8,
    pub len: usize,
}

impl Reply {
    /// Hand the bytes to the caller until shop_free takes them back.
    fn new(status: i32, message: String) -> Self {
        let bytes = message.into_bytes().into_boxed_slice();
        let len = bytes.len();
        let data = Box::into_raw(bytes).cast();
        Self { status, data, len }
    }
}

/// Return a receipt or an error message, both in UTF-8.
///
/// # Safety
/// A non-null input points to len readable bytes in one allocation, immutable for this call.
#[no_mangle]
pub unsafe extern "C" fn shop_receipt(data: *const u8, len: usize) -> Reply {
    if data.is_null() || len > isize::MAX as usize {
        return Reply::new(1, "Invalid input buffer".to_owned());
    }

    let input = unsafe { slice::from_raw_parts(data, len) };
    let result = panic::catch_unwind(|| {
        let text = str::from_utf8(input).map_err(|e| e.to_string())?;
        shop::receipt(text).map_err(|e| e.to_string())
    });

    match result {
        Ok(Ok(text)) => Reply::new(0, text),
        Ok(Err(error)) => Reply::new(1, error),
        Err(_) => Reply::new(2, "Internal error".to_owned()),
    }
}

/// Release a receipt or error message.
///
/// # Safety
/// For non-null data, pass the unmodified reply from shop_receipt exactly once after reading it.
#[no_mangle]
pub unsafe extern "C" fn shop_free(reply: Reply) {
    if reply.data.is_null() {
        return;
    }

    let bytes = ptr::slice_from_raw_parts_mut(reply.data, reply.len);
    unsafe { drop(Box::from_raw(bytes)) }
}
