//! Loads libcef at run time, with the same API on all platforms.
//!
//! macOS always does this. On Linux and Windows, the `runtime-linking` feature turns it on. The
//! executable then doesn't link to libcef. Every `cef_*` function of this crate is then a small
//! generated Rust function. It calls the real function through a table of addresses, and
//! [`load_library`] fills that table.
//!
//! CEF's C++ wrapper does the same on macOS, with `cef_load_library`. This crate used to build
//! the wrapper for that. `mac.rs` has Rust versions of the wrapper's functions, so code that
//! calls them still works.
//!
//! Without the feature, an executable on Linux or Windows links to libcef at build time, and the
//! system loads libcef when the process starts. [`load_library`] then does nothing, so code can
//! call it in all configurations.

use std::{
    error::Error,
    fmt,
    os::raw::c_int,
    path::{Path, PathBuf},
    sync::Mutex,
};

/// Where libcef is, relative to the folder that [`crate::get_cef_dir`] returns.
#[cfg(target_os = "macos")]
pub const LIBRARY_PATH: &str = "Chromium Embedded Framework.framework/Chromium Embedded Framework";

/// Where libcef is, relative to the folder that [`crate::get_cef_dir`] returns.
#[cfg(target_os = "windows")]
pub const LIBRARY_PATH: &str = "libcef.dll";

/// Where libcef is, relative to the folder that [`crate::get_cef_dir`] returns.
#[cfg(target_os = "linux")]
pub const LIBRARY_PATH: &str = "libcef.so";

/// The type of `cef_version_info`.
///
/// The bindings don't have it, because `wrapper.h` doesn't include its header.
#[cfg(runtime_loaded)]
type VersionInfoFn = unsafe extern "C" fn(entry: c_int) -> c_int;

/// Two threads must not load or unload at the same time.
static LOADING: Mutex<()> = Mutex::new(());

#[cfg(all(runtime_loaded, target_os = "linux", target_arch = "x86_64"))]
mod x86_64_unknown_linux_gnu;
#[cfg(all(runtime_loaded, target_os = "linux", target_arch = "x86_64"))]
pub use x86_64_unknown_linux_gnu::*;

#[cfg(all(runtime_loaded, target_os = "linux", target_arch = "aarch64"))]
mod aarch64_unknown_linux_gnu;
#[cfg(all(runtime_loaded, target_os = "linux", target_arch = "aarch64"))]
pub use aarch64_unknown_linux_gnu::*;

#[cfg(all(runtime_loaded, target_os = "linux", target_arch = "arm"))]
mod arm_unknown_linux_gnueabi;
#[cfg(all(runtime_loaded, target_os = "linux", target_arch = "arm"))]
pub use arm_unknown_linux_gnueabi::*;

#[cfg(all(runtime_loaded, target_os = "windows", target_arch = "x86_64"))]
mod x86_64_pc_windows_msvc;
#[cfg(all(runtime_loaded, target_os = "windows", target_arch = "x86_64"))]
pub use x86_64_pc_windows_msvc::*;

#[cfg(all(runtime_loaded, target_os = "windows", target_arch = "x86"))]
mod i686_pc_windows_msvc;
#[cfg(all(runtime_loaded, target_os = "windows", target_arch = "x86"))]
pub use i686_pc_windows_msvc::*;

#[cfg(all(runtime_loaded, target_os = "windows", target_arch = "aarch64"))]
mod aarch64_pc_windows_msvc;
#[cfg(all(runtime_loaded, target_os = "windows", target_arch = "aarch64"))]
pub use aarch64_pc_windows_msvc::*;

#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
mod x86_64_apple_darwin;
#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
pub use x86_64_apple_darwin::*;

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod aarch64_apple_darwin;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub use aarch64_apple_darwin::*;

#[cfg(target_os = "macos")]
mod mac;
// By name, so that they win over the linked functions of the same name in the bindings.
#[cfg(target_os = "macos")]
pub use mac::{
    cef_load_library, cef_scoped_library_loader_create, cef_scoped_library_loader_free,
    cef_scoped_sandbox_destroy, cef_scoped_sandbox_initialize, cef_unload_library,
};

