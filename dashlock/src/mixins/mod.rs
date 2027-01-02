//! SpongePowered Mixins for Minecraft 26.4 (100% pure JVM bytecode).

use mc_26_4_sys::net::minecraft::client::KeyMapping;
use mc_26_4_sys::net::minecraft::client::gui::GuiGraphicsExtractor;
use mc_26_4_sys::net::minecraft::client::player::LocalPlayer;
use mc_26_4_sys::net::minecraft::network::protocol::game::ServerboundMovePlayerPacket;
use mc_26_4_sys::net::minecraft::server::level::ServerPlayer;
use mc_26_4_sys::net::minecraft::world::entity::player::Player;
use mc_26_4_sys::net::minecraft::world::entity::{
    Entity, Entity_RemovalReason, EntityDimensions, Pose,
};
use mc_26_4_sys::net::minecraft::world::level::Level;
use mc_26_4_sys::net::minecraft::world::phys::Vec3;
use mocha_jvm::{Array, JvmObject, mocha_class, mocha_class_impl};

use crate::api::{DashlockApi, PlayerMovementState};
use crate::bindings::TypedHandleExt;
use crate::bindings::jdk::{JBoolean, JFloat};
use crate::bindings::mixin::{
    At, AtTarget, CallbackInfo, CallbackInfoReturnable, Inject, InjectTarget, Mixin, Redirect,
    Shadow, Unique,
};
use crate::client::{DashlockHud, DashlockKeybinds};
use crate::engine::DashlockController;

/// Drives the client-side Deadlock movement state machine every tick right BEFORE
/// `super.aiStep()` (`AbstractClientPlayer#aiStep`) so inputs are fresh for the current tick
/// and Dashlock velocity/jumps apply with 0-tick latency before vanilla `jumpFromGround`/`travel`.
#[mocha_class("io/github/h2sxxa/dashlock/mixin/LocalPlayerMixin")]
#[annotate(Mixin {
    targets: &["net.minecraft.client.player.LocalPlayer"],
})]
pub struct LocalPlayerMixin;

#[mocha_class_impl]
impl LocalPlayerMixin {
    pub fn new() -> Self {
        Self
    }

    #[annotate(InjectTarget {
        method: &["aiStep()V"],
        at: vec![AtTarget {
            value: "INVOKE",
            target: "Lnet/minecraft/client/player/AbstractClientPlayer;aiStep()V",
        }],
        cancellable: false,
        require: 0,
    })]
    pub fn dashlock_on_ai_step(&self, _ci: CallbackInfo) {
        let lp: LocalPlayer = self.cast::<LocalPlayer>();
        DashlockController::tick_client_player(lp);
    }

    /// Emits native block-matched sprint dust particles beneath the player while sliding.
    #[annotate(Inject {
        method: &["canSpawnSprintParticle()Z"],
        at: vec![At("HEAD")],
        cancellable: true,
        require: 0,
    })]
    pub fn dashlock_slide_particles(&self, cir: CallbackInfoReturnable) {
        let player: Player = self.cast::<Player>();
        let ent: Entity = self.cast::<Entity>();
        let state: PlayerMovementState = DashlockApi::get_player_state(player);
        if state.sliding && Entity::onGround(ent) {
            let boxed_true: JBoolean = JBoolean::value_of(true);
            CallbackInfoReturnable::set_return_value(cir, boxed_true.cast::<JvmObject>());
        }
    }
}

/// Drives server-side stamina regeneration and anti-rubberband grace tick.
#[mocha_class("io/github/h2sxxa/dashlock/mixin/PlayerMixin")]
#[annotate(Mixin {
    targets: &["net.minecraft.world.entity.player.Player"],
})]
pub struct PlayerMixin;

#[mocha_class_impl]
impl PlayerMixin {
    pub fn new() -> Self {
        Self
    }

