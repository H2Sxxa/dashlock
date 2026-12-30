//! Pure JVM bytecode Fabric 26.4 entrypoints (`ModInitializer` + `ClientModInitializer`).

use fabric_26_4_sys::net::fabricmc::api::{ClientModInitializer, ModInitializer};
use fabric_26_4_sys::net::fabricmc::fabric::api::client::networking::v1::ClientPlayNetworking;
use fabric_26_4_sys::net::fabricmc::fabric::api::networking::v1::{
    PayloadTypeRegistry, ServerPlayNetworking, ServerPlayNetworking_Context,
    ServerPlayNetworking_PlayPayloadHandler,
};
use mc_26_4_sys::net::minecraft::network::codec::StreamCodec;
use mc_26_4_sys::net::minecraft::network::protocol::common::custom::CustomPacketPayload;
use mc_26_4_sys::net::minecraft::server::level::ServerPlayer;
use mc_26_4_sys::net::minecraft::world::entity::player::Player;
use mocha_jvm::{JvmObject, mocha_class, mocha_class_impl};

use crate::bindings::TypedHandleExt;
use crate::bindings::jdk::{JBiConsumer, JInteger};
use crate::engine::DashlockController;
use crate::network::{DashlockActionCodec, DashlockActionPayload, DashlockNetworkBridge};

/// Server-side Fabric C2S payload handler for `dashlock:action`.
#[mocha_class("io/github/h2sxxa/dashlock/loader/fabric/DashlockFabricActionHandler", implements = [ServerPlayNetworking_PlayPayloadHandler])]
pub struct DashlockFabricActionHandler;

#[mocha_class_impl]
impl DashlockFabricActionHandler {
    pub fn new() -> Self {
        Self
    }

    pub fn receive(&self, raw_payload: CustomPacketPayload, ctx: ServerPlayNetworking_Context) {
        let payload: DashlockActionPayload = raw_payload.cast::<DashlockActionPayload>();
        let sp: ServerPlayer = ServerPlayNetworking_Context::player(ctx);
        let player: Player = sp.cast::<Player>();
        DashlockController::handle_server_action(player, payload.action, payload.sliding);
    }
}

/// Client-side `BiConsumer<Integer, Integer>` sending `dashlock:action` via Fabric `ClientPlayNetworking`.
#[mocha_class("io/github/h2sxxa/dashlock/loader/fabric/DashlockFabricClientSender", implements = [JBiConsumer])]
pub struct DashlockFabricClientSender;

#[mocha_class_impl]
impl DashlockFabricClientSender {
    pub fn new() -> Self {
        Self
    }

    pub fn accept(&self, action_obj: JvmObject, sliding_obj: JvmObject) {
        let action: i32 = JInteger::int_value(action_obj.cast::<JInteger>());
        let sliding: bool = JInteger::int_value(sliding_obj.cast::<JInteger>()) != 0i32;
        if ClientPlayNetworking::canSend(DashlockActionPayload::get_type()) {
            let payload: CustomPacketPayload =
                DashlockActionPayload::new(action, sliding).cast::<CustomPacketPayload>();
            ClientPlayNetworking::send(payload);
        }
    }
}

/// Fabric common entrypoint (`fabric.mod.json` -> `entrypoints.main`).
#[mocha_class("io/github/h2sxxa/dashlock/loader/fabric/DashlockFabricMod", implements = [ModInitializer])]
pub struct DashlockFabricMod;

#[mocha_class_impl]
impl DashlockFabricMod {
    pub fn new() -> Self {
        Self
    }

    #[rename("onInitialize")]
    pub fn on_initialize(&self) {
        let reg: PayloadTypeRegistry = PayloadTypeRegistry::serverboundPlay();
        let codec: StreamCodec = DashlockActionCodec::new().cast::<StreamCodec>();
        let _registered: JvmObject =
            PayloadTypeRegistry::register(reg, DashlockActionPayload::get_type(), codec)
                .cast::<JvmObject>();
        let _ok: bool = ServerPlayNetworking::registerGlobalReceiver(
            DashlockActionPayload::get_type(),
            DashlockFabricActionHandler::new().cast::<ServerPlayNetworking_PlayPayloadHandler>(),
        );
    }
}

/// Fabric client entrypoint (`fabric.mod.json` -> `entrypoints.client`).
#[mocha_class("io/github/h2sxxa/dashlock/loader/fabric/DashlockFabricClientMod", implements = [ClientModInitializer])]
pub struct DashlockFabricClientMod;

#[mocha_class_impl]
impl DashlockFabricClientMod {
    pub fn new() -> Self {
        Self
    }

    #[rename("onInitializeClient")]
    pub fn on_initialize_client(&self) {
        DashlockNetworkBridge::set_client_sender(
            DashlockFabricClientSender::new().cast::<JBiConsumer>(),
        );
    }
}