/// Why [`load_library`] failed.
#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    /// The library at `path` could not be loaded.
    #[error("cannot load the CEF library: {}. Path: {path:?}", with_reason(source.as_ref()))]
    Library {
        /// The path that was given to [`load_library`].
        path: PathBuf,

        /// The reason the system gave.
        source: Box<dyn Error + Send + Sync>,
    },

    /// The library is another version of CEF than the one this crate was built for.
    #[error("the CEF library is version {found}, but this crate needs {expected}. Path: {path:?}")]
    Version {
        /// The path that was given to [`load_library`].
        path: PathBuf,

        /// The version this crate was built for.
        expected: CefVersion,

        /// The version of the library at `path`.
        found: CefVersion,
    },

    /// The library has no function called `name`.
    ///
    /// It is probably not the version of CEF that this crate was built for.
    #[error("the CEF library has no function {name:?}: {}", with_reason(source.as_ref()))]
    Function {
        /// The name of the missing function.
        name: &'static str,

        /// The reason the system gave.
        source: Box<dyn Error + Send + Sync>,
    },
}

/// The system could not unload libcef.
#[derive(Debug, thiserror::Error)]
#[error("cannot unload the CEF library")]
pub struct UnloadError;

/// A version of CEF, and the version of Chromium it is built on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CefVersion {
    /// The major, minor, and patch version of CEF.
    pub cef: [c_int; 3],

    /// The number of the CEF commit (`CEF_COMMIT_NUMBER`).
    pub commit_number: c_int,

    /// The major, minor, build, and patch version of Chromium.
    pub chromium: [c_int; 4],
}

impl CefVersion {
    /// The version that this crate was built for.
    pub const EXPECTED: Self = Self {
        cef: [
            crate::bindings::CEF_VERSION_MAJOR,
            crate::bindings::CEF_VERSION_MINOR,
            crate::bindings::CEF_VERSION_PATCH,
        ],
        commit_number: crate::bindings::CEF_COMMIT_NUMBER,
        chromium: [
            crate::bindings::CHROME_VERSION_MAJOR,
            crate::bindings::CHROME_VERSION_MINOR,
            crate::bindings::CHROME_VERSION_BUILD,
            crate::bindings::CHROME_VERSION_PATCH,
        ],
    };

    /// Reads the version of a loaded libcef through its `cef_version_info` function.
    ///
    /// # Safety
    /// `version_info` must be `cef_version_info` of a loaded libcef.
    #[cfg(runtime_loaded)]
    unsafe fn from_version_info(version_info: VersionInfoFn) -> Self {
        unsafe {
            Self {
                cef: [version_info(0), version_info(1), version_info(2)],
                commit_number: version_info(3),
                chromium: [
                    version_info(4),
                    version_info(5),
                    version_info(6),
                    version_info(7),
                ],
            }
        }
    }
}

impl fmt::Display for CefVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            cef: [major, minor, patch],
            commit_number,
            chromium: [chromium_major, chromium_minor, chromium_build, chromium_patch],
        } = self;
        write!(
            f,
            "{major}.{minor}.{patch}, commit {commit_number} (Chromium \
            {chromium_major}.{chromium_minor}.{chromium_build}.{chromium_patch})"
        )
    }
}

/// Fails if `found` is not the version that this crate was built for.
#[cfg(runtime_loaded)]
fn check_version(path: &Path, found: CefVersion) -> Result<(), LoadError> {
    if found == CefVersion::EXPECTED {
        Ok(())
    } else {
        Err(LoadError::Version {
            path: path.to_owned(),
            expected: CefVersion::EXPECTED,
            found,
        })
    }
}

/// Formats `err`, followed by its source if it has one.
///
/// `libloading` keeps the reason that the system gave in the error's source.
fn with_reason(err: &dyn Error) -> String {
    match err.source() {
        Some(reason) => format!("{err}: {reason}"),
        None => err.to_string(),
    }
}

/// Loads libcef from `path`, for example `<cef dir>/`[`LIBRARY_PATH`].
///
/// Call this once, before any other function of CEF. Do it in every process, so also in the
/// helper processes that CEF starts. It does nothing if libcef is already loaded.
///
/// It fails if the file can't be loaded, if it is another version of CEF than the one this crate
/// was built for (see [`CefVersion::EXPECTED`]), or if it lacks a function that the bindings know.
///
/// On Linux and Windows without the `runtime-linking` feature, libcef is linked at build time.
/// The system then loaded it when the process started, and this function does nothing.
///
/// # Safety
/// Loading a library runs its start-up code, so `path` must be a libcef.
pub unsafe fn load_library(path: &Path) -> Result<(), LoadError> {
    let _guard = LOADING.lock().unwrap_or_else(|poison| poison.into_inner());
    if is_library_loaded() {
        Ok(())
    } else {
        unsafe { platform::load(path) }
    }
}

