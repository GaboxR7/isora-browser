//! Calls a function of an object of Windows. It is not in Blood because here each
//! call is checked: it only goes to where a function starts.

/// The function at a place in the table of an object of Windows.
unsafe fn function(object: u64, place: u32) -> *const std::ffi::c_void {
    *(*(object as *const *const *const std::ffi::c_void)).add(place as usize)
}

/// Calls it. In 64 bits, a function that takes less does not see the rest.
///
/// # Safety
/// `object` must be an object of COM or 0, and `a` to `c` what the function wants.
#[no_mangle]
pub unsafe extern "C" fn bb_com(object: u64, place: u32, a: u64, b: u64, c: u64) -> i32 {
    if object == 0 {
        return -1;
    }
    let call: unsafe extern "system" fn(u64, u64, u64, u64) -> i32 = std::mem::transmute(function(object, place));
    call(object, a, b, c)
}

/// The same with a number with decimals, which goes another way.
///
/// # Safety
/// As `bb_com`.
#[no_mangle]
pub unsafe extern "C" fn bb_com_size(object: u64, place: u32, bits: u64) -> i32 {
    if object == 0 {
        return -1;
    }
    let call: unsafe extern "system" fn(u64, f64) -> i32 = std::mem::transmute(function(object, place));
    call(object, f64::from_bits(bits))
}
