//! Voicelet self-written native Rust GPU engine (wgpu/DX12, native Rust).
//!
//! Phase 1: Qwen3-ASR 0.6B int8 engine reading the shared sherpa model package
//! in place (no second weight copy, no extra model download).
//!
//! Phase 2: [`service`] wraps the engine in an independent `voicelet-gpu`
//! worker thread with a request/status channel API for the main app.

pub mod engine;
pub mod gpu;
pub mod mel;
pub mod onnx;
pub mod service;
pub mod tokenizer;
pub mod wgsl;
