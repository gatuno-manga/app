//! The `uniffi-bindgen` command, built from the workspace so its version
//! always matches the `uniffi` crate the `ffi` library links.

fn main() {
    uniffi::uniffi_bindgen_main();
}
