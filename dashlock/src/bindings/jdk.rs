//! Minimal JDK standard library bindings verified against JDK 25 descriptors.

use mocha_jvm::{JvmObject, mocha_bind};

/// `java.lang.Math`.
#[mocha_bind("java/lang/Math")]
pub trait JMath {
    fn sin(a: f64) -> f64;
    fn cos(a: f64) -> f64;
    fn sqrt(a: f64) -> f64;
    fn abs(a: f64) -> f64;
    fn floor(a: f64) -> f64;
}

/// `java.lang.Integer`.
#[mocha_bind("java/lang/Integer")]
pub trait JInteger {
    #[rename("valueOf")]
    fn value_of(i: i32) -> JInteger;

    #[rename("intValue")]
    fn int_value(&self) -> i32;
}

/// `java.lang.reflect.Array` for type-safe array length / get / set in pure JVM bytecode.
#[mocha_bind("java/lang/reflect/Array")]
pub trait JReflectArray {
    #[rename("getLength")]
    fn get_length(array: JvmObject) -> i32;

    fn get(array: JvmObject, index: i32) -> JvmObject;

    fn set(array: JvmObject, index: i32, value: JvmObject);
}

/// `java.lang.Float`.
#[mocha_bind("java/lang/Float")]
pub trait JFloat {
    #[rename("valueOf")]
    fn value_of(f: f32) -> JFloat;
}

/// `java.lang.Boolean`.
#[mocha_bind("java/lang/Boolean")]
pub trait JBoolean {
    #[rename("valueOf")]
    fn value_of(b: bool) -> JBoolean;
}

/// `java.util.ArrayList`.
#[mocha_bind("java/util/ArrayList")]
pub trait JArrayList {
    #[java(ctor)]
    fn new() -> Self;
    fn add(&self, e: JvmObject) -> bool;
    fn remove(&self, o: JvmObject) -> bool;
    fn size(&self) -> i32;
    fn get(&self, index: i32) -> JvmObject;
}

/// `java.util.HashMap`.
#[mocha_bind("java/util/HashMap")]
pub trait JHashMap {
    #[java(ctor)]
    fn new() -> Self;
    fn get(&self, key: JvmObject) -> JvmObject;
    fn put(&self, key: JvmObject, value: JvmObject) -> JvmObject;
    fn remove(&self, key: JvmObject) -> JvmObject;
    fn clear(&self);
}

/// `java.util.function.BiConsumer`.
#[mocha_bind(interface = "java/util/function/BiConsumer")]
pub trait JBiConsumer {
    fn accept(&self, t: JvmObject, u: JvmObject);
}

/// `java.lang.System` helper for `System.arraycopy`.
#[mocha_bind("java/lang/System")]
pub trait JSystem {
    fn arraycopy(src: JvmObject, src_pos: i32, dest: JvmObject, dest_pos: i32, length: i32);
}
