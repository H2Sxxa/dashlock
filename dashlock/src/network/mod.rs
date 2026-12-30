//! Loader-agnostic `dashlock:action` C2S `CustomPacketPayload` and `StreamCodec`
//! (100% pure JVM bytecode, shared by both Fabric and NeoForge).

use mc_26_4_sys::net::minecraft::network::FriendlyByteBuf;
use mc_26_4_sys::net::minecraft::network::codec::StreamCodec;
use mc_26_4_sys::net::minecraft::network::protocol::common::custom::{
    CustomPacketPayload, CustomPacketPayload_Type,
};
use mc_26_4_sys::net::minecraft::resources::Identifier;
use mocha_jvm::{JvmObject, JvmStatic, mocha_class, mocha_class_impl};

use crate::bindings::TypedHandleExt;
use crate::bindings::jdk::{JBiConsumer, JInteger};

/// Client-to-server payload notifying the server of a Dashlock movement action
/// so the server validates stamina, updates sliding pose, and grants anti-rubberband grace.
#[mocha_class("io/github/h2sxxa/dashlock/network/DashlockActionPayload", implements = [CustomPacketPayload])]
pub struct DashlockActionPayload {
    pub action: i32,
    pub sliding: bool,
}

#[mocha_class_impl]
impl DashlockActionPayload {
    pub const TYPE: JvmStatic<CustomPacketPayload_Type> = JvmStatic::new();
    pub const TYPE_INIT: JvmStatic<bool> = JvmStatic::new();

    pub fn get_type() -> CustomPacketPayload_Type {
        if !Self::TYPE_INIT.get() {
            let id: Identifier = Identifier::fromNamespaceAndPath("dashlock", "action");
            Self::TYPE.set(CustomPacketPayload_Type::new(id));
            Self::TYPE_INIT.set(true);
        }
        Self::TYPE.get()
    }

    pub fn new(action: i32, sliding: bool) -> Self {
        Self { action, sliding }
    }

    #[rename("type")]
    pub fn payload_type(&self) -> CustomPacketPayload_Type {
        Self::get_type()
    }
}

/// `StreamCodec<FriendlyByteBuf, DashlockActionPayload>` compiled to pure JVM bytecode.
#[mocha_class("io/github/h2sxxa/dashlock/network/DashlockActionCodec", implements = [StreamCodec])]
pub struct DashlockActionCodec;

#[mocha_class_impl]
impl DashlockActionCodec {
    pub fn new() -> Self {
        Self
    }

    pub fn decode(&self, raw_buf: JvmObject) -> JvmObject {
        let buf: FriendlyByteBuf = raw_buf.cast::<FriendlyByteBuf>();
        let action: i32 = FriendlyByteBuf::readVarInt(buf);
        let sliding: bool = FriendlyByteBuf::readBoolean(buf);
        let payload: DashlockActionPayload = DashlockActionPayload::new(action, sliding);
        payload.cast::<JvmObject>()
    }

    pub fn encode(&self, raw_buf: JvmObject, raw_val: JvmObject) {
        let buf: FriendlyByteBuf = raw_buf.cast::<FriendlyByteBuf>();
        let payload: DashlockActionPayload = raw_val.cast::<DashlockActionPayload>();
        let _b1: FriendlyByteBuf = FriendlyByteBuf::writeVarInt(buf, payload.action);
        let _b2: FriendlyByteBuf = FriendlyByteBuf::writeBoolean(buf, payload.sliding);
    }
}

/// Loader-neutral bridge holding the active loader's client-to-server packet sender.
#[mocha_class("io/github/h2sxxa/dashlock/network/DashlockNetworkBridge")]
pub struct DashlockNetworkBridge;

#[mocha_class_impl]
impl DashlockNetworkBridge {
    pub const SENDER: JvmStatic<JBiConsumer> = JvmStatic::new();
    pub const HAS_SENDER: JvmStatic<bool> = JvmStatic::new();

    pub fn set_client_sender(sender: JBiConsumer) {
        Self::SENDER.set(sender);
        Self::HAS_SENDER.set(true);
    }

    pub fn send_action(action: i32, sliding: bool) {
        if !Self::HAS_SENDER.get() {
            return;
        }
        let sender: JBiConsumer = Self::SENDER.get();
        let act_obj: JvmObject = JInteger::value_of(action).cast::<JvmObject>();
        let slide_int: i32 = if sliding { 1i32 } else { 0i32 };
        let slide_obj: JvmObject = JInteger::value_of(slide_int).cast::<JvmObject>();
        JBiConsumer::accept(sender, act_obj, slide_obj);
    }
}
