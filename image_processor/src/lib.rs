pub mod error;
pub mod plugin_loader;

use std::{
    ffi::CString,
    fs,
    path::{Path, PathBuf},
};

use clap::Parser;
use image::ImageFormat;
use plugin_interface::rgba_buffer_len;

use crate::{error::AppError, plugin_loader::LoadedPlugin};

#[derive(Debug, Parser)]
#[command(
    name = "image_processor",
    about = "Loads an image, applies a dynamically loaded RGBA plugin, and saves PNG output"
)]
pub struct Cli {
    #[arg(long, value_name = "PNG")]
    input: PathBuf,

    #[arg(long, value_name = "PNG")]
    output: PathBuf,

    #[arg(long, value_name = "NAME")]
    plugin: String,

    #[arg(long, value_name = "FILE")]
    params: PathBuf,

    #[arg(long, value_name = "DIR", default_value = "target/debug")]
    plugin_path: PathBuf,
}

pub fn run(cli: Cli) -> Result<(), AppError> {
    ensure_file_exists("input image", &cli.input)?;
    ensure_file_exists("params file", &cli.params)?;

    if let Some(parent) = cli.output.parent()
        && !parent.as_os_str().is_empty()
        && !parent.exists()
    {
        return Err(AppError::MissingOutputDirectory {
            path: parent.to_path_buf(),
        });
    }

    let params = fs::read_to_string(&cli.params).map_err(|source| AppError::ReadParams {
        path: cli.params.clone(),
        source,
    })?;
    let c_params = CString::new(params).map_err(|source| AppError::ParamsContainNul { source })?;

    let mut image = image::open(&cli.input)
        .map_err(|source| AppError::OpenImage {
            path: cli.input.clone(),
            source,
        })?
        .into_rgba8();

    let (width, height) = image.dimensions();
    let expected_len =
        rgba_buffer_len(width, height).ok_or(AppError::ImageTooLarge { width, height })?;
    if image.as_raw().len() != expected_len {
        return Err(AppError::InvalidImageBufferLength {
            expected: expected_len,
            actual: image.as_raw().len(),
        });
    }

    let plugin = LoadedPlugin::load(&cli.plugin_path, &cli.plugin)?;

    unsafe {
        plugin.process_image(width, height, image.as_mut_ptr(), c_params.as_ptr());
    }

    image
        .save_with_format(&cli.output, ImageFormat::Png)
        .map_err(|source| AppError::SaveImage {
            path: cli.output.clone(),
            source,
        })?;

    Ok(())
}

fn ensure_file_exists(kind: &'static str, path: &Path) -> Result<(), AppError> {
    if path.is_file() {
        Ok(())
    } else {
        Err(AppError::MissingFile {
            kind,
            path: path.to_path_buf(),
        })
    }
}
