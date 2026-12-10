//! Generate the optional bindings from the installed LLNL Silo headers.

#[cfg(not(feature = "ffi"))]
fn main() {}

#[cfg(feature = "ffi")]
fn main() {
    use std::env;
    use std::path::PathBuf;

    println!("cargo:rerun-if-changed=wrapper.h");
    for key in ["SILO_LIB_DIR", "SILO_INCLUDE_DIR", "SILO_LIB_NAME"] {
        println!("cargo:rerun-if-env-changed={key}");
    }

    let include_override = env::var_os("SILO_INCLUDE_DIR").map(PathBuf::from);
    let lib_override = env::var_os("SILO_LIB_DIR").map(PathBuf::from);
    let lib_name = env::var("SILO_LIB_NAME").ok();
    let mut include_dirs = Vec::new();
    if let Some(lib_dir) = lib_override {
        let name = lib_name.unwrap_or_else(|| {
            ["siloh5", "silo"]
                .into_iter()
                .find(|name| {
                    ["dylib", "so", "a"]
                        .iter()
                        .any(|ext| lib_dir.join(format!("lib{name}.{ext}")).is_file())
                })
                .expect("SILO_LIB_DIR contains neither libsiloh5 nor libsilo")
                .to_owned()
        });
        println!("cargo:rustc-link-search=native={}", lib_dir.display());
        println!("cargo:rustc-link-lib={name}");
        if let Some(prefix) = lib_dir.parent() {
            include_dirs.push(prefix.join("include"));
        }
    } else {
        let candidates = lib_name
            .as_deref()
            .map_or_else(|| vec!["silo", "siloh5"], |name| vec![name]);
        let library = candidates.into_iter().find_map(|name| pkg_config::probe_library(name).ok())
            .expect("The ffi feature requires LLNL Silo. Install its development files or set SILO_LIB_DIR and SILO_INCLUDE_DIR.");
        include_dirs.extend(library.include_paths);
    }

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux")
        && env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu")
    {
        // Ubuntu's libsiloh5 uses the C++ ABI but omits libstdc++ from its
        // ELF dependencies. Retain it even with the linker's --as-needed.
        println!("cargo:rustc-link-arg=-Wl,--push-state,--no-as-needed,-lstdc++,--pop-state");
    }

    if let Some(include_dir) = include_override {
        include_dirs.insert(0, include_dir);
    }

    let bindings = bindgen::Builder::default()
        .header("wrapper.h")
        .clang_args(
            include_dirs
                .iter()
                .map(|path| format!("-I{}", path.display())),
        )
        .allowlist_function("DB.*")
        .allowlist_type("DB.*")
        .allowlist_var("DB_.*")
        .prepend_enum_name(false)
        .parse_callbacks(Box::new(bindgen::CargoCallbacks::new()))
        .generate()
        .expect("Unable to generate bindings from the installed Silo headers");

    // Bindgen 0.69 generates extern blocks using pre-Rust-2024 syntax.
    let bindings = bindings
        .to_string()
        .replace("extern \"C\" {", "unsafe extern \"C\" {");
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR"));
    std::fs::write(out.join("bindings.rs"), bindings).expect("Unable to write Silo bindings");
}
