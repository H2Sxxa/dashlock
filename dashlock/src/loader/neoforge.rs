//! Pure JVM bytecode NeoForge 26.4 entrypoint (`@Mod("dashlock")`) and networking registration.

use mc_26_4_sys::net::minecraft::network::codec::StreamCodec;
use mc_26_4_sys::net::minecraft::network::protocol::common::custom::CustomPacketPayload;
use mc_26_4_sys::net::minecraft::world::entity::player::Player;
use mocha_jvm::{Array, JvmObject, mocha_class, mocha_class_impl};
use neoforge_26_4_sys::net::neoforged::bus::api::SubscribeEvent;
use neoforge_26_4_sys::net::neoforged::fml::common::{EventBusSubscriber, Mod};
use neoforge_26_4_sys::net::neoforged::neoforge::client::network::ClientPacketDistributor;
use neoforge_26_4_sys::net::neoforged::neoforge::network::event::RegisterPayloadHandlersEvent;
use neoforge_26_4_sys::net::neoforged::neoforge::network::handling::{
    IPayloadContext, IPayloadHandler,
};
use neoforge_26_4_sys::net::neoforged::neoforge::network::registration::PayloadRegistrar;

use crate::bindings::TypedHandleExt;
use crate::bindings::jdk::{JBiConsumer, JInteger};
use crate::engine::DashlockController;
use crate::network::{DashlockActionCodec, DashlockActionPayload, DashlockNetworkBridge};

/// Server-side NeoForge C2S payload handler for `dashlock:action`.
#[mocha_class("io/github/h2sxxa/dashlock/loader/neoforge/DashlockNeoForgeActionHandler", implements = [IPayloadHandler])]
pub struct DashlockNeoForgeActionHandler;

#[mocha_class_impl]
impl DashlockNeoForgeActionHandler {
    pub fn new() -> Self {
        Self
    }

    pub fn handle(&self, raw_payload: CustomPacketPayload, ctx: IPayloadContext) {
        let payload: DashlockActionPayload = raw_payload.cast::<DashlockActionPayload>();
        let player: Player = IPayloadContext::player(ctx);
        DashlockController::handle_server_action(player, payload.action, payload.sliding);
    }
}

/// Client-side `BiConsumer<Integer, Integer>` sending `dashlock:action` via NeoForge `ClientPacketDistributor`.
#[mocha_class("io/github/h2sxxa/dashlock/loader/neoforge/DashlockNeoForgeClientSender", implements = [JBiConsumer])]
pub struct DashlockNeoForgeClientSender;

#[mocha_class_impl]
impl DashlockNeoForgeClientSender {
    pub fn new() -> Self {
        Self
    }

    pub fn accept(&self, action_obj: JvmObject, sliding_obj: JvmObject) {
        let action: i32 = JInteger::int_value(action_obj.cast::<JInteger>());
        let sliding: bool = JInteger::int_value(sliding_obj.cast::<JInteger>()) != 0i32;
        let payload: CustomPacketPayload =
            DashlockActionPayload::new(action, sliding).cast::<CustomPacketPayload>();
        let empty: Array<CustomPacketPayload> = Array::<CustomPacketPayload>::new(0i32);
        ClientPacketDistributor::sendToServer(payload, empty);
    }
}

/// NeoForge mod entrypoint (`@Mod("dashlock")`).
#[mocha_class("io/github/h2sxxa/dashlock/loader/neoforge/DashlockNeoForgeMod")]
#[annotate(Mod {
    value: "dashlock",
    dist: None,
    depends: None,
})]
pub struct DashlockNeoForgeMod;

#[mocha_class_impl]
impl DashlockNeoForgeMod {
    pub fn new() -> Self {
        DashlockNetworkBridge::set_client_sender(
            DashlockNeoForgeClientSender::new().cast::<JBiConsumer>(),
        );
        Self
    }
}

/// NeoForge mod-bus subscriber registering the `dashlock:action` C2S payload.
#[mocha_class("io/github/h2sxxa/dashlock/loader/neoforge/DashlockNeoForgeEvents")]
#[annotate(EventBusSubscriber {
    value: None,
    modid: Some("dashlock"),
})]
pub struct DashlockNeoForgeEvents;

#[mocha_class_impl]
impl DashlockNeoForgeEvents {
    #[annotate(SubscribeEvent {
        priority: None,
        receiveCanceled: None,
    })]
    pub fn on_register_payloads(event: RegisterPayloadHandlersEvent) {
        let registrar: PayloadRegistrar = RegisterPayloadHandlersEvent::registrar(event, "1");
        let codec: StreamCodec = DashlockActionCodec::new().cast::<StreamCodec>();
        let handler: IPayloadHandler =
            DashlockNeoForgeActionHandler::new().cast::<IPayloadHandler>();
        let _reg: PayloadRegistrar = PayloadRegistrar::playToServer(
            registrar,
            DashlockActionPayload::get_type(),
            codec,
            handler,
        );
    }
}