/// Is libcef loaded?
///
/// This is `true` after [`load_library`] loaded it. It is always `true` if libcef is linked at
/// build time.
pub fn is_library_loaded() -> bool {
    platform::is_loaded()
}

/// Unloads libcef. Only macOS can do this.
///
/// On Linux and Windows, libcef stays loaded until the process ends. Unloading it crashed on
/// Windows when we tried it.
///
/// It does nothing if libcef is not loaded.
///
/// # Safety
/// No function of CEF may be called after this, until [`load_library`] loads it again.
#[cfg(target_os = "macos")]
pub unsafe fn unload_library() -> Result<(), UnloadError> {
    let _guard = LOADING.lock().unwrap_or_else(|poison| poison.into_inner());
    unsafe { platform::unload() }
}

/// libcef is linked at build time, so the system loads it when the process starts.
#[cfg(not(runtime_loaded))]
mod platform {
    use super::LoadError;
    use std::path::Path;

    /// Does nothing, because libcef is already loaded.
    pub(super) unsafe fn load(_path: &Path) -> Result<(), LoadError> {
        Ok(())
    }

    /// Always `true`, because the process can't start without libcef.
    pub(super) fn is_loaded() -> bool {
        true
    }
}

/// Loads libcef with `libloading`, and keeps the addresses of its functions in [`Functions`].
#[cfg(runtime_loaded)]
mod platform {
    use super::{check_version, CefVersion, Functions, LoadError, VersionInfoFn};
    use std::{
        path::Path,
        ptr,
        sync::atomic::{AtomicPtr, Ordering},
    };

    /// The loaded libcef.
    struct Loaded {
        /// The addresses of the functions of libcef.
        functions: Functions,

        /// Keeps libcef loaded.
        _library: libloading::Library,
    }

    /// The loaded libcef, or null. [`load`] leaks a box into it.
    ///
    /// It isn't a `OnceLock`, because `unload` on macOS takes the box back.
    static LOADED: AtomicPtr<Loaded> = AtomicPtr::new(ptr::null_mut());

    /// Loads libcef from `path`, checks its version, and looks up all its functions.
    pub(super) unsafe fn load(path: &Path) -> Result<(), LoadError> {
        let library = unsafe { open(path) }?;

        // Before the other functions, so that another version gives a clear error.
        let version_info: VersionInfoFn =
            unsafe { super::function(&library, "cef_version_info\0") }?;
        check_version(path, unsafe { CefVersion::from_version_info(version_info) })?;

        let functions = unsafe { Functions::load(&library) }?;
        let loaded = Box::new(Loaded {
            functions,
            _library: library,
        });
        LOADED.store(Box::into_raw(loaded), Ordering::Release);
        Ok(())
    }

    /// Did [`load`] load libcef, and is it still loaded?
    pub(super) fn is_loaded() -> bool {
        !LOADED.load(Ordering::Acquire).is_null()
    }

    /// Unloads libcef, if it is loaded.
    #[cfg(target_os = "macos")]
    pub(super) unsafe fn unload() -> Result<(), super::UnloadError> {
        let loaded = LOADED.swap(ptr::null_mut(), Ordering::AcqRel);
        if loaded.is_null() {
            return Ok(());
        }
        let Loaded { _library, .. } = *unsafe { Box::from_raw(loaded) };
        _library.close().map_err(|_err| super::UnloadError)
    }

