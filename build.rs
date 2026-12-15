use std::{env, fs, path::PathBuf, process::Command};

fn run(cmd: &mut Command) {
    let status = cmd.status().unwrap_or_else(|e| {
        panic!("No se pudo ejecutar {cmd:?} ({e}). Prepará el entorno con scripts/Build.ps1 -LocalRust.")
    });
    assert!(
        status.success(),
        "Falló la compilación de recursos en {cmd:?}"
    );
}

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    println!("cargo:rerun-if-changed=assets/cleave.rc");
    println!("cargo:rerun-if-changed=web/cleave.ico");
    println!("cargo:rerun-if-changed=Cargo.toml");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let version = env!("CARGO_PKG_VERSION");
    let numbers = format!(
        "{},{},{},0",
        env!("CARGO_PKG_VERSION_MAJOR"),
        env!("CARGO_PKG_VERSION_MINOR"),
        env!("CARGO_PKG_VERSION_PATCH")
    );
    let rc = out.join("cleave.rc");
    let resource = out.join("cleave.res");
    let template = include_str!("assets/cleave.rc");
    fs::write(
        &rc,
        template
            .replace("@VERSION@", version)
            .replace("@NUM_VERSION@", &numbers),
    )
    .unwrap();

    let object = if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        run(Command::new("rc.exe")
            .args(["/nologo", "/fo"])
            .arg(&resource)
            .arg(rc));
        resource
    } else {
        let object = out.join("cleave-res.obj");
        run(Command::new("llvm-rc.exe")
            .args(["/no-preprocess", "/fo"])
            .arg(&resource)
            .arg(rc));
        run(Command::new("llvm-cvtres.exe")
            .arg("/machine:x64")
            .arg(format!("/out:{}", object.display()))
            .arg(resource));
        object
    };
    println!("cargo:rustc-link-arg-bin=cleave={}", object.display());
}
