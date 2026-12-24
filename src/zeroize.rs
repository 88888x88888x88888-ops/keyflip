//! Volatile memory zeroization helpers for transient keystroke and clipboard buffers.

use core::ptr::write_volatile;
use core::sync::atomic::{compiler_fence, Ordering};

/// Overwrites every byte in `buf` with `0` using volatile writes and a compiler fence
/// so the optimizer cannot elide scrubbing sensitive keystroke/clipboard memory.
pub fn zeroize_bytes(buf: &mut [u8]) {
    for b in buf.iter_mut() {
        unsafe {
            write_volatile(b as *mut u8, 0u8);
        }
    }
    compiler_fence(Ordering::SeqCst);
}

/// Overwrites every element in `buf` with `zero` using volatile writes.
pub fn zeroize_slice<T: Copy>(buf: &mut [T], zero: T) {
    for item in buf.iter_mut() {
        unsafe {
            write_volatile(item as *mut T, zero);
        }
    }
    compiler_fence(Ordering::SeqCst);
}

/// Scrubs the backing bytes of a `String` and clears it.
pub fn zeroize_string(s: &mut String) {
    if !s.is_empty() {
        // SAFETY: zero bytes are valid UTF-8, and we immediately clear the String.
        unsafe {
            zeroize_bytes(s.as_bytes_mut());
        }
        s.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zeroizes_byte_slice() {
        let mut data = [0x41u8, 0x53, 0x44, 0x46];
        zeroize_bytes(&mut data);
        assert_eq!(data, [0, 0, 0, 0]);
    }

    #[test]
    fn zeroizes_string_and_clears() {
        let mut secret = String::from("SuperSecretPassword123!");
        let cap = secret.capacity();
        zeroize_string(&mut secret);
        assert!(secret.is_empty());
        assert_eq!(secret.capacity(), cap);
    }

    #[test]
    fn zeroizes_generic_slice() {
        let mut nums = [1u32, 2, 3, 4];
        zeroize_slice(&mut nums, 0);
        assert_eq!(nums, [0, 0, 0, 0]);
    }
}