    #[annotate(Inject {
        method: &["tick()V"],
        at: vec![At("TAIL")],
        cancellable: false,
        require: 0,
    })]
    pub fn dashlock_on_player_tick(&self, _ci: CallbackInfo) {
        let ent: Entity = self.cast::<Entity>();
        let level: Level = Entity::level(ent);
        if !Level::isClientSide(level) {
            let player: Player = self.cast::<Player>();
            DashlockController::tick_server_player(player);
        }
    }

    /// Disables vanilla sneak edge-cliff prevention while sliding or dashing so
    /// players glide smoothly off ledges and down terraced hills without snagging.
    #[annotate(Inject {
        method: &["isStayingOnGroundSurface()Z"],
        at: vec![At("HEAD")],
        cancellable: true,
        require: 0,
    })]
    pub fn dashlock_disable_slide_edge_clip(&self, cir: CallbackInfoReturnable) {
        let player: Player = self.cast::<Player>();
        let state: PlayerMovementState = DashlockApi::get_player_state(player);
        if state.sliding || state.dash_ticks > 0i32 {
            let boxed_false: JBoolean = JBoolean::value_of(false);
            CallbackInfoReturnable::set_return_value(cir, boxed_false.cast::<JvmObject>());
        }
    }

    /// Uses `Pose.CROUCHING` for open-air knee-slides and switches to `Pose.SWIMMING` (prone)
    /// when ducking under 1-block gaps or trapdoors.
    #[annotate(Inject {
        method: &["updatePlayerPose()V"],
        at: vec![At("TAIL")],
        cancellable: false,
        require: 0,
    })]
    pub fn dashlock_slide_pose(&self, _ci: CallbackInfo) {
        let player: Player = self.cast::<Player>();
        let state: PlayerMovementState = DashlockApi::get_player_state(player);
        if state.sliding {
            let ent: Entity = self.cast::<Entity>();
            if state.slide_low_clearance {
                Entity::setPose(ent, Pose::SWIMMING());
            } else {
                Entity::setPose(ent, Pose::CROUCHING());
            }
        }
    }
}

/// Adapts player hitbox & eye height while sliding:
/// - Open air: `0.6 × 0.95` with comfortable Deadlock knee-slide eye height `0.85`
/// - Under 1-block gaps / trapdoors: `0.6 × 0.6` with eye height `0.45`
#[mocha_class("io/github/h2sxxa/dashlock/mixin/AvatarMixin")]
#[annotate(Mixin {
    targets: &["net.minecraft.world.entity.Avatar"],
})]
pub struct AvatarMixin;

#[mocha_class_impl]
impl AvatarMixin {
    pub fn new() -> Self {
        Self
    }

    #[annotate(Inject {
        method: &["getDefaultDimensions(Lnet/minecraft/world/entity/Pose;)Lnet/minecraft/world/entity/EntityDimensions;"],
        at: vec![At("HEAD")],
        cancellable: true,
        require: 0,
    })]
    pub fn dashlock_slide_dimensions(&self, _pose: Pose, cir: CallbackInfoReturnable) {
        let obj: JvmObject = self.cast::<JvmObject>();
        if obj.is_instance::<Player>() {
            let player: Player = obj.cast::<Player>();
            let state: PlayerMovementState = DashlockApi::get_player_state(player);
            if state.sliding {
                // Keep collision box at 0.6 × 0.6 on both client & server so sliding under
                // 1-block gaps/trapdoors never desyncs or suffocates, while keeping eye height
                // comfortable (0.85) in open air and ducking to 0.45 under low ceilings.
                let eye_h: f32 = if state.slide_low_clearance {
                    0.45f32
                } else {
                    0.85f32
                };
                let dims: EntityDimensions =
                    EntityDimensions::withEyeHeight(EntityDimensions::scalable(0.6f32, 0.6f32), eye_h);
                CallbackInfoReturnable::set_return_value(cir, dims.cast::<JvmObject>());
            }
        }
    }
}

/// Preserves high-speed airborne momentum (Dash-Jump, Air-Dash, Wall-Jump, Slide-Hop)
/// by counteracting vanilla's 0.91 per-tick air drag.
#[mocha_class("io/github/h2sxxa/dashlock/mixin/LivingEntityMixin")]
#[annotate(Mixin {
    targets: &["net.minecraft.world.entity.LivingEntity"],
})]
pub struct LivingEntityMixin {
    #[annotate(Unique)]
    #[rename("dashlock$preTravelVx")]
    pre_vx: f64,

    #[annotate(Unique)]
    #[rename("dashlock$preTravelVz")]
    pre_vz: f64,
}

#[mocha_class_impl]
impl LivingEntityMixin {
    pub fn new() -> Self {
        Self {
            pre_vx: 0.0f64,
            pre_vz: 0.0f64,
        }
    }

