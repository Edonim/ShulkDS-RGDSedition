fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        // Horizon 26.4.1 uses >260 `thread_local!` statics across its crates while Android Bionic
        // only provides 128 process-wide `pthread_key_t` slots (many already taken by ART/GLES).
        // Wrap the cdylib's `pthread_key_*` calls with our single-key TLS multiplexer in
        // `android_tls_mux.rs` so `libhorizon_android.so` consumes only 1 Bionic TLS key.
        println!("cargo:rustc-cdylib-link-arg=-Wl,--wrap=pthread_key_create");
        println!("cargo:rustc-cdylib-link-arg=-Wl,--wrap=pthread_key_delete");
        println!("cargo:rustc-cdylib-link-arg=-Wl,--wrap=pthread_getspecific");
        println!("cargo:rustc-cdylib-link-arg=-Wl,--wrap=pthread_setspecific");
    }
}
