// src/compiler/codegen/mod.rs
pub mod c_backend;

#[cfg(feature = "llvm")]
pub mod llvm_backend;
