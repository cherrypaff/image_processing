use std::{
    ffi::CStr,
    fmt,
    os::raw::c_char,
    panic::{self, AssertUnwindSafe},
    slice,
};

use plugin_interface::rgba_buffer_len;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlurParams {
    pub radius: usize,
    pub iterations: usize,
}

impl Default for BlurParams {
    fn default() -> Self {
        Self {
            radius: 1,
            iterations: 1,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ParamError {
    Empty,
    MissingEquals(String),
    UnknownKey(String),
    InvalidNumber { key: String, value: String },
}

impl fmt::Display for ParamError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParamError::Empty => write!(formatter, "params are empty"),
            ParamError::MissingEquals(pair) => {
                write!(formatter, "expected key=value pair, got {pair:?}")
            }
            ParamError::UnknownKey(key) => write!(formatter, "unknown blur param {key:?}"),
            ParamError::InvalidNumber { key, value } => {
                write!(
                    formatter,
                    "param {key:?} expects a non-negative integer, got {value:?}"
                )
            }
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum BlurError {
    BufferTooLarge { width: u32, height: u32 },
    InvalidBufferLength { expected: usize, actual: usize },
}

impl fmt::Display for BlurError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BlurError::BufferTooLarge { width, height } => {
                write!(
                    formatter,
                    "image dimensions are too large: {width}x{height}"
                )
            }
            BlurError::InvalidBufferLength { expected, actual } => {
                write!(formatter, "expected {expected} RGBA bytes, got {actual}")
            }
        }
    }
}

#[derive(Debug)]
enum ProcessError {
    NullImageData,
    NullParams,
    Params(ParamError),
    Blur(BlurError),
}

impl fmt::Display for ProcessError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProcessError::NullImageData => write!(formatter, "rgba_data is null"),
            ProcessError::NullParams => write!(formatter, "params is null"),
            ProcessError::Params(error) => write!(formatter, "invalid params: {error}"),
            ProcessError::Blur(error) => write!(formatter, "blur failed: {error}"),
        }
    }
}

pub fn parse_params(input: &str) -> Result<BlurParams, ParamError> {
    if input.trim().is_empty() {
        return Err(ParamError::Empty);
    }

    let mut params = BlurParams::default();
    for raw_pair in input.split([',', '\n', '\r', ';']) {
        let pair = raw_pair.trim();
        if pair.is_empty() {
            continue;
        }

        let (key, value) = pair
            .split_once('=')
            .ok_or_else(|| ParamError::MissingEquals(pair.to_owned()))?;
        let key = key.trim();
        let value = value.trim();

        match key {
            "radius" => params.radius = parse_usize(key, value)?,
            "iterations" => params.iterations = parse_usize(key, value)?,
            other => return Err(ParamError::UnknownKey(other.to_owned())),
        }
    }

    Ok(params)
}

pub fn apply_blur(
    width: u32,
    height: u32,
    buffer: &mut [u8],
    params: BlurParams,
) -> Result<(), BlurError> {
    let expected =
        rgba_buffer_len(width, height).ok_or(BlurError::BufferTooLarge { width, height })?;
    if buffer.len() != expected {
        return Err(BlurError::InvalidBufferLength {
            expected,
            actual: buffer.len(),
        });
    }
    if params.radius == 0 || params.iterations == 0 || width == 0 || height == 0 {
        return Ok(());
    }

    let width = width as usize;
    let height = height as usize;
    let mut current = buffer.to_vec();
    let mut next = current.clone();

    for _ in 0..params.iterations {
        for y in 0..height {
            for x in 0..width {
                let destination_index = pixel_index(width, x, y);
                let averaged = average_pixel(&current, width, height, x, y, params.radius);
                next[destination_index..destination_index + 4].copy_from_slice(&averaged);
            }
        }

        std::mem::swap(&mut current, &mut next);
    }

    buffer.copy_from_slice(&current);
    Ok(())
}

#[unsafe(no_mangle)]
pub extern "C" fn process_image(
    width: u32,
    height: u32,
    rgba_data: *mut u8,
    params: *const c_char,
) {
    match panic::catch_unwind(AssertUnwindSafe(|| {
        process_image_impl(width, height, rgba_data, params)
    })) {
        Ok(Ok(())) => {}
        Ok(Err(error)) => eprintln!("blur plugin error: {error}"),
        Err(_) => eprintln!("blur plugin panicked; image buffer was left unchanged"),
    }
}