    /// Opens the library at `path`, without looking up any function.
    pub(super) unsafe fn open(path: &Path) -> Result<libloading::Library, LoadError> {
        #[cfg(target_os = "windows")]
        let library = {
            use libloading::os::windows::{Library, LOAD_WITH_ALTERED_SEARCH_PATH};

            // libcef.dll needs other DLLs from its own folder. With this flag Windows looks there
            // first. The flag only works with an absolute path.
            let absolute_path = std::path::absolute(path).map_err(|source| LoadError::Library {
                path: path.to_owned(),
                source: Box::new(source),
            })?;
            unsafe { Library::load_with_flags(absolute_path, LOAD_WITH_ALTERED_SEARCH_PATH) }
                .map(libloading::Library::from)
        };

        #[cfg(target_os = "linux")]
        let library = {
            use libloading::os::unix::{Library, RTLD_LOCAL, RTLD_NOW};

            // `RTLD_LOCAL` is what CEF's own loader uses on macOS. It keeps the names in libcef
            // out of the way of other libraries.
            unsafe { Library::open(Some(path), RTLD_NOW | RTLD_LOCAL) }
                .map(libloading::Library::from)
        };

        #[cfg(target_os = "macos")]
        let library = {
            use libloading::os::unix::{Library, RTLD_LAZY, RTLD_LOCAL};

            // Look up names in this library only, and not in the ones that it loads.
            const RTLD_FIRST: std::os::raw::c_int = 0x100;

            // Also resolves symlinks.
            let canonical_path = path.canonicalize().map_err(|source| LoadError::Library {
                path: path.to_owned(),
                source: Box::new(source),
            })?;
            // These are the flags of `cef_load_library` in CEF's C++ wrapper.
            unsafe { Library::open(Some(canonical_path), RTLD_LAZY | RTLD_LOCAL | RTLD_FIRST) }
                .map(libloading::Library::from)
        };

        library.map_err(|source| LoadError::Library {
            path: path.to_owned(),
            source: Box::new(source),
        })
    }

    /// The functions of libcef.
    ///
    /// Panics if [`load`] has not loaded libcef.
    #[inline]
    pub(super) fn functions() -> &'static Functions {
        let loaded = LOADED.load(Ordering::Acquire);
        if loaded.is_null() {
            not_loaded();
        }
        // Only `unload` frees this, and nothing may call into CEF once it runs.
        unsafe { &(*loaded).functions }
    }

    /// The callers are `extern "C"`, so this panic aborts the process after it printed the message.
    #[cold]
    #[inline(never)]
    fn not_loaded() -> ! {
        panic!(
            "A CEF function was called before libcef was loaded. \
            The `runtime-linking` feature of `cef` or `cef-dll-sys` is on. \
            One of your dependencies may have turned it on. \
            With this feature, every process must first call \
            `cef::library_loader::LibraryLoader::load` (or `cef_dll_sys::load_library`)."
        )
    }
}

// Used by the generated functions.
#[cfg(runtime_loaded)]
use platform::functions;

/// Looks up the function `name` in `library`.
///
/// `name` ends with a NUL byte, which the lookup needs.
#[cfg(runtime_loaded)]
unsafe fn function<T: Copy>(
    library: &libloading::Library,
    name: &'static str,
) -> Result<T, LoadError> {
    match unsafe { library.get::<T>(name.as_bytes()) } {
        Ok(function) => Ok(*function),
        Err(source) => Err(LoadError::Function {
            name: name.trim_end_matches('\0'),
            source: Box::new(source),
        }),
    }
}

#[cfg(all(test, runtime_loaded))]
mod tests {
    use super::*;

    #[test]
    fn test_missing_library() {
        let path = Path::new("no-such-folder").join(LIBRARY_PATH);
        let err = unsafe { platform::load(&path) }.expect_err("loaded a library that isn't there");
        let LoadError::Library { source, .. } = &err else {
            panic!("expected `LoadError::Library`, got {err:?}");
        };
        let message = err.to_string();
        assert!(message.ends_with(&format!("{path:?}")), "{message}");
        assert!(message.contains(&source.to_string()), "{message}");
        if let Some(reason) = source.source() {
            assert!(message.contains(&reason.to_string()), "{message}");
        }
    }

    #[test]
    fn test_other_version() {
        let path = Path::new(LIBRARY_PATH);
        assert!(check_version(path, CefVersion::EXPECTED).is_ok());

        let found = CefVersion {
            commit_number: CefVersion::EXPECTED.commit_number + 1,
            ..CefVersion::EXPECTED
        };
        let err = check_version(path, found).expect_err("accepted another commit of CEF");
        assert!(matches!(err, LoadError::Version { .. }));
        let message = err.to_string();
        assert!(message.contains(&found.to_string()), "{message}");
        assert!(
            message.contains(&CefVersion::EXPECTED.to_string()),
            "{message}"
        );
        assert!(message.ends_with(&format!("{path:?}")), "{message}");
    }
}
