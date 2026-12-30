//! Minimal hand-written JVM bindings for SpongePowered Mixin annotations and JDK helpers.
//! All Minecraft, Fabric, and NeoForge types come from the generated `*-26-4-sys` crates.

pub mod jdk;
pub mod mixin;

/// Convenience zero-cost cast helper for generated `#[mocha_bind]` handle structs.
pub trait TypedHandleExt: Sized {
    /// Reinterprets a typed JVM handle as another typed JVM handle (`checkcast` in bytecode).
    fn cast<T>(self) -> T;
    /// Returns `true` if the JVM object is an instance of `T` (`instanceof` in bytecode).
    fn is_instance<T>(&self) -> bool;
}

impl<S> TypedHandleExt for S {
    fn cast<T>(self) -> T {
        unreachable!("lowered by #[mocha_class_impl]")
    }

    fn is_instance<T>(&self) -> bool {
        unreachable!("lowered by #[mocha_class_impl]")
    }
}
