//! Bindings to Spin's `postgres`, `variables` and `key-value` interfaces,
//! and to its `sqlite` and `llm` interfaces with the features of those
//! names. A component built without a feature imports none of its
//! interface. They are generated, and generated bindings call the component
//! ABI through `unsafe`, so they sit apart from the rest of herald, which
//! forbids it. They carry no logic.

#[cfg(all(target_arch = "wasm32", target_os = "wasi"))]
#[allow(clippy::all, clippy::pedantic)]
mod bindings {
    #[cfg(all(feature = "sqlite", feature = "llm"))]
    wit_bindgen::generate!({
        world: "stores",
        path: "wit",
        generate_all,
    });
    #[cfg(all(feature = "sqlite", not(feature = "llm")))]
    wit_bindgen::generate!({
        world: "postgres-sqlite",
        path: "wit",
        generate_all,
    });
    #[cfg(all(not(feature = "sqlite"), feature = "llm"))]
    wit_bindgen::generate!({
        world: "postgres-llm",
        path: "wit",
        generate_all,
    });
    #[cfg(not(any(feature = "sqlite", feature = "llm")))]
    wit_bindgen::generate!({
        world: "postgres",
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
#[cfg(all(target_arch = "wasm32", target_os = "wasi"))]
pub use bindings::spin::postgres::postgres;
#[cfg(all(target_arch = "wasm32", target_os = "wasi", feature = "sqlite"))]
pub use bindings::spin::sqlite::sqlite;
