use std::{
    os::raw::c_char,
    path::{Path, PathBuf},
};

use libloading::{Library, Symbol};
use plugin_interface::{PROCESS_IMAGE_SYMBOL, ProcessImageFn};

use crate::error::AppError;

pub struct LoadedPlugin {
    _library: Library,
    process_image: ProcessImageFn,
}

impl LoadedPlugin {
    pub fn load(plugin_dir: impl AsRef<Path>, plugin_name: &str) -> Result<Self, AppError> {
        validate_plugin_name(plugin_name)?;

        let library_path = plugin_dir.as_ref().join(library_filename(plugin_name));
        if !library_path.is_file() {
            return Err(AppError::MissingPluginLibrary { path: library_path });
        }

        let library =
            unsafe { Library::new(&library_path) }.map_err(|source| AppError::LoadLibrary {
                path: library_path.clone(),
                source,
            })?;

        let process_image = unsafe {
            let symbol: Symbol<'_, ProcessImageFn> =
                library
                    .get(PROCESS_IMAGE_SYMBOL)
                    .map_err(|source| AppError::LoadSymbol {
                        path: library_path,
                        source,
                    })?;
            *symbol
        };

        Ok(Self {
            _library: library,
            process_image,
        })
    }

    /// Calls the loaded `process_image` symbol.
    ///
    /// # Safety
    ///
    /// `rgba_data` must point to a writable RGBA buffer of
    /// `width * height * 4` bytes, and `params` must point to a live,
    /// NUL-terminated C string for the full duration of the call.
    pub(crate) unsafe fn process_image(
        &self,
        width: u32,
        height: u32,
        rgba_data: *mut u8,
        params: *const c_char,
    ) {
        unsafe { (self.process_image)(width, height, rgba_data, params) };
    }
}

fn validate_plugin_name(plugin_name: &str) -> Result<(), AppError> {
    let looks_like_path = plugin_name.contains('/') || plugin_name.contains('\\');
    let has_extension = Path::new(plugin_name).extension().is_some();

    if plugin_name.is_empty() || looks_like_path || has_extension {
        Err(AppError::InvalidPluginName {
            name: plugin_name.to_owned(),
        })
    } else {
        Ok(())
    }
}

fn library_filename(plugin_name: &str) -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        PathBuf::from(format!("{plugin_name}.dll"))
    }

    #[cfg(target_os = "macos")]
    {
        PathBuf::from(format!("lib{plugin_name}.dylib"))
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        PathBuf::from(format!("lib{plugin_name}.so"))
    }
}

#[cfg(test)]
mod tests {
    use super::library_filename;

    #[test]
    fn constructs_platform_library_name() {
        let filename = library_filename("mirror");
        let filename = filename.to_string_lossy();

        #[cfg(target_os = "windows")]
        assert_eq!(filename, "mirror.dll");

        #[cfg(target_os = "macos")]
        assert_eq!(filename, "libmirror.dylib");

        #[cfg(all(unix, not(target_os = "macos")))]
        assert_eq!(filename, "libmirror.so");
    }
}
