//! Bindings to Spin's `variables` and `key-value` interfaces, and to its
//! `llm` interface with the feature of that name. A component built without
//! the feature imports none of its interface. They are generated, and
//! generated bindings call the component ABI through `unsafe`, so they sit
//! apart from the rest of herald, which forbids it. They carry no logic.

#[cfg(all(target_arch = "wasm32", target_os = "wasi"))]
#[allow(clippy::all, clippy::pedantic)]
mod bindings {
    #[cfg(feature = "llm")]
    wit_bindgen::generate!({
        world: "spin-llm",
        path: "wit",
        generate_all,
    });
    #[cfg(not(feature = "llm"))]
    wit_bindgen::generate!({
        world: "spin",
        path: "wit",
        generate_all,
    });
}

#[cfg(all(target_arch = "wasm32", target_os = "wasi"))]
pub use bindings::fermyon::spin::key_value;
#[cfg(all(target_arch = "wasm32", target_os = "wasi", feature = "llm"))]
pub use bindings::fermyon::spin::llm;
#[cfg(all(target_arch = "wasm32", target_os = "wasi"))]
pub use bindings::fermyon::spin::variables;
