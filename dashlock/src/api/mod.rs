//! Public Java API (`io.github.h2sxxa.dashlock.api.*`) for third-party trinket,
//! curio, accessory, armor, and skill mods.
//!
//! External mods integrate with zero boilerplate via standard JDK `BiConsumer` lambdas:
//! ```java
//! DashlockApi.registerModifierProvider((player, stats) -> {
//!     if (hasExtraStaminaRing(player)) {
//!         stats.addMaxStamina(1.0);
//!         stats.multiplyStaminaRegen(1.15);
//!     }
//! });
//! ```

use mc_26_4_sys::net::minecraft::world::entity::Entity;
use mc_26_4_sys::net::minecraft::world::entity::player::Player;
use mc_26_4_sys::net::minecraft::world::level::Level;
use mocha_jvm::{JvmObject, JvmStatic, mocha_class, mocha_class_impl};

use crate::bindings::TypedHandleExt;
use crate::bindings::jdk::{JArrayList, JHashMap, JInteger};

/// Action type constants for `DashlockActionContext` and network packets.
#[mocha_class("io/github/h2sxxa/dashlock/api/MovementAction")]
pub struct MovementAction;

#[mocha_class_impl]
impl MovementAction {
    pub fn none() -> i32 {
        0i32
    }

    pub fn dash() -> i32 {
        1i32
    }

    #[rename("airDash")]
    pub fn air_dash() -> i32 {
        2i32
    }

    #[rename("dashJump")]
    pub fn dash_jump() -> i32 {
        3i32
    }

    #[rename("doubleJump")]
    pub fn double_jump() -> i32 {
        4i32
    }

    #[rename("slideStart")]
    pub fn slide_start() -> i32 {
        5i32
    }

    #[rename("slideHop")]
    pub fn slide_hop() -> i32 {
        6i32
    }

    #[rename("wallJump")]
    pub fn wall_jump() -> i32 {
        7i32
    }

    #[rename("downDash")]
    pub fn down_dash() -> i32 {
        8i32
    }

    #[rename("slideEnd")]
    pub fn slide_end() -> i32 {
        9i32
    }

    pub fn mantle() -> i32 {
        10i32
    }
}

/// Base class for third-party trinket / curio / accessory / equipment mods to modify
/// a player's Dashlock movement stats each tick. Subclass and override `applyModifiers`.
#[mocha_class("io/github/h2sxxa/dashlock/api/MovementModifierProvider")]
pub struct MovementModifierProvider;

#[mocha_class_impl]
impl MovementModifierProvider {
    pub fn new() -> Self {
        Self
    }

    #[rename("applyModifiers")]
    pub fn apply_modifiers(&self, _player: Player, _stats: DashlockStats) {}
}

/// Base class for third-party mods to observe, adjust stamina cost, or cancel
/// Dashlock movement actions. Subclass and override `onAction`.
#[mocha_class("io/github/h2sxxa/dashlock/api/MovementActionListener")]
pub struct MovementActionListener;

#[mocha_class_impl]
impl MovementActionListener {
    pub fn new() -> Self {
        Self
    }

    #[rename("onAction")]
    pub fn on_action(&self, _player: Player, _context: DashlockActionContext) {}
}

/// Mutable per-tick movement stats populated by Dashlock defaults and all registered
/// third-party trinket/equipment `BiConsumer<Player, DashlockStats>` providers.
#[mocha_class("io/github/h2sxxa/dashlock/api/DashlockStats")]
pub struct DashlockStats {
    pub max_stamina: f64,
    pub stamina_regen_multiplier: f64,
    pub dash_strength_multiplier: f64,
    pub dash_jump_multiplier: f64,
    pub extra_air_dashes: i32,
    pub extra_air_jumps: i32,
    pub slide_speed_multiplier: f64,
    pub slide_decay_bonus_ticks: i32,
    pub wall_jump_cost_multiplier: f64,
    pub movement_enabled: bool,
}

