fn main() -> anyhow::Result<()> {
    cfg_aliases::cfg_aliases! {
        // libcef is loaded at run time, by our own loader. macOS always does this.
        // Otherwise it is linked at build time.
        runtime_loaded: { any(target_os = "macos", feature = "runtime-linking") },
    }

    #[cfg(not(feature = "dox"))]
    build_cef()?;

    Ok(())
}

/// Finds or downloads the CEF distribution, and tells cargo what to link.
///
/// On Linux and Windows it also copies the CEF runtime files to the target folder.
///
/// A build that loads libcef at run time needs nothing from CEF. That is every build for macOS,
/// and a build for Linux or Windows with `runtime-linking`. If the `build-download` feature is
/// off and `CEF_PATH` has no CEF, this function then does nothing.
#[cfg(not(feature = "dox"))]
fn build_cef() -> anyhow::Result<()> {
    use download_cef::OsAndArch;
    use std::{
        env, fs,
        path::{Path, PathBuf},
    };

    println!("cargo::rerun-if-changed=build.rs");

    let target = env::var("TARGET")?;
    let os_arch = OsAndArch::try_from(target.as_str())?;

    println!("cargo::rerun-if-env-changed=FLATPAK");
    println!("cargo::rerun-if-env-changed=NIX_CEF_BINARY");
    println!("cargo::rerun-if-env-changed=CEF_PATH");
    let package_version = env::var("CARGO_PKG_VERSION")?;
    let cef_version = download_cef::default_version(&package_version);

    // With `runtime-linking` the app loads libcef itself, so the linker must not ask for it.
    // macOS always loads it at run time.
    let link_libcef = os_arch.os != "macos" && cfg!(not(feature = "runtime-linking"));
    // A build that links to libcef needs it, so it downloads CEF also without `build-download`.
    let may_download = link_libcef || cfg!(feature = "build-download");

    let check_archive = |path: &Path| -> anyhow::Result<()> {
        download_cef::check_archive_json(&package_version, &path.to_string_lossy())?;
        Ok(())
    };

    let resolve_cef_dir = |location: &Path| -> anyhow::Result<Option<PathBuf>> {
        let cef_dir = location.join(os_arch.to_string());

        if !fs::exists(&cef_dir)? {
            if !may_download {
                return Ok(None);
            }

            if env::var("NIX_CEF_BINARY").is_ok() {
                download_cef::install_nix_cef(&cef_version, &cef_dir, false)?;
            } else {
                use download_cef::CefIndex;

                let download_url = download_cef::default_download_url();
                let index = CefIndex::download_from(&download_url)?;
                let platform = index.platform(&target)?;
                let version = platform.version(&cef_version)?;

                let archive = version.download_archive_from(&download_url, location, false)?;
                let extracted_dir =
                    download_cef::extract_target_archive(&target, &archive, location, false)?;
                let extracted_dir_canonical = fs::canonicalize(&extracted_dir)?;
                let cef_dir_canonical = fs::canonicalize(&cef_dir)?;
                if extracted_dir_canonical != cef_dir_canonical {
                    return Err(anyhow::anyhow!(
                        "extracted dir {extracted_dir_canonical:?} does not match cef_dir {cef_dir_canonical:?}",
                    ));
                }

                version.write_archive_json(extracted_dir)?;
            }
        }

        Ok(Some(cef_dir))
    };

    let resolve_from_versioned = |configured_path: &Path| -> anyhow::Result<Option<PathBuf>> {
        let versioned_location = configured_path.join(&cef_version);
        let Some(resolved) = resolve_cef_dir(&versioned_location)? else {
            return Ok(None);
        };
        println!(
            "Using versioned CEF path from environment: {}",
            resolved.display()
        );
        check_archive(&resolved)?;
        Ok(Some(resolved))
    };

    let download_to_versioned =
        |configured_path: &Path, reason: &str| -> anyhow::Result<Option<PathBuf>> {
            if !may_download {
                println!("{reason}, and the `build-download` feature is off");
                return Ok(None);
            }

            let versioned_location = configured_path.join(&cef_version);
            println!(
                "{reason}, downloading archive to: {}",
                versioned_location.display()
            );
            let resolved = resolve_cef_dir(&versioned_location)?;
            if let Some(resolved) = &resolved {
                println!("Using downloaded CEF path: {}", resolved.display());
            }
            Ok(resolved)
        };

    let out_dir = PathBuf::from(env::var("OUT_DIR")?);

    let cef_dir = if env::var("FLATPAK").is_ok() {
        let cef_path = String::from("/usr/lib");
        println!("Using CEF path from FLATPAK: {cef_path}");
        let cef_path = PathBuf::from(cef_path);
        check_archive(&cef_path)?;
        Some(cef_path)
    } else if let Ok(cef_path) = env::var("CEF_PATH") {
        let configured_path = PathBuf::from(cef_path);
        if fs::exists(&configured_path)? {
            let versioned_location = configured_path.join(&cef_version);
            if fs::exists(&versioned_location)? {
                resolve_from_versioned(&configured_path)?
            } else {
                println!(
                    "Using CEF path from environment: {}",
                    configured_path.display()
                );
                match check_archive(&configured_path) {
                    Ok(()) => Some(configured_path),
                    Err(error) => download_to_versioned(
                        &configured_path,
                        &format!("CEF_PATH is invalid ({error})"),
                    )?,
                }
            }
        } else {
            download_to_versioned(&configured_path, "CEF_PATH does not exist")?
        }
    } else {
        resolve_cef_dir(&out_dir)?
    };

    let Some(cef_dir) = cef_dir else {
        println!("Building without CEF");
        return Ok(());
    };

    // TODO: far from ideal, but there's no other way to get the target dir, see <https://github.com/rust-lang/cargo/issues/9661>
    let target_dir = out_dir
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap();

    let cef_dir_str = cef_dir.to_string_lossy().into_owned();

    // Re-run when the resolved CEF directory changes/deletes.
    println!("cargo::rerun-if-changed={cef_dir_str}");

    println!("cargo::metadata=CEF_DIR={cef_dir_str}");
    println!("cargo::rustc-link-search=native={cef_dir_str}");

    match os_arch.os {
        "linux" => {
            // On Windows and Linux the cef files usually have to be next to the main binary.
            // On macOS it's more complicated so we'll leave it to tools like tauri-cli for now.
            copy_cef_runtime_files(&cef_dir, target_dir)?;

            if link_libcef {
                println!("cargo::rustc-link-lib=dylib=cef");
            }
        }
        "windows" => {
            // On Windows and Linux the cef files usually have to be next to the main binary.
            // On macOS it's more complicated so we'll leave it to tools like tauri-cli for now.
            copy_cef_runtime_files(&cef_dir, target_dir)?;

            if link_libcef {
                println!("cargo::rustc-link-lib=dylib=libcef");
            }
        }
        "macos" => {}
        os => unimplemented!("unknown target {os}"),
    }

    Ok(())
}

#[cfg(not(feature = "dox"))]
fn copy_directory(src: &std::path::Path, dest: &std::path::Path) -> Result<(), std::io::Error> {
    std::fs::create_dir_all(dest)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        if entry.path().is_file() {
            let dest = dest.join(entry.file_name());
            if dest.is_file() {
                std::fs::remove_file(&dest)?;
            }
            std::fs::copy(entry.path(), dest)?;
        }
    }
    Ok(())
}

#[cfg(not(feature = "dox"))]
fn copy_cef_runtime_files(
    cef_dir: &std::path::Path,
    target_dir: &std::path::Path,
) -> Result<(), std::io::Error> {
    copy_directory(cef_dir, target_dir)?;

    const LOCALES_DIR: &str = "locales";
    copy_directory(&cef_dir.join(LOCALES_DIR), &target_dir.join(LOCALES_DIR))?;

    Ok(())
}
