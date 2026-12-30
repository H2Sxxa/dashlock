//! Dashlock — Deadlock-inspired pure-JVM movement engine & trinket modifier API
//! for Minecraft 26.4 (Fabric & NeoForge universal JAR).
//!
//! Zero native code: every class in this crate compiles directly to verified JVM bytecode.

pub mod api;
pub mod bindings;
pub mod client;
pub mod engine;
pub mod loader;
pub mod mixins;
pub mod network;

mocha_jvm::export!();
