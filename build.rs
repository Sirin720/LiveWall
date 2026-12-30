fn main() {
    let target = std::env::var("TARGET").unwrap_or_default();
    if target == "aarch64-unknown-linux-gnu" {
        println!("cargo:rustc-link-arg-bins=/home/sirin/youtfast/sysroot/lib/muos_compat.o");
        println!("cargo:rustc-link-arg-bins=-Wl,--wrap=acosf");
        println!("cargo:rustc-link-arg-bins=-Wl,--wrap=atan2f");
        println!("cargo:rustc-link-arg-bins=-Wl,--wrap=log10f");
        println!("cargo:rustc-link-arg-bins=-Wl,--wrap=pidfd_getpid");
        println!("cargo:rustc-link-arg-bins=-Wl,--wrap=pidfd_spawnp");
        println!("cargo:rustc-link-lib=SDL2");
        println!("cargo:rustc-link-lib=EGL");
        println!("cargo:rustc-link-lib=GLESv2");
        println!("cargo:rustc-link-lib=asound");
        println!("cargo:rustc-link-lib=m");
        println!("cargo:rustc-link-lib=dl");
        println!("cargo:rustc-link-lib=pthread");
    }
}
