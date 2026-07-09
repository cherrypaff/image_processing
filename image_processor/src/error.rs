use std::{error::Error, ffi::NulError, fmt, path::PathBuf};

#[derive(Debug)]
pub enum AppError {
    MissingFile {
        kind: &'static str,
        path: PathBuf,
    },
    MissingOutputDirectory {
        path: PathBuf,
    },
    InvalidPluginName {
        name: String,
    },
    MissingPluginLibrary {
        path: PathBuf,
    },
    ReadParams {
        path: PathBuf,
        source: std::io::Error,
    },
    ParamsContainNul {
        source: NulError,
    },
    OpenImage {
        path: PathBuf,
        source: image::ImageError,
    },
    SaveImage {
        path: PathBuf,
        source: image::ImageError,
    },
    LoadLibrary {
        path: PathBuf,
        source: libloading::Error,
    },
    LoadSymbol {
        path: PathBuf,
        source: libloading::Error,
    },
    ImageTooLarge {
        width: u32,
        height: u32,
    },
    InvalidImageBufferLength {
        expected: usize,
        actual: usize,
    },
}

impl fmt::Display for AppError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AppError::MissingFile { kind, path } => {
                write!(formatter, "{kind} does not exist: {}", path.display())
            }
            AppError::MissingOutputDirectory { path } => {
                write!(
                    formatter,
                    "output directory does not exist: {}",
                    path.display()
                )
            }
            AppError::InvalidPluginName { name } => write!(
                formatter,
                "plugin must be a bare name without path, prefix, or extension: {name}"
            ),
            AppError::MissingPluginLibrary { path } => {
                write!(
                    formatter,
                    "plugin library does not exist: {}",
                    path.display()
                )
            }
            AppError::ReadParams { path, source } => {
                write!(
                    formatter,
                    "failed to read params file {}: {source}",
                    path.display()
                )
            }
            AppError::ParamsContainNul { source } => {
                write!(
                    formatter,
                    "params file contains an interior NUL byte: {source}"
                )
            }
            AppError::OpenImage { path, source } => {
                write!(
                    formatter,
                    "failed to open image {}: {source}",
                    path.display()
                )
            }
            AppError::SaveImage { path, source } => {
                write!(
                    formatter,
                    "failed to save image {}: {source}",
                    path.display()
                )
            }
            AppError::LoadLibrary { path, source } => {
                write!(
                    formatter,
                    "failed to load plugin library {}: {source}",
                    path.display()
                )
            }
            AppError::LoadSymbol { path, source } => {
                write!(
                    formatter,
                    "failed to load process_image from {}: {source}",
                    path.display()
                )
            }
            AppError::ImageTooLarge { width, height } => write!(
                formatter,
                "image dimensions are too large for an RGBA buffer: {width}x{height}"
            ),
            AppError::InvalidImageBufferLength { expected, actual } => write!(
                formatter,
                "decoded image buffer length mismatch: expected {expected} bytes, got {actual}"
            ),
        }
    }
}

impl Error for AppError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            AppError::ReadParams { source, .. } => Some(source),
            AppError::ParamsContainNul { source } => Some(source),
            AppError::OpenImage { source, .. } => Some(source),
            AppError::SaveImage { source, .. } => Some(source),
            AppError::LoadLibrary { source, .. } => Some(source),
            AppError::LoadSymbol { source, .. } => Some(source),
            _ => None,
        }
    }
}