#[mocha_class_impl]
impl DashlockStats {
    pub fn new() -> Self {
        Self {
            max_stamina: 3.0f64,
            stamina_regen_multiplier: 1.0f64,
            dash_strength_multiplier: 1.0f64,
            dash_jump_multiplier: 1.0f64,
            extra_air_dashes: 0i32,
            extra_air_jumps: 0i32,
            slide_speed_multiplier: 1.0f64,
            slide_decay_bonus_ticks: 0i32,
            wall_jump_cost_multiplier: 1.0f64,
            movement_enabled: true,
        }
    }

    /// Resets all fields to baseline Deadlock-inspired defaults before applying providers.
    #[rename("resetToDefaults")]
    pub fn reset_to_defaults(&self) {
        self.max_stamina = 3.0f64;
        self.stamina_regen_multiplier = 1.0f64;
        self.dash_strength_multiplier = 1.0f64;
        self.dash_jump_multiplier = 1.0f64;
        self.extra_air_dashes = 0i32;
        self.extra_air_jumps = 0i32;
        self.slide_speed_multiplier = 1.0f64;
        self.slide_decay_bonus_ticks = 0i32;
        self.wall_jump_cost_multiplier = 1.0f64;
        self.movement_enabled = true;
    }

    #[rename("getMaxStamina")]
    pub fn get_max_stamina(&self) -> f64 {
        self.max_stamina
    }

    #[rename("addMaxStamina")]
    pub fn add_max_stamina(&self, delta: f64) {
        self.max_stamina = self.max_stamina + delta;
        if self.max_stamina < 0.0f64 {
            self.max_stamina = 0.0f64;
        }
    }

    #[rename("getStaminaRegenMultiplier")]
    pub fn get_stamina_regen_multiplier(&self) -> f64 {
        self.stamina_regen_multiplier
    }

    #[rename("multiplyStaminaRegen")]
    pub fn multiply_stamina_regen(&self, factor: f64) {
        self.stamina_regen_multiplier = self.stamina_regen_multiplier * factor;
        if self.stamina_regen_multiplier < 0.1f64 {
            self.stamina_regen_multiplier = 0.1f64;
        }
    }

    #[rename("getDashStrengthMultiplier")]
    pub fn get_dash_strength_multiplier(&self) -> f64 {
        self.dash_strength_multiplier
    }

    #[rename("multiplyDashStrength")]
    pub fn multiply_dash_strength(&self, factor: f64) {
        self.dash_strength_multiplier = self.dash_strength_multiplier * factor;
        if self.dash_strength_multiplier < 0.2f64 {
            self.dash_strength_multiplier = 0.2f64;
        }
    }

    #[rename("getDashJumpMultiplier")]
    pub fn get_dash_jump_multiplier(&self) -> f64 {
        self.dash_jump_multiplier
    }

    #[rename("multiplyDashJump")]
    pub fn multiply_dash_jump(&self, factor: f64) {
        self.dash_jump_multiplier = self.dash_jump_multiplier * factor;
        if self.dash_jump_multiplier < 0.2f64 {
            self.dash_jump_multiplier = 0.2f64;
        }
    }

    #[rename("getExtraAirDashes")]
    pub fn get_extra_air_dashes(&self) -> i32 {
        self.extra_air_dashes
    }

    #[rename("addExtraAirDashes")]
    pub fn add_extra_air_dashes(&self, delta: i32) {
        self.extra_air_dashes = self.extra_air_dashes + delta;
        if self.extra_air_dashes < 0i32 {
            self.extra_air_dashes = 0i32;
        }
    }

    #[rename("getExtraAirJumps")]
    pub fn get_extra_air_jumps(&self) -> i32 {
        self.extra_air_jumps
    }

    #[rename("addExtraAirJumps")]
    pub fn add_extra_air_jumps(&self, delta: i32) {
        self.extra_air_jumps = self.extra_air_jumps + delta;
        if self.extra_air_jumps < 0i32 {
            self.extra_air_jumps = 0i32;
        }
    }

