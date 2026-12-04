//! The CEF archive that the bindings of this crate were made from.
//!
//! An app that builds without CEF must get CEF itself. It can download [`ARCHIVE_NAME`] from
//! CEF's build server (<https://cef-builds.spotifycdn.com>), and compare the SHA-1 of the
//! download with [`ARCHIVE_SHA1`]. The app then knows the SHA-1 at build time, and does not need
//! to trust the server for it. [`ARCHIVE_SIZE`] lets the app say how big the download is
//! before it starts.

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod x86_64_unknown_linux_gnu;
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub use x86_64_unknown_linux_gnu::*;

#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
mod aarch64_unknown_linux_gnu;
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
pub use aarch64_unknown_linux_gnu::*;

#[cfg(all(target_os = "linux", target_arch = "arm"))]
mod arm_unknown_linux_gnueabi;
#[cfg(all(target_os = "linux", target_arch = "arm"))]
pub use arm_unknown_linux_gnueabi::*;

#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
mod x86_64_pc_windows_msvc;
#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
pub use x86_64_pc_windows_msvc::*;

#[cfg(all(target_os = "windows", target_arch = "x86"))]
mod i686_pc_windows_msvc;
#[cfg(all(target_os = "windows", target_arch = "x86"))]
pub use i686_pc_windows_msvc::*;

#[cfg(all(target_os = "windows", target_arch = "aarch64"))]
mod aarch64_pc_windows_msvc;
#[cfg(all(target_os = "windows", target_arch = "aarch64"))]
pub use aarch64_pc_windows_msvc::*;

#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
mod x86_64_apple_darwin;
#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
pub use x86_64_apple_darwin::*;

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod aarch64_apple_darwin;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub use aarch64_apple_darwin::*;

// The bindings and the archive must be of the same CEF build. `update-bindings --download`
// writes both.
const _: () = assert!(
    is_archive_of(ARCHIVE_NAME.as_bytes(), crate::bindings::CEF_VERSION),
    "`sys/src/archive` is of another CEF build than `sys/src/bindings`. \
    Run `update-bindings` with `--bindgen --download` for this target."
);

/// Is `name` the archive of the CEF build `version`?
///
/// `version` is `CEF_VERSION` from the bindings, which ends with a NUL byte. The archive is
/// called `cef_binary_<version>_<platform>_minimal.tar.bz2`.
const fn is_archive_of(name: &[u8], version: &[u8]) -> bool {
    const PREFIX: &[u8] = b"cef_binary_";

    if version.is_empty() || version[version.len() - 1] != 0 {
        return false;
    }
    let version_len = version.len() - 1;
    if name.len() <= PREFIX.len() + version_len {
        return false;
    }

    let mut i = 0;
    while i < PREFIX.len() {
        if name[i] != PREFIX[i] {
            return false;
        }
        i += 1;
    }

    let mut i = 0;
    while i < version_len {
        if name[PREFIX.len() + i] != version[i] {
            return false;
        }
        i += 1;
    }

    name[PREFIX.len() + version_len] == b'_'
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_archive_of() {
        let name = b"cef_binary_1.2.3+gabc+chromium-4.5.6.7_linux64_minimal.tar.bz2";
        assert!(is_archive_of(name, b"1.2.3+gabc+chromium-4.5.6.7\0"));

        // Another build, a longer version, and a version without the NUL byte.
        assert!(!is_archive_of(name, b"1.2.4+gabc+chromium-4.5.6.7\0"));
        assert!(!is_archive_of(name, b"1.2.3+gabc+chromium-4.5.6.70\0"));
        assert!(!is_archive_of(name, b"1.2.3+gabc+chromium-4.5.6.7"));
        assert!(!is_archive_of(name, b"1.2.3+gabc\0"));
        assert!(!is_archive_of(b"cef_binary_", b"\0"));
    }

    #[test]
    fn test_sha1_format() {
        assert_eq!(ARCHIVE_SHA1.len(), 40);
        assert!(ARCHIVE_SHA1
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)));
    }
}
