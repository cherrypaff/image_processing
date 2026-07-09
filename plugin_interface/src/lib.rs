use std::os::raw::c_char;

pub const BYTES_PER_PIXEL: usize = 4;
pub const PROCESS_IMAGE_SYMBOL: &[u8] = b"process_image\0";

pub type ProcessImageFn = unsafe extern "C" fn(u32, u32, *mut u8, *const c_char);

pub fn rgba_buffer_len(width: u32, height: u32) -> Option<usize> {
    (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(BYTES_PER_PIXEL)
}