    #[annotate(Inject {
        method: &["remove(Lnet/minecraft/world/entity/Entity$RemovalReason;)V"],
        at: vec![At("HEAD")],
        cancellable: false,
        require: 0,
    })]
    pub fn dashlock_cleanup_player_state(&self, _reason: Entity_RemovalReason, _ci: CallbackInfo) {
        let obj: JvmObject = self.cast::<JvmObject>();
        if obj.is_instance::<Player>() {
            let player: Player = obj.cast::<Player>();
            DashlockApi::remove_player_state(player);
        }
    }

    #[annotate(Inject {
        method: &["jumpFromGround()V"],
        at: vec![At("HEAD")],
        cancellable: true,
        require: 0,
    })]
    pub fn dashlock_suppress_vanilla_jump(&self, ci: CallbackInfo) {
        let obj: JvmObject = self.cast::<JvmObject>();
        if obj.is_instance::<Player>() {
            let player: Player = obj.cast::<Player>();
            let state: PlayerMovementState = DashlockApi::get_player_state(player);
            if state.suppress_vanilla_jump {
                state.suppress_vanilla_jump = false;
                CallbackInfo::cancel(ci);
            }
        }
    }

    #[annotate(Inject {
        method: &["travel(Lnet/minecraft/world/phys/Vec3;)V"],
        at: vec![At("HEAD")],
        cancellable: false,
        require: 0,
    })]
    pub fn dashlock_before_travel(&self, _travel_vec: Vec3, _ci: CallbackInfo) {
        let obj: JvmObject = self.cast::<JvmObject>();
        if obj.is_instance::<Player>() {
            let ent: Entity = obj.cast::<Entity>();
            let vel: Vec3 = Entity::getDeltaMovement(ent);
            self.pre_vx = Vec3::x(vel);
            self.pre_vz = Vec3::z(vel);
        }
    }

    #[annotate(Inject {
        method: &["travel(Lnet/minecraft/world/phys/Vec3;)V"],
        at: vec![At("TAIL")],
        cancellable: false,
        require: 0,
    })]
    pub fn dashlock_after_travel(&self, _travel_vec: Vec3, _ci: CallbackInfo) {
        let obj: JvmObject = self.cast::<JvmObject>();
        if obj.is_instance::<Player>() {
            let player: Player = obj.cast::<Player>();
            DashlockController::apply_momentum_after_travel(player, self.pre_vx, self.pre_vz);
        }
    }
}

/// Renders the Deadlock-style stamina pip HUD next to the crosshair.
#[mocha_class("io/github/h2sxxa/dashlock/mixin/HudMixin")]
#[annotate(Mixin {
    targets: &["net.minecraft.client.gui.Hud"],
})]
pub struct HudMixin;

#[mocha_class_impl]
impl HudMixin {
    pub fn new() -> Self {
        Self
    }

    #[annotate(Inject {
        method: &["extractCrosshair(Lnet/minecraft/client/gui/GuiGraphicsExtractor;)V"],
        at: vec![At("TAIL")],
        cancellable: false,
        require: 0,
    })]
    pub fn dashlock_render_hud(&self, gui: GuiGraphicsExtractor, _ci: CallbackInfo) {
        DashlockHud::render_stamina_hud(gui);
    }
}

/// Applies smooth dynamic FOV kick during Dash, Dash-Jump, Wall-Jump, and Slide.
#[mocha_class("io/github/h2sxxa/dashlock/mixin/AbstractClientPlayerMixin")]
#[annotate(Mixin {
    targets: &["net.minecraft.client.player.AbstractClientPlayer"],
})]
pub struct AbstractClientPlayerMixin;

#[mocha_class_impl]
impl AbstractClientPlayerMixin {
    pub fn new() -> Self {
        Self
    }

    #[annotate(Inject {
        method: &["getFieldOfViewModifier(ZF)F"],
        at: vec![At("RETURN")],
        cancellable: true,
        require: 0,
    })]
    pub fn dashlock_fov_modifier(
        &self,
        _is_first_person: bool,
        _fov_effect_scale: f32,
        cir: CallbackInfoReturnable,
    ) {
        let player: Player = self.cast::<Player>();
        let state: PlayerMovementState = DashlockApi::get_player_state(player);
        if state.fov_boost > 0.001f32 {
            let base: f32 = CallbackInfoReturnable::get_return_value_f(cir);
            let boosted: f32 = base + state.fov_boost;
            let boxed: JFloat = JFloat::value_of(boosted);
            CallbackInfoReturnable::set_return_value(cir, boxed.cast::<JvmObject>());
        }
    }
}