    #[rename("getSlideSpeedMultiplier")]
    pub fn get_slide_speed_multiplier(&self) -> f64 {
        self.slide_speed_multiplier
    }

    #[rename("multiplySlideSpeed")]
    pub fn multiply_slide_speed(&self, factor: f64) {
        self.slide_speed_multiplier = self.slide_speed_multiplier * factor;
        if self.slide_speed_multiplier < 0.2f64 {
            self.slide_speed_multiplier = 0.2f64;
        }
    }

    #[rename("getSlideDecayBonusTicks")]
    pub fn get_slide_decay_bonus_ticks(&self) -> i32 {
        self.slide_decay_bonus_ticks
    }

    #[rename("addSlideDecayBonusTicks")]
    pub fn add_slide_decay_bonus_ticks(&self, ticks: i32) {
        self.slide_decay_bonus_ticks = self.slide_decay_bonus_ticks + ticks;
    }

    #[rename("getWallJumpCostMultiplier")]
    pub fn get_wall_jump_cost_multiplier(&self) -> f64 {
        self.wall_jump_cost_multiplier
    }

    #[rename("multiplyWallJumpCost")]
    pub fn multiply_wall_jump_cost(&self, factor: f64) {
        self.wall_jump_cost_multiplier = self.wall_jump_cost_multiplier * factor;
        if self.wall_jump_cost_multiplier < 0.0f64 {
            self.wall_jump_cost_multiplier = 0.0f64;
        }
    }

    #[rename("isMovementEnabled")]
    pub fn is_movement_enabled(&self) -> bool {
        self.movement_enabled
    }

    #[rename("setMovementEnabled")]
    pub fn set_movement_enabled(&self, enabled: bool) {
        self.movement_enabled = enabled;
    }
}

/// Context passed to registered `BiConsumer<Player, DashlockActionContext>` action listeners.
#[mocha_class("io/github/h2sxxa/dashlock/api/DashlockActionContext")]
pub struct DashlockActionContext {
    pub action: i32,
    pub stamina_cost: f64,
    pub canceled: bool,
    pub stats: JvmObject,
}

#[mocha_class_impl]
impl DashlockActionContext {
    pub fn new(action: i32, stamina_cost: f64, stats: DashlockStats) -> Self {
        Self {
            action,
            stamina_cost,
            canceled: false,
            stats: stats.cast::<JvmObject>(),
        }
    }

    #[rename("getAction")]
    pub fn get_action(&self) -> i32 {
        self.action
    }

    #[rename("getStaminaCost")]
    pub fn get_stamina_cost(&self) -> f64 {
        self.stamina_cost
    }

    #[rename("setStaminaCost")]
    pub fn set_stamina_cost(&self, cost: f64) {
        if cost < 0.0f64 {
            self.stamina_cost = 0.0f64;
        } else {
            self.stamina_cost = cost;
        }
    }

    #[rename("isCanceled")]
    pub fn is_canceled(&self) -> bool {
        self.canceled
    }

    pub fn cancel(&self) {
        self.canceled = true;
    }

    #[rename("getStats")]
    pub fn get_stats(&self) -> DashlockStats {
        self.stats.cast::<DashlockStats>()
    }

    #[rename("isDash")]
    pub fn is_dash(&self) -> bool {
        self.action == 1i32
    }

    #[rename("isAirDash")]
    pub fn is_air_dash(&self) -> bool {
        self.action == 2i32
    }

    #[rename("isDashJump")]
    pub fn is_dash_jump(&self) -> bool {
        self.action == 3i32
    }

    #[rename("isDoubleJump")]
    pub fn is_double_jump(&self) -> bool {
        self.action == 4i32
    }

    #[rename("isSlideStart")]
    pub fn is_slide_start(&self) -> bool {
        self.action == 5i32
    }