fn process_image_impl(
    width: u32,
    height: u32,
    rgba_data: *mut u8,
    params: *const c_char,
) -> Result<(), ProcessError> {
    if rgba_data.is_null() {
        return Err(ProcessError::NullImageData);
    }
    if params.is_null() {
        return Err(ProcessError::NullParams);
    }

    let len =
        rgba_buffer_len(width, height).ok_or(ProcessError::Blur(BlurError::BufferTooLarge {
            width,
            height,
        }))?;
    let buffer = unsafe { slice::from_raw_parts_mut(rgba_data, len) };
    let params = unsafe { CStr::from_ptr(params) }.to_string_lossy();
    let params = parse_params(&params).map_err(ProcessError::Params)?;

    let mut working = buffer.to_vec();
    apply_blur(width, height, &mut working, params).map_err(ProcessError::Blur)?;
    buffer.copy_from_slice(&working);

    Ok(())
}

fn parse_usize(key: &str, value: &str) -> Result<usize, ParamError> {
    value.parse().map_err(|_| ParamError::InvalidNumber {
        key: key.to_owned(),
        value: value.to_owned(),
    })
}

fn average_pixel(
    buffer: &[u8],
    width: usize,
    height: usize,
    x: usize,
    y: usize,
    radius: usize,
) -> [u8; 4] {
    let y_start = y.saturating_sub(radius);
    let y_end = y.saturating_add(radius).min(height - 1);
    let x_start = x.saturating_sub(radius);
    let x_end = x.saturating_add(radius).min(width - 1);
    let mut sums = [0_u64; 4];
    let mut count = 0_u64;

    for sample_y in y_start..=y_end {
        for sample_x in x_start..=x_end {
            let index = pixel_index(width, sample_x, sample_y);
            sums[0] += buffer[index] as u64;
            sums[1] += buffer[index + 1] as u64;
            sums[2] += buffer[index + 2] as u64;
            sums[3] += buffer[index + 3] as u64;
            count += 1;
        }
    }

    [
        (sums[0] / count) as u8,
        (sums[1] / count) as u8,
        (sums[2] / count) as u8,
        (sums[3] / count) as u8,
    ]
}

fn pixel_index(width: usize, x: usize, y: usize) -> usize {
    (y * width + x) * 4
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_params() {
        assert_eq!(
            parse_params("radius=4, iterations=3"),
            Ok(BlurParams {
                radius: 4,
                iterations: 3
            })
        );
        assert_eq!(
            parse_params("radius=2"),
            Ok(BlurParams {
                radius: 2,
                iterations: 1
            })
        );
    }

    #[test]
    fn rejects_invalid_params() {
        assert_eq!(parse_params(""), Err(ParamError::Empty));
        assert_eq!(
            parse_params("strength=3"),
            Err(ParamError::UnknownKey("strength".to_owned()))
        );
        assert_eq!(
            parse_params("radius=wide"),
            Err(ParamError::InvalidNumber {
                key: "radius".to_owned(),
                value: "wide".to_owned()
            })
        );
    }

    #[test]
    fn monotonic_buffer_does_not_change() {
        let mut buffer = Vec::new();
        for _ in 0..9 {
            buffer.extend_from_slice(&[20, 40, 60, 255]);
        }
        let expected = buffer.clone();

        apply_blur(
            3,
            3,
            &mut buffer,
            BlurParams {
                radius: 1,
                iterations: 3,
            },
        )
        .unwrap();

        assert_eq!(buffer, expected);
    }

    #[test]
    fn bright_center_spreads_to_neighbors() {
        let mut buffer = Vec::new();
        for y in 0..3 {
            for x in 0..3 {
                if x == 1 && y == 1 {
                    buffer.extend_from_slice(&[90, 90, 90, 255]);
                } else {
                    buffer.extend_from_slice(&[0, 0, 0, 255]);
                }
            }
        }

        apply_blur(
            3,
            3,
            &mut buffer,
            BlurParams {
                radius: 1,
                iterations: 1,
            },
        )
        .unwrap();

        assert!(red_at(&buffer, 3, 0, 0) > 0);
        assert!(red_at(&buffer, 3, 1, 0) > 0);
        assert!(red_at(&buffer, 3, 2, 1) > 0);
    }

    fn red_at(buffer: &[u8], width: usize, x: usize, y: usize) -> u8 {
        buffer[pixel_index(width, x, y)]
    }
}