/// Registers Dashlock's Dash `KeyMapping` into vanilla `Options.keyMappings` before `Options#load`
/// so key rebinds persist in `options.txt` across both Fabric and NeoForge.
#[mocha_class("io/github/h2sxxa/dashlock/mixin/OptionsMixin")]
#[annotate(Mixin {
    targets: &["net.minecraft.client.Options"],
})]
pub struct OptionsMixin {
    #[annotate(Shadow)]
    #[rename("keyMappings")]
    key_mappings: Array<KeyMapping>,
}

#[mocha_class_impl]
impl OptionsMixin {
    pub fn new() -> Self {
        Self {
            key_mappings: Array::<KeyMapping>::new(0i32),
        }
    }

    #[annotate(Inject {
        method: &["load()V"],
        at: vec![At("HEAD")],
        cancellable: false,
        require: 0,
    })]
    pub fn dashlock_register_keybind(&self, _ci: CallbackInfo) {
        self.key_mappings = DashlockKeybinds::append_if_missing(self.key_mappings);
    }
}

/// Prevents the server from kicking or rubberbanding players during legitimate
/// high-speed Dashlock movement bursts.
#[mocha_class("io/github/h2sxxa/dashlock/mixin/ServerGamePacketListenerImplMixin")]
#[annotate(Mixin {
    targets: &["net.minecraft.server.network.ServerGamePacketListenerImpl"],
})]
pub struct ServerGamePacketListenerImplMixin {
    #[annotate(Shadow)]
    pub player: ServerPlayer,

    #[annotate(Shadow)]
    #[rename("clientIsFloating")]
    client_is_floating: bool,

    #[annotate(Shadow)]
    #[rename("aboveGroundTickCount")]
    above_ground_tick_count: i32,
}

#[mocha_class_impl]
impl ServerGamePacketListenerImplMixin {
    pub fn new() -> Self {
        Self {
            player: JvmObject::null().cast::<ServerPlayer>(),
            client_is_floating: false,
            above_ground_tick_count: 0i32,
        }
    }

    #[annotate(Inject {
        method: &["handleMovePlayer(Lnet/minecraft/network/protocol/game/ServerboundMovePlayerPacket;)V"],
        at: vec![At("HEAD")],
        cancellable: false,
        require: 0,
    })]
    pub fn dashlock_grace_move(
        &self,
        _packet: ServerboundMovePlayerPacket,
        _ci: CallbackInfo,
    ) {
        if self.player.cast::<JvmObject>() == JvmObject::null() {
            return;
        }
        let p: Player = self.player.cast::<Player>();
        let state: PlayerMovementState = DashlockApi::get_player_state(p);
        if state.has_grace_ticks() {
            self.client_is_floating = false;
            self.above_ground_tick_count = 0i32;
        }
    }

    /// Skips vanilla `moved too quickly!` rubberbanding during Dashlock movement grace ticks.
    #[annotate(Inject {
        method: &["shouldCheckPlayerMovement(Z)Z"],
        at: vec![At("HEAD")],
        cancellable: true,
        require: 0,
    })]
    pub fn dashlock_skip_speed_check(&self, _is_elytra: bool, cir: CallbackInfoReturnable) {
        if self.player.cast::<JvmObject>() == JvmObject::null() {
            return;
        }
        let p: Player = self.player.cast::<Player>();
        let state: PlayerMovementState = DashlockApi::get_player_state(p);
        if state.has_grace_ticks() {
            let boxed_false: JBoolean = JBoolean::value_of(false);
            CallbackInfoReturnable::set_return_value(cir, boxed_false.cast::<JvmObject>());
        }
    }

    /// Skips vanilla `moved wrongly!` (0.25-block mismatch teleport-back) in `handleMovePlayer`
    /// during Dashlock burst/slide grace ticks so sliding under trapdoors or Dash-Jumping never rubberbands.
    #[annotate(Redirect {
        method: &["handleMovePlayer(Lnet/minecraft/network/protocol/game/ServerboundMovePlayerPacket;)V"],
        at: vec![AtTarget {
            value: "INVOKE",
            target: "Lnet/minecraft/server/level/ServerPlayer;isChangingDimension()Z",
        }],
        require: 0,
    })]
    pub fn dashlock_skip_moved_wrongly(&self, sp: ServerPlayer) -> bool {
        if ServerPlayer::isChangingDimension(sp) {
            return true;
        }
        let p: Player = sp.cast::<Player>();
        let state: PlayerMovementState = DashlockApi::get_player_state(p);
        state.has_grace_ticks()
    }
}