    #[rename("isSlideHop")]
    pub fn is_slide_hop(&self) -> bool {
        self.action == 6i32
    }

    #[rename("isWallJump")]
    pub fn is_wall_jump(&self) -> bool {
        self.action == 7i32
    }

    #[rename("isDownDash")]
    pub fn is_down_dash(&self) -> bool {
        self.action == 8i32
    }

    #[rename("isMantle")]
    pub fn is_mantle(&self) -> bool {
        self.action == 10i32
    }
}

/// Per-player movement state (separate instances for client and server sides).
#[mocha_class("io/github/h2sxxa/dashlock/api/PlayerMovementState")]
pub struct PlayerMovementState {
    pub stamina: f64,
    pub max_stamina: f64,

    // Ground / Air Dash state
    pub dash_ticks: i32,
    pub dash_elapsed: i32,
    pub dash_post_ticks: i32,
    pub dash_dir_x: f64,
    pub dash_dir_z: f64,
    pub dash_is_air: bool,
    pub dash_jump_window_ticks: i32,

    // Airborne charges
    pub air_dashes_used: i32,
    pub air_jumps_used: i32,
    pub airborne_ticks: i32,
    pub last_air_speed: f64,
    pub air_wish_x: f64,
    pub air_wish_z: f64,
    pub has_air_wish: bool,
    pub momentum_airborne: bool,
    pub dash_jump_airborne: bool,
    pub down_dashing: bool,

    // Slide state & two-stage decay
    pub sliding: bool,
    pub slide_low_clearance: bool,
    pub slide_ticks: i32,
    pub slide_decay_limit: i32,
    pub slide_dir_x: f64,
    pub slide_dir_z: f64,
    pub slide_speed: f64,
    pub slide_air_ticks: i32,
    pub dive_swim_ticks: i32,
    pub crouch_buffer_ticks: i32,

    // Wall jump state & fatigue
    pub wall_jumps_used: i32,
    pub wall_fatigue_ticks: i32,
    pub wall_coyote_ticks: i32,
    pub wall_normal_x: f64,
    pub wall_normal_z: f64,
    pub last_wall_normal_x: f64,
    pub last_wall_normal_z: f64,

    // Mantle (ledge climb) state
    pub mantle_ticks: i32,
    pub mantle_cooldown: i32,
    pub mantle_dir_x: f64,
    pub mantle_dir_z: f64,
    pub just_mantled: bool,

    // Edge-detection & coyote/buffer timers for client input
    pub prev_dash_down: bool,
    pub prev_jump_down: bool,
    pub prev_crouch_down: bool,
    pub prev_on_ground: bool,
    pub prev_py: f64,
    pub suppress_vanilla_jump: bool,
    pub ground_coyote_ticks: i32,
    pub jump_buffer_ticks: i32,

    // Smooth visual feedback (client)
    pub fov_boost: f32,

    // Server-side anti-rubberband grace timer
    pub grace_ticks: i32,

    // Scratch stats instance reused per tick (zero GC)
    pub cached_stats: DashlockStats,
}

