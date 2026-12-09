use std::path::{Path, PathBuf};

pub use crate::sys::LoadError;

/// Loads the CEF library at run time.
///
/// On macOS, and with the `runtime-linking` feature, the process starts without libcef, and
/// [`Self::load`] loads it. Otherwise libcef is linked at build time, and [`Self::load`] does
/// nothing. So call [`Self::load`] in all configurations.
pub struct LibraryLoader {
    path: PathBuf,
}

impl LibraryLoader {
    /// Use the library that belongs to the executable at `path`.
    ///
    /// `path` is the path of the current executable.
    ///
    /// On macOS this is the framework of the app bundle that the executable is in. `helper`
    /// says if it is a helper app, which is in a bundle of its own inside the `Frameworks`
    /// folder of the main app.
    ///
    /// On Linux and Windows this is the library next to the executable, and `helper` is
    /// ignored.
    pub fn new(path: &Path, helper: bool) -> Self {
        let path = if cfg!(target_os = "macos") {
            let resolver = if helper { "../../.." } else { "../Frameworks" };
            path
                // Replaces the name of the executable, so `resolver` starts in its folder.
                .with_file_name(resolver)
                .join(crate::sys::LIBRARY_PATH)
        } else {
            path.with_file_name(crate::sys::LIBRARY_PATH)
        };

        Self { path }
    }

    /// Use the library at `path`, wherever it is.
    ///
    /// On macOS this is the binary inside the framework, on Linux `libcef.so`, and on Windows
    /// `libcef.dll`.
    pub fn from_library_path(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Loads the library.
    ///
    /// Call this in every process, before any other function of CEF.
    /// It does nothing if the library is already loaded.
    ///
    /// The library stays loaded until the process ends, also when the `LibraryLoader` is
    /// dropped. There is no way to unload it.
    ///
    /// # Safety
    /// Loading a library runs its start-up code, so the file that this `LibraryLoader` points
    /// to must be a CEF library.
    pub unsafe fn load(&self) -> Result<(), LoadError> {
        unsafe { crate::sys::load_library(&self.path) }
    }
}
