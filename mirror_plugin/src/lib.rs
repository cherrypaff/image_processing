use std::{
    ffi::CStr,
    fmt,
    os::raw::c_char,
    panic::{self, AssertUnwindSafe},
    slice,
};

use plugin_interface::rgba_buffer_len;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct MirrorParams {
    pub horizontal: bool,
    pub vertical: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ParamError {
    Empty,
    MissingEquals(String),
    UnknownKey(String),
    InvalidBool { key: String, value: String },
}

impl fmt::Display for ParamError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParamError::Empty => write!(formatter, "params are empty"),
            ParamError::MissingEquals(pair) => {
                write!(formatter, "expected key=value pair, got {pair:?}")
            }
            ParamError::UnknownKey(key) => write!(formatter, "unknown mirror param {key:?}"),
            ParamError::InvalidBool { key, value } => {
                write!(formatter, "param {key:?} expects a bool, got {value:?}")
            }
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum MirrorError {
    BufferTooLarge { width: u32, height: u32 },
    InvalidBufferLength { expected: usize, actual: usize },
}

impl fmt::Display for MirrorError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MirrorError::BufferTooLarge { width, height } => {
                write!(
                    formatter,
                    "image dimensions are too large: {width}x{height}"
                )
            }
            MirrorError::InvalidBufferLength { expected, actual } => {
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
    Mirror(MirrorError),
}

impl fmt::Display for ProcessError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProcessError::NullImageData => write!(formatter, "rgba_data is null"),
            ProcessError::NullParams => write!(formatter, "params is null"),
            ProcessError::Params(error) => write!(formatter, "invalid params: {error}"),
            ProcessError::Mirror(error) => write!(formatter, "mirror failed: {error}"),
        }
    }
}

pub fn parse_params(input: &str) -> Result<MirrorParams, ParamError> {
    if input.trim().is_empty() {
        return Err(ParamError::Empty);
    }

    let mut params = MirrorParams::default();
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
            "horizontal" => params.horizontal = parse_bool(key, value)?,
            "vertical" => params.vertical = parse_bool(key, value)?,
            other => return Err(ParamError::UnknownKey(other.to_owned())),
        }
    }

    Ok(params)
}

pub fn apply_mirror(
    width: u32,
    height: u32,
    buffer: &mut [u8],
    params: MirrorParams,
) -> Result<(), MirrorError> {
    let expected =
        rgba_buffer_len(width, height).ok_or(MirrorError::BufferTooLarge { width, height })?;
    if buffer.len() != expected {
        return Err(MirrorError::InvalidBufferLength {
            expected,
            actual: buffer.len(),
        });
    }
    if !params.horizontal && !params.vertical {
        return Ok(());
    }

    let width = width as usize;
    let height = height as usize;
    let source = buffer.to_vec();

    for y in 0..height {
        for x in 0..width {
            let source_x = if params.horizontal { width - 1 - x } else { x };
            let source_y = if params.vertical { height - 1 - y } else { y };
            let source_index = pixel_index(width, source_x, source_y);
            let destination_index = pixel_index(width, x, y);

            buffer[destination_index..destination_index + 4]
                .copy_from_slice(&source[source_index..source_index + 4]);
        }
    }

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
        Ok(Err(error)) => eprintln!("mirror plugin error: {error}"),
        Err(_) => eprintln!("mirror plugin panicked; image buffer was left unchanged"),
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

    let len = rgba_buffer_len(width, height).ok_or(ProcessError::Mirror(
        MirrorError::BufferTooLarge { width, height },
    ))?;
    let buffer = unsafe { slice::from_raw_parts_mut(rgba_data, len) };
    let params = unsafe { CStr::from_ptr(params) }.to_string_lossy();
    let params = parse_params(&params).map_err(ProcessError::Params)?;

    let mut working = buffer.to_vec();
    apply_mirror(width, height, &mut working, params).map_err(ProcessError::Mirror)?;
    buffer.copy_from_slice(&working);

    Ok(())
}

fn parse_bool(key: &str, value: &str) -> Result<bool, ParamError> {
    match value.to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" => Ok(true),
        "false" | "0" | "no" => Ok(false),
        _ => Err(ParamError::InvalidBool {
            key: key.to_owned(),
            value: value.to_owned(),
        }),
    }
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
            parse_params("horizontal=true, vertical=false"),
            Ok(MirrorParams {
                horizontal: true,
                vertical: false
            })
        );
        assert_eq!(
            parse_params("horizontal=true"),
            Ok(MirrorParams {
                horizontal: true,
                vertical: false
            })
        );
    }

    #[test]
    fn rejects_invalid_params() {
        assert_eq!(parse_params(""), Err(ParamError::Empty));
        assert_eq!(
            parse_params("diagonal=true"),
            Err(ParamError::UnknownKey("diagonal".to_owned()))
        );
        assert_eq!(
            parse_params("horizontal=maybe"),
            Err(ParamError::InvalidBool {
                key: "horizontal".to_owned(),
                value: "maybe".to_owned()
            })
        );
    }

    #[test]
    fn mirrors_two_by_two_horizontally() {
        let mut buffer = image_from_ids(&[1, 2, 3, 4]);
        apply_mirror(
            2,
            2,
            &mut buffer,
            MirrorParams {
                horizontal: true,
                vertical: false,
            },
        )
        .unwrap();
        assert_eq!(buffer, image_from_ids(&[2, 1, 4, 3]));
    }

    #[test]
    fn mirrors_two_by_two_vertically() {
        let mut buffer = image_from_ids(&[1, 2, 3, 4]);
        apply_mirror(
            2,
            2,
            &mut buffer,
            MirrorParams {
                horizontal: false,
                vertical: true,
            },
        )
        .unwrap();
        assert_eq!(buffer, image_from_ids(&[3, 4, 1, 2]));
    }

    #[test]
    fn mirrors_two_by_two_both_directions() {
        let mut buffer = image_from_ids(&[1, 2, 3, 4]);
        apply_mirror(
            2,
            2,
            &mut buffer,
            MirrorParams {
                horizontal: true,
                vertical: true,
            },
        )
        .unwrap();
        assert_eq!(buffer, image_from_ids(&[4, 3, 2, 1]));
    }

    fn image_from_ids(ids: &[u8]) -> Vec<u8> {
        ids.iter()
            .flat_map(|id| [*id, id.saturating_add(10), id.saturating_add(20), 255])
            .collect()
    }
}