#[mocha_class_impl]
impl PlayerMovementState {
    pub fn new() -> Self {
        Self {
            stamina: 3.0f64,
            max_stamina: 3.0f64,
            dash_ticks: 0i32,
            dash_elapsed: 0i32,
            dash_post_ticks: 0i32,
            dash_dir_x: 0.0f64,
            dash_dir_z: 0.0f64,
            dash_is_air: false,
            dash_jump_window_ticks: 0i32,
            air_dashes_used: 0i32,
            air_jumps_used: 0i32,
            airborne_ticks: 0i32,
            last_air_speed: 0.0f64,
            air_wish_x: 0.0f64,
            air_wish_z: 0.0f64,
            has_air_wish: false,
            momentum_airborne: false,
            dash_jump_airborne: false,
            down_dashing: false,
            sliding: false,
            slide_low_clearance: false,
            slide_ticks: 0i32,
            slide_decay_limit: 12i32,
            slide_dir_x: 0.0f64,
            slide_dir_z: 0.0f64,
            slide_speed: 0.0f64,
            slide_air_ticks: 0i32,
            dive_swim_ticks: 0i32,
            crouch_buffer_ticks: 0i32,
            wall_jumps_used: 0i32,
            wall_fatigue_ticks: 0i32,
            wall_coyote_ticks: 0i32,
            wall_normal_x: 0.0f64,
            wall_normal_z: 0.0f64,
            last_wall_normal_x: 0.0f64,
            last_wall_normal_z: 0.0f64,
            mantle_ticks: 0i32,
            mantle_cooldown: 0i32,
            mantle_dir_x: 0.0f64,
            mantle_dir_z: 0.0f64,
            just_mantled: false,
            prev_dash_down: false,
            prev_jump_down: false,
            prev_crouch_down: false,
            prev_on_ground: true,
            prev_py: 0.0f64,
            suppress_vanilla_jump: false,
            ground_coyote_ticks: 0i32,
            jump_buffer_ticks: 0i32,
            fov_boost: 0.0f32,
            grace_ticks: 0i32,
            cached_stats: DashlockStats::new(),
        }
    }

    #[rename("getStamina")]
    pub fn get_stamina(&self) -> f64 {
        self.stamina
    }

    #[rename("getMaxStamina")]
    pub fn get_max_stamina(&self) -> f64 {
        self.max_stamina
    }

    #[rename("isDashing")]
    pub fn is_dashing(&self) -> bool {
        self.dash_ticks > 0i32
    }

    #[rename("isSliding")]
    pub fn is_sliding(&self) -> bool {
        self.sliding
    }

    #[rename("isInDashJumpWindow")]
    pub fn is_in_dash_jump_window(&self) -> bool {
        self.dash_jump_window_ticks > 0i32 && !self.dash_is_air
    }

    #[rename("isMomentumAirborne")]
    pub fn is_momentum_airborne(&self) -> bool {
        self.momentum_airborne
    }

    #[rename("hasGraceTicks")]
    pub fn has_grace_ticks(&self) -> bool {
        self.grace_ticks > 0i32
            || self.dash_ticks > 0i32
            || self.dash_post_ticks > 0i32
            || self.sliding
            || self.momentum_airborne
            || self.mantle_ticks > 0i32
    }
}

/// Static entrypoint for third-party trinket and gameplay mods to extend Dashlock.
#[mocha_class("io/github/h2sxxa/dashlock/api/DashlockApi")]
pub struct DashlockApi;

#[mocha_class_impl]
impl DashlockApi {
    pub const PROVIDERS: JvmStatic<JArrayList> = JvmStatic::new();
    pub const LISTENERS: JvmStatic<JArrayList> = JvmStatic::new();
    pub const CLIENT_STATES: JvmStatic<JHashMap> = JvmStatic::new();
    pub const SERVER_STATES: JvmStatic<JHashMap> = JvmStatic::new();
    pub const INIT: JvmStatic<bool> = JvmStatic::new();

    pub fn ensure_init() {
        if !Self::INIT.get() {
            Self::PROVIDERS.set(JArrayList::new());
            Self::LISTENERS.set(JArrayList::new());
            Self::CLIENT_STATES.set(JHashMap::new());
            Self::SERVER_STATES.set(JHashMap::new());
            Self::INIT.set(true);
        }
    }

    /// Registers a strongly-typed `MovementModifierProvider` invoked each tick to apply
    /// trinket, curio, accessory, armor, or status-effect movement modifiers.
    #[rename("registerModifierProvider")]
    pub fn register_modifier_provider(provider: MovementModifierProvider) {
        Self::ensure_init();
        let list: JArrayList = Self::PROVIDERS.get();
        let _ok: bool = JArrayList::add(list, provider.cast::<JvmObject>());
    }

