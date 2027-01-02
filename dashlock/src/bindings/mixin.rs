//! SpongePowered Mixin annotation and callback bindings.

use mocha_jvm::{JvmObject, mocha_annotation, mocha_bind};

/// `@org.spongepowered.asm.mixin.Mixin` (`@Retention(RetentionPolicy.CLASS)`).
#[mocha_annotation("org/spongepowered/asm/mixin/Mixin", invisible)]
pub struct Mixin {
    pub targets: &'static [&'static str],
}

/// `@org.spongepowered.asm.mixin.Shadow`.
#[mocha_annotation("org/spongepowered/asm/mixin/Shadow", invisible)]
pub struct Shadow;

/// `@org.spongepowered.asm.mixin.Unique`.
#[mocha_annotation("org/spongepowered/asm/mixin/Unique", invisible)]
pub struct Unique;

/// `@org.spongepowered.asm.mixin.injection.At`.
#[mocha_annotation("org/spongepowered/asm/mixin/injection/At")]
pub struct At(pub &'static str);

/// `@org.spongepowered.asm.mixin.injection.At` with an explicit injection target.
#[mocha_annotation("org/spongepowered/asm/mixin/injection/At")]
pub struct AtTarget {
    pub value: &'static str,
    pub target: &'static str,
}

/// `@org.spongepowered.asm.mixin.injection.Inject`.
#[mocha_annotation("org/spongepowered/asm/mixin/injection/Inject")]
pub struct Inject {
    pub method: &'static [&'static str],
    pub at: Vec<At>,
    pub cancellable: bool,
    pub require: i32,
}

/// `@org.spongepowered.asm.mixin.injection.Inject` with an explicit `AtTarget`.
#[mocha_annotation("org/spongepowered/asm/mixin/injection/Inject")]
pub struct InjectTarget {
    pub method: &'static [&'static str],
    pub at: Vec<AtTarget>,
    pub cancellable: bool,
    pub require: i32,
}

/// `@org.spongepowered.asm.mixin.injection.Redirect`.
#[mocha_annotation("org/spongepowered/asm/mixin/injection/Redirect")]
pub struct Redirect {
    pub method: &'static [&'static str],
    pub at: Vec<AtTarget>,
    pub require: i32,
}

/// `org.spongepowered.asm.mixin.injection.callback.CallbackInfo`.
#[mocha_bind("org/spongepowered/asm/mixin/injection/callback/CallbackInfo")]
pub trait CallbackInfo {
    fn cancel(&self);
}

/// `org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable`.
#[mocha_bind("org/spongepowered/asm/mixin/injection/callback/CallbackInfoReturnable")]
pub trait CallbackInfoReturnable {
    #[rename("getReturnValueF")]
    fn get_return_value_f(&self) -> f32;

    #[rename("setReturnValue")]
    fn set_return_value(&self, value: JvmObject);
}