    /// Unregisters a previously registered modifier provider.
    #[rename("unregisterModifierProvider")]
    pub fn unregister_modifier_provider(provider: MovementModifierProvider) {
        Self::ensure_init();
        let list: JArrayList = Self::PROVIDERS.get();
        let _ok: bool = JArrayList::remove(list, provider.cast::<JvmObject>());
    }

    /// Registers a strongly-typed `MovementActionListener` invoked before a movement
    /// action fires. Listeners may adjust stamina cost or call `ctx.cancel()`.
    #[rename("registerActionListener")]
    pub fn register_action_listener(listener: MovementActionListener) {
        Self::ensure_init();
        let list: JArrayList = Self::LISTENERS.get();
        let _ok: bool = JArrayList::add(list, listener.cast::<JvmObject>());
    }

    /// Unregisters a previously registered action listener.
    #[rename("unregisterActionListener")]
    pub fn unregister_action_listener(listener: MovementActionListener) {
        Self::ensure_init();
        let list: JArrayList = Self::LISTENERS.get();
        let _ok: bool = JArrayList::remove(list, listener.cast::<JvmObject>());
    }

    /// Computes effective `DashlockStats` for `player` into `out_stats`.
    #[rename("computeStats")]
    pub fn compute_stats(player: Player, out_stats: DashlockStats) {
        Self::ensure_init();
        out_stats.reset_to_defaults();
        let list: JArrayList = Self::PROVIDERS.get();
        let count: i32 = JArrayList::size(list);
        let mut idx: i32 = 0i32;
        while idx < count {
            let provider: MovementModifierProvider =
                JArrayList::get(list, idx).cast::<MovementModifierProvider>();
            provider.apply_modifiers(player, out_stats);
            idx = idx + 1i32;
        }
    }

    /// Dispatches a movement action to all registered listeners and returns the context.
    pub fn fire_action(
        player: Player,
        action: i32,
        base_cost: f64,
        stats: DashlockStats,
    ) -> DashlockActionContext {
        Self::ensure_init();
        let ctx: DashlockActionContext = DashlockActionContext::new(action, base_cost, stats);
        let list: JArrayList = Self::LISTENERS.get();
        let count: i32 = JArrayList::size(list);
        let mut idx: i32 = 0i32;
        while idx < count {
            let listener: MovementActionListener =
                JArrayList::get(list, idx).cast::<MovementActionListener>();
            listener.on_action(player, ctx);
            idx = idx + 1i32;
        }
        ctx
    }

    /// Returns (creating if absent) the `PlayerMovementState` for `player` on its current side.
    #[rename("getPlayerState")]
    pub fn get_player_state(player: Player) -> PlayerMovementState {
        Self::ensure_init();
        let ent: Entity = player.cast::<Entity>();
        let lvl: Level = Entity::level(ent);
        let is_client: bool = Level::isClientSide(lvl);
        let map: JHashMap = if is_client {
            Self::CLIENT_STATES.get()
        } else {
            Self::SERVER_STATES.get()
        };
        let key: JvmObject = JInteger::value_of(Entity::getId(ent)).cast::<JvmObject>();
        let existing: JvmObject = JHashMap::get(map, key);
        if existing != JvmObject::null() {
            return existing.cast::<PlayerMovementState>();
        }
        let created: PlayerMovementState = PlayerMovementState::new();
        let _prev: JvmObject = JHashMap::put(map, key, created.cast::<JvmObject>());
        created
    }

    /// Removes cached state when a player disconnects or is removed.
    pub fn remove_player_state(player: Player) {
        Self::ensure_init();
        let ent: Entity = player.cast::<Entity>();
        let lvl: Level = Entity::level(ent);
        let map: JHashMap = if Level::isClientSide(lvl) {
            Self::CLIENT_STATES.get()
        } else {
            Self::SERVER_STATES.get()
        };
        let key: JvmObject = JInteger::value_of(Entity::getId(ent)).cast::<JvmObject>();
        let _removed: JvmObject = JHashMap::remove(map, key);
    }
}
