//! Deadlock-inspired movement physics, terrain probes, and core state machine
//! (100% pure JVM bytecode).

use mc_26_4_sys::net::minecraft::client::KeyMapping;
use mc_26_4_sys::net::minecraft::client::player::{ClientInput, LocalPlayer};
use mc_26_4_sys::net::minecraft::core::BlockPos;
use mc_26_4_sys::net::minecraft::sounds::SoundEvents;
use mc_26_4_sys::net::minecraft::world::entity::player::{Abilities, Input, Player};
use mc_26_4_sys::net::minecraft::world::entity::{Entity, LivingEntity};
use mc_26_4_sys::net::minecraft::world::level::Level;
use mc_26_4_sys::net::minecraft::world::level::block::{Block, SlabBlock, StairBlock};
use mc_26_4_sys::net::minecraft::world::level::block::state::{
    BlockBehaviour_BlockStateBase, BlockState,
};
use mc_26_4_sys::net::minecraft::world::phys::{AABB, Vec3};
use mocha_jvm::{mocha_class, mocha_class_impl};

use crate::api::{DashlockActionContext, DashlockApi, DashlockStats, PlayerMovementState};
use crate::bindings::TypedHandleExt;
use crate::bindings::jdk::JMath;
use crate::client::DashlockKeybinds;
use crate::network::DashlockNetworkBridge;

/// Terrain, wall-normal, and directional vector helpers.
#[mocha_class("io/github/h2sxxa/dashlock/engine/DashlockPhysics")]
pub struct DashlockPhysics;

#[mocha_class_impl]
impl DashlockPhysics {
    pub const WALL_COYOTE_TICKS: i32 = 4i32;

    /// Checks whether the player is in a state where Dashlock movement should be suspended.
    pub fn is_movement_blocked(player: Player, stats: DashlockStats) -> bool {
        if !stats.movement_enabled {
            return true;
        }
        if Player::isSpectator(player) {
            return true;
        }
        let abilities: Abilities = Player::getAbilities(player);
        if Abilities::flying(abilities) {
            return true;
        }
        let ent: Entity = player.cast::<Entity>();
        let deep_water: bool =
            Entity::isUnderWater(ent) || (Entity::isInWater(ent) && Entity::isSwimming(ent));
        if deep_water || Entity::isInLava(ent) || Entity::isPassenger(ent) {
            return true;
        }
        let living: LivingEntity = player.cast::<LivingEntity>();
        LivingEntity::isFallFlying(living)
    }

    /// Computes a normalized horizontal wish X component from yaw + WASD booleans.
    pub fn wish_dir_x(yaw_deg: f32, forward: bool, backward: bool, left: bool, right: bool) -> f64 {
        let mut fwd: f64 = 0.0f64;
        if forward {
            fwd = fwd + 1.0f64;
        }
        if backward {
            fwd = fwd - 1.0f64;
        }
        let mut strafe: f64 = 0.0f64;
        if left {
            strafe = strafe + 1.0f64;
        }
        if right {
            strafe = strafe - 1.0f64;
        }
        if fwd == 0.0f64 && strafe == 0.0f64 {
            fwd = 1.0f64;
        }
        let rad: f64 = (yaw_deg as f64) * 0.017453292519943295f64;
        let sin_y: f64 = JMath::sin(rad);
        let cos_y: f64 = JMath::cos(rad);
        let raw_x: f64 = strafe * cos_y - fwd * sin_y;
        let raw_z: f64 = fwd * cos_y + strafe * sin_y;
        let len: f64 = JMath::sqrt(raw_x * raw_x + raw_z * raw_z);
        if len > 0.0001f64 {
            return raw_x / len;
        }
        -sin_y
    }

    /// Computes a normalized horizontal wish Z component from yaw + WASD booleans.
    pub fn wish_dir_z(yaw_deg: f32, forward: bool, backward: bool, left: bool, right: bool) -> f64 {
        let mut fwd: f64 = 0.0f64;
        if forward {
            fwd = fwd + 1.0f64;
        }
        if backward {
            fwd = fwd - 1.0f64;
        }
        let mut strafe: f64 = 0.0f64;
        if left {
            strafe = strafe + 1.0f64;
        }
        if right {
            strafe = strafe - 1.0f64;
        }
        if fwd == 0.0f64 && strafe == 0.0f64 {
            fwd = 1.0f64;
        }
        let rad: f64 = (yaw_deg as f64) * 0.017453292519943295f64;
        let sin_y: f64 = JMath::sin(rad);
        let cos_y: f64 = JMath::cos(rad);
        let raw_x: f64 = strafe * cos_y - fwd * sin_y;
        let raw_z: f64 = fwd * cos_y + strafe * sin_y;
        let len: f64 = JMath::sqrt(raw_x * raw_x + raw_z * raw_z);
        if len > 0.0001f64 {
            return raw_z / len;
        }
        cos_y
    }

    pub fn is_solid_at(level: Level, x: f64, y: f64, z: f64) -> bool {
        let pos: BlockPos = BlockPos::containing(x, y, z);
        let bs: BlockState = Level::getBlockState(level, pos);
        let base: BlockBehaviour_BlockStateBase = bs.cast::<BlockBehaviour_BlockStateBase>();
        !BlockBehaviour_BlockStateBase::isAir(base) && BlockBehaviour_BlockStateBase::isSolid(base)
    }

    /// Detects an adjacent vertical wall (>= 2 blocks relative to player body).
    /// Bounce-free 2-block climbing is preserved by suppressing Wall Jump whenever
    /// a climbable Mantle ledge is directly in front of the player's movement direction.
    pub fn probe_wall(player: Player, state: PlayerMovementState) {
        let ent: Entity = player.cast::<Entity>();
        let level: Level = Entity::level(ent);
        let bb: AABB = Entity::getBoundingBox(ent);
        let cx: f64 = (AABB::minX(bb) + AABB::maxX(bb)) * 0.5f64;
        let cz: f64 = (AABB::minZ(bb) + AABB::maxZ(bb)) * 0.5f64;
        let y_low: f64 = AABB::minY(bb) + 0.25f64;
        let y_mid: f64 = AABB::minY(bb) + 1.15f64;
        let pad: f64 = 0.38f64;

        let mut nx: f64 = 0.0f64;
        let mut nz: f64 = 0.0f64;

        if Self::is_solid_at(level, AABB::maxX(bb) + pad, y_low, cz)
            && Self::is_solid_at(level, AABB::maxX(bb) + pad, y_mid, cz)
        {
            nx = nx - 1.0f64;
        }
        if Self::is_solid_at(level, AABB::minX(bb) - pad, y_low, cz)
            && Self::is_solid_at(level, AABB::minX(bb) - pad, y_mid, cz)
        {
            nx = nx + 1.0f64;
        }
        if Self::is_solid_at(level, cx, y_low, AABB::maxZ(bb) + pad)
            && Self::is_solid_at(level, cx, y_mid, AABB::maxZ(bb) + pad)
        {
            nz = nz - 1.0f64;
        }
        if Self::is_solid_at(level, cx, y_low, AABB::minZ(bb) - pad)
            && Self::is_solid_at(level, cx, y_mid, AABB::minZ(bb) - pad)
        {
            nz = nz + 1.0f64;
        }

        let len: f64 = JMath::sqrt(nx * nx + nz * nz);
        if len > 0.01f64 {
            state.wall_normal_x = nx / len;
            state.wall_normal_z = nz / len;
            state.wall_coyote_ticks = Self::WALL_COYOTE_TICKS;
        } else if state.wall_coyote_ticks > 0i32 {
            state.wall_coyote_ticks = state.wall_coyote_ticks - 1i32;
        }
    }

    /// Probes for a climbable 1-to-2-block ledge directly in front of the player.
    /// Returns the height delta (`ledge_top - player_y`, > 0.0) if a valid ledge exists, or `-1.0`.
    pub fn probe_mantle_height(player: Player, dir_x: f64, dir_z: f64) -> f64 {
        let ent: Entity = player.cast::<Entity>();
        let level: Level = Entity::level(ent);
        let px: f64 = Entity::getX(ent);
        let py: f64 = Entity::getY(ent);
        let pz: f64 = Entity::getZ(ent);

        let front_x: f64 = px + dir_x * 0.72f64;
        let front_z: f64 = pz + dir_z * 0.72f64;
        let base_y: f64 = JMath::floor(py);

        // Check 1-block and 2-block ledges above the player's current block row.
        let mut step: i32 = 1i32;
        while step <= 2i32 {
            let ledge_top: f64 = base_y + (step as f64);
            let dh: f64 = ledge_top - py;
            if dh >= 0.30f64 && dh <= 2.15f64 {
                let has_ledge: bool =
                    Self::is_solid_at(level, front_x, ledge_top - 0.35f64, front_z);
                let head_clear_1: bool =
                    !Self::is_solid_at(level, front_x, ledge_top + 0.25f64, front_z);
                let head_clear_2: bool =
                    !Self::is_solid_at(level, front_x, ledge_top + 1.25f64, front_z);
                let above_self_clear: bool =
                    !Self::is_solid_at(level, px, ledge_top + 0.50f64, pz);
                if has_ledge && head_clear_1 && head_clear_2 && above_self_clear {
                    return dh;
                }
            }
            step = step + 1i32;
        }
        -1.0f64
    }

    /// Returns `true` if the player is sliding down stairs, slabs, or a descending terrain step.
    pub fn is_sliding_downhill(player: Player, dir_x: f64, dir_z: f64) -> bool {
        let ent: Entity = player.cast::<Entity>();
        let level: Level = Entity::level(ent);
        let px: f64 = Entity::getX(ent);
        let py: f64 = Entity::getY(ent);
        let pz: f64 = Entity::getZ(ent);

        let below_pos: BlockPos = BlockPos::containing(px, py - 0.25f64, pz);
        let below_state: BlockState = Level::getBlockState(level, below_pos);
        let below_base: BlockBehaviour_BlockStateBase =
            below_state.cast::<BlockBehaviour_BlockStateBase>();
        let below_block: Block = BlockBehaviour_BlockStateBase::getBlock(below_base);
        if below_block.is_instance::<StairBlock>() || below_block.is_instance::<SlabBlock>() {
            return true;
        }

        // Check for a 1-block drop ahead along the slide direction (natural Minecraft hills/steps).
        let ahead_x: f64 = px + dir_x * 1.15f64;
        let ahead_z: f64 = pz + dir_z * 1.15f64;
        let ahead_same: bool = Self::is_solid_at(level, ahead_x, py - 0.25f64, ahead_z);
        if !ahead_same {
            let ahead_drop: bool = Self::is_solid_at(level, ahead_x, py - 1.25f64, ahead_z);
            if ahead_drop {
                return true;
            }
        }
        false
    }
}

/// Core Deadlock movement state machine executed on client (`LocalPlayer#aiStep`) and
/// mirrored/validated on server (`Player#tick` & C2S payload handler).
#[mocha_class("io/github/h2sxxa/dashlock/engine/DashlockController")]
pub struct DashlockController;

#[mocha_class_impl]
impl DashlockController {
    // Action IDs (mirror `MovementAction`).
    pub const ACT_DASH: i32 = 1i32;
    pub const ACT_AIR_DASH: i32 = 2i32;
    pub const ACT_DASH_JUMP: i32 = 3i32;
    pub const ACT_DOUBLE_JUMP: i32 = 4i32;
    pub const ACT_SLIDE_START: i32 = 5i32;
    pub const ACT_SLIDE_HOP: i32 = 6i32;
    pub const ACT_WALL_JUMP: i32 = 7i32;
    pub const ACT_DOWN_DASH: i32 = 8i32;
    pub const ACT_SLIDE_END: i32 = 9i32;
    pub const ACT_MANTLE: i32 = 10i32;

    // Tuned Deadlock constants scaled to Minecraft's 1.8-block player & 0.28 b/t sprint scale.
    pub const STAMINA_REGEN_PER_TICK: f64 = 0.011111111111111112f64;
    pub const DASH_DURATION_TICKS: i32 = 6i32;
    pub const DASH_SPEED: f64 = 0.62f64;
    pub const AIR_DASH_SPEED: f64 = 0.56f64;
    pub const DASH_JUMP_WINDOW_START: i32 = 3i32;
    pub const DASH_JUMP_WINDOW_END: i32 = 11i32;
    pub const DASH_JUMP_HORIZ_SPEED: f64 = 0.90f64;
    pub const DASH_JUMP_VERT_SPEED: f64 = 0.48f64;
    pub const DOUBLE_JUMP_VERT_SPEED: f64 = 0.42f64;
    pub const DOUBLE_JUMP_HORIZ_BOOST: f64 = 0.14f64;
    pub const DOWN_DASH_VERT_SPEED: f64 = -0.78f64;
    pub const SLIDE_MIN_ENTRY_SPEED: f64 = 0.24f64;
    pub const SLIDE_MIN_CONTINUE_SPEED: f64 = 0.12f64;
    pub const SLIDE_MAX_SPEED: f64 = 0.62f64;
    pub const SLIDE_INHERIT_CAP: f64 = 1.05f64;
    pub const MANTLE_SLIDE_SPEED: f64 = 0.66f64;
    pub const SLIDE_DECAY_DASH_TICKS: i32 = 18i32;
    pub const SLIDE_DECAY_AIR_TICKS: i32 = 14i32;
    pub const SLIDE_DECAY_GROUND_TICKS: i32 = 9i32;
    pub const SLIDE_NORMAL_DRAG: f64 = 0.975f64;
    pub const SLIDE_HEAVY_DRAG: f64 = 0.760f64;
    pub const SLIDE_SLOPE_ACCEL: f64 = 0.016f64;
    pub const SLIDE_HOP_MIN_TICKS: i32 = 10i32;
    pub const WALL_JUMP_PUSH: f64 = 0.22f64;
    pub const WALL_JUMP_AWAY_PUSH: f64 = 0.30f64;
    pub const WALL_JUMP_BASE_UP: f64 = 0.48f64;
    pub const WALL_JUMP_UP_FATIGUE: f64 = 0.05f64;
    pub const WALL_JUMP_MIN_UP: f64 = 0.30f64;
    pub const WALL_FATIGUE_TICKS: i32 = 100i32;
    pub const SERVER_GRACE_TICKS: i32 = 60i32;

    /// Regenerates stamina respecting stats multiplier and wall-jump fatigue.
    pub fn tick_stamina(state: PlayerMovementState, stats: DashlockStats) {
        state.max_stamina = stats.max_stamina;
        if state.stamina > state.max_stamina {
            state.stamina = state.max_stamina;
        }
        if state.wall_fatigue_ticks > 0i32 {
            state.wall_fatigue_ticks = state.wall_fatigue_ticks - 1i32;
        }
        if state.stamina < state.max_stamina {
            let mut rate: f64 = Self::STAMINA_REGEN_PER_TICK * stats.stamina_regen_multiplier;
            if state.wall_fatigue_ticks > 0i32 {
                rate = rate * 0.75f64;
            }
            state.stamina = state.stamina + rate;
            if state.stamina > state.max_stamina {
                state.stamina = state.max_stamina;
            }
        }
    }

    pub fn set_sliding(player: Player, state: PlayerMovementState, active: bool) {
        if state.sliding != active {
            state.sliding = active;
            let ent: Entity = player.cast::<Entity>();
            Entity::refreshDimensions(ent);
        }
    }

    /// Client-side per-tick driver invoked from `LocalPlayerMixin#aiStep`.
    pub fn tick_client_player(local_player: LocalPlayer) {
        let player: Player = local_player.cast::<Player>();
        let ent: Entity = local_player.cast::<Entity>();
        let state: PlayerMovementState = DashlockApi::get_player_state(player);
        let stats: DashlockStats = state.cached_stats;
        DashlockApi::compute_stats(player, stats);

        Self::tick_stamina(state, stats);

        // Smoothly decay FOV boost toward 0.
        if state.fov_boost > 0.002f32 {
            state.fov_boost = state.fov_boost * 0.84f32;
        } else {
            state.fov_boost = 0.0f32;
        }

        if DashlockPhysics::is_movement_blocked(player, stats) {
            if state.sliding {
                Self::set_sliding(player, state, false);
                DashlockNetworkBridge::send_action(Self::ACT_SLIDE_END, false);
            }
            state.dash_ticks = 0i32;
            state.dash_jump_window_ticks = 0i32;
            state.momentum_airborne = false;
            state.dash_jump_airborne = false;
            state.down_dashing = false;
            return;
        }

        // Read client inputs.
        let client_input: ClientInput = LocalPlayer::input(local_player);
        let key_presses: Input = ClientInput::keyPresses(client_input);
        let forward: bool = Input::forward(key_presses);
        let backward: bool = Input::backward(key_presses);
        let left: bool = Input::left(key_presses);
        let right: bool = Input::right(key_presses);
        let jump_down: bool = Input::jump(key_presses);
        let crouch_down: bool = Input::shift(key_presses);
        let dash_key: KeyMapping = DashlockKeybinds::get_dash_key();
        let dash_down: bool = KeyMapping::isDown(dash_key);

        let dash_pressed: bool = dash_down && !state.prev_dash_down;
        let jump_pressed: bool = jump_down && !state.prev_jump_down;
        let crouch_pressed: bool = crouch_down && !state.prev_crouch_down;

        let on_ground: bool = Entity::onGround(ent);
        let just_landed: bool = on_ground && !state.prev_on_ground;

        // Crouch & Jump input buffers + Ground Coyote Time (4 ticks = 200ms).
        if crouch_pressed {
            state.crouch_buffer_ticks = 4i32;
        } else if state.crouch_buffer_ticks > 0i32 {
            state.crouch_buffer_ticks = state.crouch_buffer_ticks - 1i32;
        }
        if jump_pressed {
            state.jump_buffer_ticks = 3i32;
        } else if state.jump_buffer_ticks > 0i32 {
            state.jump_buffer_ticks = state.jump_buffer_ticks - 1i32;
        }

        // Reset airborne charges on ground contact and maintain ground coyote time.
        if state.mantle_cooldown > 0i32 {
            state.mantle_cooldown = state.mantle_cooldown - 1i32;
        }
        if on_ground {
            state.ground_coyote_ticks = 4i32;
            state.air_dashes_used = 0i32;
            state.air_jumps_used = 0i32;
            state.airborne_ticks = 0i32;
            state.wall_jumps_used = 0i32;
            state.wall_coyote_ticks = 0i32;
            state.momentum_airborne = false;
            state.dash_jump_airborne = false;
            state.mantle_ticks = 0i32;
        } else {
            state.airborne_ticks = state.airborne_ticks + 1i32;
            if state.ground_coyote_ticks > 0i32 {
                state.ground_coyote_ticks = state.ground_coyote_ticks - 1i32;
            }
            DashlockPhysics::probe_wall(player, state);
        }
        let grounded_or_coyote: bool = on_ground || state.ground_coyote_ticks > 0i32;

        let yaw: f32 = Entity::getYRot_1(ent);
        let look_x: f64 = DashlockPhysics::wish_dir_x(yaw, true, false, false, false);
        let look_z: f64 = DashlockPhysics::wish_dir_z(yaw, true, false, false, false);
        let wish_x: f64 = DashlockPhysics::wish_dir_x(yaw, forward, backward, left, right);
        let wish_z: f64 = DashlockPhysics::wish_dir_z(yaw, forward, backward, left, right);

        let vel: Vec3 = Entity::getDeltaMovement(ent);
        let vx: f64 = Vec3::x(vel);
        let vy: f64 = Vec3::y(vel);
        let vz: f64 = Vec3::z(vel);
        let horiz_speed: f64 = JMath::sqrt(vx * vx + vz * vz);

        // Track airborne horizontal speed and steering input for lossless Air-Slide & Air-Strafe.
        state.air_wish_x = wish_x;
        state.air_wish_z = wish_z;
        state.has_air_wish = forward || backward || left || right;
        if !on_ground {
            state.last_air_speed = horiz_speed;
        } else if !just_landed {
            state.last_air_speed = 0.0f64;
        }

        // 1. Update Dash-Jump blue-flash window countdown.
        if state.dash_elapsed > 0i32 && !state.dash_is_air {
            state.dash_elapsed = state.dash_elapsed + 1i32;
            if state.dash_elapsed >= Self::DASH_JUMP_WINDOW_START
                && state.dash_elapsed <= Self::DASH_JUMP_WINDOW_END
            {
                state.dash_jump_window_ticks = Self::DASH_JUMP_WINDOW_END - state.dash_elapsed + 1i32;
            } else {
                state.dash_jump_window_ticks = 0i32;
                if state.dash_elapsed > Self::DASH_JUMP_WINDOW_END {
                    state.dash_elapsed = 0i32;
                }
            }
        } else {
            state.dash_jump_window_ticks = 0i32;
        }

        // 2. Dash-Jump (highest priority jump action during blue-flash window, with 3-tick jump buffer).
        if (jump_pressed || state.jump_buffer_ticks > 0i32) && state.is_in_dash_jump_window() {
            let ctx: DashlockActionContext =
                DashlockApi::fire_action(player, Self::ACT_DASH_JUMP, 1.0f64, stats);
            if !ctx.canceled && state.stamina >= ctx.stamina_cost {
                state.stamina = state.stamina - ctx.stamina_cost;
                state.dash_ticks = 0i32;
                state.dash_elapsed = 0i32;
                state.dash_jump_window_ticks = 0i32;
                state.jump_buffer_ticks = 0i32;
                state.ground_coyote_ticks = 0i32;
                Self::set_sliding(player, state, false);
                let speed: f64 = Self::DASH_JUMP_HORIZ_SPEED * stats.dash_jump_multiplier;
                Entity::setDeltaMovement_1(
                    ent,
                    state.dash_dir_x * speed,
                    Self::DASH_JUMP_VERT_SPEED,
                    state.dash_dir_z * speed,
                );
                state.momentum_airborne = true;
                state.dash_jump_airborne = true;
                state.fov_boost = 0.18f32;
                Player::playSound(player, SoundEvents::AMETHYST_BLOCK_CHIME(), 0.75f32, 1.50f32);
                Player::playSound(player, SoundEvents::BREEZE_JUMP(), 0.85f32, 1.15f32);
                DashlockNetworkBridge::send_action(Self::ACT_DASH_JUMP, false);
                Self::store_prev_inputs(state, dash_down, jump_down, crouch_down, on_ground);
                return;
            }
        }

        // 3. Dash / Air Dash / Down Dash.
        if dash_pressed && state.dash_ticks <= 0i32 {
            if !on_ground && crouch_down {
                // Down Dash (fast-fall into Air-Slide).
                let ctx: DashlockActionContext =
                    DashlockApi::fire_action(player, Self::ACT_DOWN_DASH, 0.5f64, stats);
                if !ctx.canceled && state.stamina >= ctx.stamina_cost {
                    state.stamina = state.stamina - ctx.stamina_cost;
                    state.down_dashing = true;
                    state.dash_ticks = 0i32;
                    Entity::setDeltaMovement_1(
                        ent,
                        vx * 0.9f64,
                        Self::DOWN_DASH_VERT_SPEED,
                        vz * 0.9f64,
                    );
                    state.fov_boost = 0.08f32;
                    Player::playSound(player, SoundEvents::BREEZE_LAND(), 0.65f32, 1.35f32);
                    DashlockNetworkBridge::send_action(Self::ACT_DOWN_DASH, false);
                    Self::store_prev_inputs(state, dash_down, jump_down, crouch_down, on_ground);
                    return;
                }
            } else if grounded_or_coyote {
                // Ground Dash (supports 4-tick ground coyote time when running off a ledge).
                let ctx: DashlockActionContext =
                    DashlockApi::fire_action(player, Self::ACT_DASH, 1.0f64, stats);
                if !ctx.canceled && state.stamina >= ctx.stamina_cost {
                    state.stamina = state.stamina - ctx.stamina_cost;
                    state.dash_ticks = Self::DASH_DURATION_TICKS;
                    state.dash_elapsed = 1i32;
                    state.dash_is_air = false;
                    state.ground_coyote_ticks = 0i32;
                    state.dash_dir_x = wish_x;
                    state.dash_dir_z = wish_z;
                    Self::set_sliding(player, state, false);
                    let speed: f64 = Self::DASH_SPEED * stats.dash_strength_multiplier;
                    Entity::setDeltaMovement_1(ent, wish_x * speed, vy, wish_z * speed);
                    state.fov_boost = 0.09f32;
                    Player::playSound(player, SoundEvents::BREEZE_CHARGE(), 0.45f32, 1.35f32);
                    DashlockNetworkBridge::send_action(Self::ACT_DASH, false);
                    Self::store_prev_inputs(state, dash_down, jump_down, crouch_down, on_ground);
                    return;
                }
            } else {
                // Air Dash.
                let max_air_dashes: i32 = 1i32 + stats.extra_air_dashes;
                if state.air_dashes_used < max_air_dashes {
                    let ctx: DashlockActionContext =
                        DashlockApi::fire_action(player, Self::ACT_AIR_DASH, 1.0f64, stats);
                    if !ctx.canceled && state.stamina >= ctx.stamina_cost {
                        state.stamina = state.stamina - ctx.stamina_cost;
                        state.air_dashes_used = state.air_dashes_used + 1i32;
                        state.dash_ticks = Self::DASH_DURATION_TICKS;
                        state.dash_elapsed = 0i32;
                        state.dash_is_air = true;
                        state.dash_dir_x = wish_x;
                        state.dash_dir_z = wish_z;
                        state.momentum_airborne = true;
                        state.down_dashing = false;
                        let speed: f64 = Self::AIR_DASH_SPEED * stats.dash_strength_multiplier;
                        Entity::setDeltaMovement_1(ent, wish_x * speed, 0.04f64, wish_z * speed);
                        Entity::resetFallDistance(ent);
                        state.fov_boost = 0.10f32;
                        Player::playSound(player, SoundEvents::BREEZE_JUMP(), 0.55f32, 1.40f32);
                        DashlockNetworkBridge::send_action(Self::ACT_AIR_DASH, false);
                        Self::store_prev_inputs(
                            state,
                            dash_down,
                            jump_down,
                            crouch_down,
                            on_ground,
                        );
                        return;
                    }
                }
            }
        }

        // 4. Ongoing Dash impulse maintenance (and Dash-Slide cancel on crouch).
        if state.dash_ticks > 0i32 {
            if on_ground && crouch_down {
                // Cancel ground dash directly into Dash-Slide (1.0s decay window).
                state.dash_ticks = 0i32;
                let entry_speed: f64 = Self::DASH_SPEED * 0.92f64 * stats.slide_speed_multiplier;
                Self::enter_slide(
                    player,
                    state,
                    stats,
                    state.dash_dir_x,
                    state.dash_dir_z,
                    entry_speed,
                    Self::SLIDE_DECAY_DASH_TICKS + stats.slide_decay_bonus_ticks,
                );
            } else {
                // Smooth ease-out curve across the 6 dash ticks so dash decelerates naturally.
                let progress: f64 =
                    (state.dash_ticks as f64) / (Self::DASH_DURATION_TICKS as f64);
                let envelope: f64 = 0.45f64 + 0.55f64 * progress;
                state.dash_ticks = state.dash_ticks - 1i32;
                let base_spd: f64 = if state.dash_is_air {
                    Self::AIR_DASH_SPEED
                } else {
                    Self::DASH_SPEED
                };
                let speed: f64 = base_spd * envelope * stats.dash_strength_multiplier;
                let next_vy: f64 = if state.dash_is_air { 0.01f64 } else { vy };
                Entity::setDeltaMovement_1(
                    ent,
                    state.dash_dir_x * speed,
                    next_vy,
                    state.dash_dir_z * speed,
                );
            }
        }

        // Determine whether the player's camera is facing into the wall (wants Mantle)
        // vs looking parallel/away from the wall (wants Wall Jump).
        let looking_at_wall: bool = state.wall_coyote_ticks <= 0i32
            || (look_x * state.wall_normal_x + look_z * state.wall_normal_z) < -0.35f64;

        // 4.5. Active Mantle follow-through & Mantle (ledge climb) trigger.
        if state.mantle_ticks > 0i32 {
            state.mantle_ticks = state.mantle_ticks - 1i32;
            Entity::setDeltaMovement_1(
                ent,
                state.mantle_dir_x * 0.22f64,
                vy,
                state.mantle_dir_z * 0.22f64,
            );
        } else if !on_ground
            && state.dash_ticks <= 0i32
            && state.mantle_cooldown <= 0i32
            && looking_at_wall
            && (forward || jump_pressed)
        {
            let dh: f64 = DashlockPhysics::probe_mantle_height(player, look_x, look_z);
            if dh > 0.0f64 && (jump_pressed || (forward && vy < 0.08f64)) {
                let ctx: DashlockActionContext =
                    DashlockApi::fire_action(player, Self::ACT_MANTLE, 0.0f64, stats);
                if !ctx.canceled {
                    let mut climb_vy: f64 = 0.28f64 + dh * 0.12f64;
                    if climb_vy < 0.34f64 {
                        climb_vy = 0.34f64;
                    }
                    if climb_vy > 0.50f64 {
                        climb_vy = 0.50f64;
                    }
                    state.mantle_ticks = 2i32;
                    state.mantle_cooldown = 5i32;
                    state.mantle_dir_x = look_x;
                    state.mantle_dir_z = look_z;
                    state.just_mantled = true;
                    state.wall_coyote_ticks = 0i32;
                    state.momentum_airborne = false;
                    state.dash_jump_airborne = false;
                    state.down_dashing = false;
                    Entity::setDeltaMovement_1(ent, look_x * 0.22f64, climb_vy, look_z * 0.22f64);
                    Entity::resetFallDistance(ent);
                    Player::playSound(player, SoundEvents::BREEZE_LAND(), 0.40f32, 1.45f32);
                    DashlockNetworkBridge::send_action(Self::ACT_MANTLE, false);
                    Self::store_prev_inputs(state, dash_down, jump_down, crouch_down, on_ground);
                    return;
                }
            }
        }

        // 5. Wall Jump & Double Jump (only when genuinely airborne — never on the vanilla first-jump tick!).
        if !on_ground && !state.prev_on_ground && state.airborne_ticks >= 2i32 && jump_pressed {
            // Suppress Wall Jump only when camera is facing straight into a climbable 1-2 block ledge.
            let facing_climbable_ledge: bool = looking_at_wall
                && DashlockPhysics::probe_mantle_height(player, look_x, look_z) > 0.0f64;
            if state.wall_coyote_ticks > 0i32 && !facing_climbable_ledge {
                let raw_cost: f64 = if state.wall_jumps_used == 0i32 {
                    0.0f64
                } else {
                    0.5f64 * stats.wall_jump_cost_multiplier
                };
                let ctx: DashlockActionContext =
                    DashlockApi::fire_action(player, Self::ACT_WALL_JUMP, raw_cost, stats);
                if !ctx.canceled && state.stamina >= ctx.stamina_cost {
                    state.stamina = state.stamina - ctx.stamina_cost;
                    let mut up_speed: f64 = Self::WALL_JUMP_BASE_UP
                        - (state.wall_jumps_used as f64) * Self::WALL_JUMP_UP_FATIGUE;
                    if up_speed < Self::WALL_JUMP_MIN_UP {
                        up_speed = Self::WALL_JUMP_MIN_UP;
                    }
                    state.wall_jumps_used = state.wall_jumps_used + 1i32;
                    state.wall_fatigue_ticks = Self::WALL_FATIGUE_TICKS;
                    state.wall_coyote_ticks = 0i32;
                    state.momentum_airborne = true;
                    state.dash_jump_airborne = false;
                    state.down_dashing = false;

                    // Deadlock-style Wall Jump:
                    // 1. Strip velocity moving into the wall, preserving wall-parallel momentum.
                    let nx: f64 = state.wall_normal_x;
                    let nz: f64 = state.wall_normal_z;
                    let v_dot_n: f64 = vx * nx + vz * nz;
                    let mut par_x: f64 = vx;
                    let mut par_z: f64 = vz;
                    if v_dot_n < 0.0f64 {
                        par_x = vx - v_dot_n * nx;
                        par_z = vz - v_dot_n * nz;
                    }

                    // 2. Project player wish input: remove into-wall component, scale normal push
                    //    gently when hugging/climbing along the wall, firmer when actively pushing away.
                    let has_input: bool = forward || backward || left || right;
                    let mut in_x: f64 = 0.0f64;
                    let mut in_z: f64 = 0.0f64;
                    let mut push: f64 = Self::WALL_JUMP_PUSH;
                    if has_input {
                        let w_dot_n: f64 = wish_x * nx + wish_z * nz;
                        if w_dot_n > 0.25f64 {
                            push = Self::WALL_JUMP_AWAY_PUSH;
                            in_x = wish_x * 0.20f64;
                            in_z = wish_z * 0.20f64;
                        } else if w_dot_n < 0.0f64 {
                            in_x = (wish_x - w_dot_n * nx) * 0.24f64;
                            in_z = (wish_z - w_dot_n * nz) * 0.24f64;
                        } else {
                            in_x = wish_x * 0.24f64;
                            in_z = wish_z * 0.24f64;
                        }
                    }

                    let out_x: f64 = par_x * 0.90f64 + in_x + nx * push;
                    let out_z: f64 = par_z * 0.90f64 + in_z + nz * push;
                    Entity::setDeltaMovement_1(ent, out_x, up_speed, out_z);
                    Entity::resetFallDistance(ent);
                    state.fov_boost = 0.10f32;
                    Player::playSound(player, SoundEvents::BREEZE_JUMP(), 0.65f32, 1.55f32);
                    DashlockNetworkBridge::send_action(Self::ACT_WALL_JUMP, false);
                    Self::store_prev_inputs(state, dash_down, jump_down, crouch_down, on_ground);
                    return;
                }
            } else {
                let max_air_jumps: i32 = 1i32 + stats.extra_air_jumps;
                if state.air_jumps_used < max_air_jumps {
                    let ctx: DashlockActionContext =
                        DashlockApi::fire_action(player, Self::ACT_DOUBLE_JUMP, 1.0f64, stats);
                    if !ctx.canceled && state.stamina >= ctx.stamina_cost {
                        state.stamina = state.stamina - ctx.stamina_cost;
                        state.air_jumps_used = state.air_jumps_used + 1i32;
                        state.down_dashing = false;
                        let next_vx: f64 = vx * 0.75f64 + wish_x * Self::DOUBLE_JUMP_HORIZ_BOOST;
                        let next_vz: f64 = vz * 0.75f64 + wish_z * Self::DOUBLE_JUMP_HORIZ_BOOST;
                        Entity::setDeltaMovement_1(
                            ent,
                            next_vx,
                            Self::DOUBLE_JUMP_VERT_SPEED,
                            next_vz,
                        );
                        Entity::resetFallDistance(ent);
                        Player::playSound(player, SoundEvents::BREEZE_JUMP(), 0.55f32, 1.15f32);
                        DashlockNetworkBridge::send_action(Self::ACT_DOUBLE_JUMP, false);
                        Self::store_prev_inputs(
                            state,
                            dash_down,
                            jump_down,
                            crouch_down,
                            on_ground,
                        );
                        return;
                    }
                }
            }
        }

        // 6. Slide entry & active Slide / Slide-Hop handling.
        if state.sliding {
            if jump_pressed {
                // Slide-Hop: carry slide velocity into an aerial jump.
                let mut hop_speed: f64 = state.slide_speed;
                if state.slide_ticks < Self::SLIDE_HOP_MIN_TICKS {
                    hop_speed = hop_speed * 0.85f64;
                }
                let ctx: DashlockActionContext =
                    DashlockApi::fire_action(player, Self::ACT_SLIDE_HOP, 0.0f64, stats);
                Self::set_sliding(player, state, false);
                if !ctx.canceled {
                    Entity::setDeltaMovement_1(
                        ent,
                        state.slide_dir_x * hop_speed,
                        0.42f64,
                        state.slide_dir_z * hop_speed,
                    );
                    state.momentum_airborne = true;
                    DashlockNetworkBridge::send_action(Self::ACT_SLIDE_HOP, false);
                } else {
                    DashlockNetworkBridge::send_action(Self::ACT_SLIDE_END, false);
                }
            } else if !crouch_down || state.slide_speed < Self::SLIDE_MIN_CONTINUE_SPEED {
                state.slide_air_ticks = 0i32;
                Self::set_sliding(player, state, false);
                DashlockNetworkBridge::send_action(Self::ACT_SLIDE_END, false);
            } else if !on_ground {
                // Allow brief airborne ticks (<= 5) when sliding down 1-block Minecraft slopes/steps.
                state.slide_air_ticks = state.slide_air_ticks + 1i32;
                if state.slide_air_ticks > 5i32 {
                    state.slide_air_ticks = 0i32;
                    state.momentum_airborne = true;
                    Self::set_sliding(player, state, false);
                    DashlockNetworkBridge::send_action(Self::ACT_SLIDE_END, false);
                } else {
                    Entity::setDeltaMovement_1(
                        ent,
                        state.slide_dir_x * state.slide_speed,
                        vy,
                        state.slide_dir_z * state.slide_speed,
                    );
                }
            } else {
                // Active slide tick: downhill slope acceleration & two-stage decay.
                state.slide_air_ticks = 0i32;
                state.slide_ticks = state.slide_ticks + 1i32;
                let downhill: bool = DashlockPhysics::is_sliding_downhill(
                    player,
                    state.slide_dir_x,
                    state.slide_dir_z,
                );
                if downhill {
                    state.slide_ticks = 0i32;
                    if state.slide_speed < Self::SLIDE_MAX_SPEED {
                        state.slide_speed = state.slide_speed
                            + Self::SLIDE_SLOPE_ACCEL * stats.slide_speed_multiplier;
                        if state.slide_speed > Self::SLIDE_MAX_SPEED {
                            state.slide_speed = Self::SLIDE_MAX_SPEED;
                        }
                    }
                } else if state.slide_ticks <= state.slide_decay_limit {
                    state.slide_speed = state.slide_speed * Self::SLIDE_NORMAL_DRAG;
                } else {
                    state.slide_speed = state.slide_speed * Self::SLIDE_HEAVY_DRAG;
                }
                // Gentle steering while sliding.
                let steer_x: f64 = state.slide_dir_x * 0.94f64 + wish_x * 0.06f64;
                let steer_z: f64 = state.slide_dir_z * 0.94f64 + wish_z * 0.06f64;
                let steer_len: f64 = JMath::sqrt(steer_x * steer_x + steer_z * steer_z);
                if steer_len > 0.0001f64 {
                    state.slide_dir_x = steer_x / steer_len;
                    state.slide_dir_z = steer_z / steer_len;
                }
                Entity::setDeltaMovement_1(
                    ent,
                    state.slide_dir_x * state.slide_speed,
                    vy,
                    state.slide_dir_z * state.slide_speed,
                );
                if state.fov_boost < 0.05f32 {
                    state.fov_boost = 0.05f32;
                }
            }
        } else if on_ground && state.dash_ticks <= 0i32 {
            let want_slide: bool = crouch_down
                && (state.crouch_buffer_ticks > 0i32
                    || just_landed
                    || state.down_dashing
                    || state.just_mantled);
            let inherited_speed: f64 = if just_landed && state.last_air_speed * 0.96f64 > horiz_speed
            {
                state.last_air_speed * 0.96f64
            } else {
                horiz_speed
            };
            let fast_enough: bool = inherited_speed >= Self::SLIDE_MIN_ENTRY_SPEED
                || state.down_dashing
                || state.just_mantled;
            if want_slide && fast_enough {
                let mut dir_x: f64 = wish_x;
                let mut dir_z: f64 = wish_z;
                if horiz_speed > 0.05f64 {
                    dir_x = vx / horiz_speed;
                    dir_z = vz / horiz_speed;
                }
                let is_mantle_slide: bool = state.just_mantled;
                let min_entry: f64 = if is_mantle_slide {
                    Self::MANTLE_SLIDE_SPEED
                } else if state.down_dashing {
                    0.44f64
                } else {
                    0.29f64
                };
                let base_entry: f64 = if inherited_speed > min_entry {
                    inherited_speed
                } else {
                    min_entry
                };
                let entry_speed: f64 = base_entry * stats.slide_speed_multiplier;
                let decay_ticks: i32 = if just_landed || state.down_dashing || is_mantle_slide {
                    Self::SLIDE_DECAY_AIR_TICKS + stats.slide_decay_bonus_ticks
                } else {
                    Self::SLIDE_DECAY_GROUND_TICKS + stats.slide_decay_bonus_ticks
                };
                state.down_dashing = false;
                state.just_mantled = false;
                state.last_air_speed = 0.0f64;
                Self::enter_slide(player, state, stats, dir_x, dir_z, entry_speed, decay_ticks);
                if is_mantle_slide {
                    state.fov_boost = 0.12f32;
                    Player::playSound(player, SoundEvents::BREEZE_JUMP(), 0.55f32, 1.30f32);
                }
            } else if just_landed {
                state.down_dashing = false;
                state.just_mantled = false;
                state.last_air_speed = 0.0f64;
            }
        }

        Self::store_prev_inputs(state, dash_down, jump_down, crouch_down, on_ground);
    }

    pub fn enter_slide(
        player: Player,
        state: PlayerMovementState,
        stats: DashlockStats,
        dir_x: f64,
        dir_z: f64,
        entry_speed: f64,
        decay_ticks: i32,
    ) {
        let ctx: DashlockActionContext =
            DashlockApi::fire_action(player, Self::ACT_SLIDE_START, 0.0f64, stats);
        if ctx.canceled {
            return;
        }
        state.slide_dir_x = dir_x;
        state.slide_dir_z = dir_z;
        let mut clamped: f64 = entry_speed;
        if clamped > Self::SLIDE_INHERIT_CAP {
            clamped = Self::SLIDE_INHERIT_CAP;
        }
        state.slide_speed = clamped;
        state.slide_ticks = 0i32;
        state.slide_air_ticks = 0i32;
        state.slide_decay_limit = decay_ticks;
        state.crouch_buffer_ticks = 0i32;
        Self::set_sliding(player, state, true);
        state.fov_boost = 0.06f32;
        Player::playSound(player, SoundEvents::BREEZE_SLIDE(), 0.55f32, 1.15f32);
        DashlockNetworkBridge::send_action(Self::ACT_SLIDE_START, true);
    }

    pub fn store_prev_inputs(
        state: PlayerMovementState,
        dash_down: bool,
        jump_down: bool,
        crouch_down: bool,
        on_ground: bool,
    ) {
        state.prev_dash_down = dash_down;
        state.prev_jump_down = jump_down;
        state.prev_crouch_down = crouch_down;
        state.prev_on_ground = on_ground;
    }

    /// Server-side per-tick maintenance invoked from `PlayerMixin#tick`.
    pub fn tick_server_player(player: Player) {
        let state: PlayerMovementState = DashlockApi::get_player_state(player);
        let stats: DashlockStats = state.cached_stats;
        DashlockApi::compute_stats(player, stats);
        Self::tick_stamina(state, stats);

        let ent: Entity = player.cast::<Entity>();
        let on_ground: bool = Entity::onGround(ent);
        if on_ground {
            if state.momentum_airborne {
                state.momentum_airborne = false;
                if state.grace_ticks < 10i32 {
                    state.grace_ticks = 10i32;
                }
            }
            if state.grace_ticks > 0i32 {
                state.grace_ticks = state.grace_ticks - 1i32;
            }
        } else if state.momentum_airborne {
            // Keep grace active throughout the entire airborne arc until 10 ticks after landing.
            if state.grace_ticks < 15i32 {
                state.grace_ticks = 15i32;
            }
        } else if state.grace_ticks > 0i32 {
            state.grace_ticks = state.grace_ticks - 1i32;
        }

        if state.sliding && DashlockPhysics::is_movement_blocked(player, stats) {
            Self::set_sliding(player, state, false);
        }
    }

    /// Handles a validated C2S `dashlock:action` packet on the server.
    pub fn handle_server_action(player: Player, action: i32, sliding: bool) {
        let state: PlayerMovementState = DashlockApi::get_player_state(player);
        let stats: DashlockStats = state.cached_stats;
        DashlockApi::compute_stats(player, stats);
        if DashlockPhysics::is_movement_blocked(player, stats) {
            Self::set_sliding(player, state, false);
            return;
        }

        let mut base_cost: f64 = 0.0f64;
        if action == Self::ACT_DASH
            || action == Self::ACT_AIR_DASH
            || action == Self::ACT_DASH_JUMP
            || action == Self::ACT_DOUBLE_JUMP
        {
            base_cost = 1.0f64;
        } else if action == Self::ACT_DOWN_DASH {
            base_cost = 0.5f64;
        } else if action == Self::ACT_WALL_JUMP {
            if state.wall_jumps_used > 0i32 {
                base_cost = 0.5f64 * stats.wall_jump_cost_multiplier;
            }
            state.wall_jumps_used = state.wall_jumps_used + 1i32;
            state.wall_fatigue_ticks = Self::WALL_FATIGUE_TICKS;
        }

        let ctx: DashlockActionContext = DashlockApi::fire_action(player, action, base_cost, stats);
        if !ctx.canceled {
            if state.stamina >= ctx.stamina_cost {
                state.stamina = state.stamina - ctx.stamina_cost;
            } else {
                state.stamina = 0.0f64;
            }
            state.grace_ticks = Self::SERVER_GRACE_TICKS;
            if action == Self::ACT_AIR_DASH
                || action == Self::ACT_DASH_JUMP
                || action == Self::ACT_DOUBLE_JUMP
                || action == Self::ACT_WALL_JUMP
                || action == Self::ACT_DOWN_DASH
                || action == Self::ACT_MANTLE
            {
                state.momentum_airborne = true;
                let ent: Entity = player.cast::<Entity>();
                Entity::resetFallDistance(ent);
            }
        }

        if action == Self::ACT_SLIDE_START {
            Self::set_sliding(player, state, sliding);
        } else if action == Self::ACT_SLIDE_END || action == Self::ACT_SLIDE_HOP {
            Self::set_sliding(player, state, false);
        }
    }

    /// Preserves Source-2-like low air drag when the player is in a momentum airborne state
    /// (Dash-Jump, Air-Dash, Wall-Jump, or Slide-Hop).
    pub fn apply_momentum_after_travel(player: Player, pre_vx: f64, pre_vz: f64) {
        let ent: Entity = player.cast::<Entity>();
        if Entity::onGround(ent) {
            return;
        }
        let state: PlayerMovementState = DashlockApi::get_player_state(player);
        if !state.momentum_airborne || state.dash_ticks > 0i32 {
            return;
        }
        let pre_spd: f64 = JMath::sqrt(pre_vx * pre_vx + pre_vz * pre_vz);
        if pre_spd < 0.30f64 {
            state.momentum_airborne = false;
            return;
        }
        let cur: Vec3 = Entity::getDeltaMovement(ent);
        let cur_x: f64 = Vec3::x(cur);
        let cur_y: f64 = Vec3::y(cur);
        let cur_z: f64 = Vec3::z(cur);
        let cur_spd: f64 = JMath::sqrt(cur_x * cur_x + cur_z * cur_z);

        // If the player clipped a block edge/wall (horizontal collision or sudden >40% speed drop),
        // cancel momentum retention so they never ricochet off block corners.
        if Entity::horizontalCollision(ent) || cur_spd < pre_spd * 0.60f64 {
            state.momentum_airborne = false;
            state.dash_jump_airborne = false;
            return;
        }

        // Dash-Jump gets Deadlock's signature ultra-low air drag (0.985) for a long gliding arc;
        // other momentum jumps use a crisper 0.965 retention.
        let retention: f64 = if state.dash_jump_airborne {
            0.985f64
        } else {
            0.965f64
        };
        let target_spd: f64 = pre_spd * retention;
        if cur_spd > 0.01f64 {
            let mut next_spd: f64 = cur_spd;
            if cur_spd < target_spd {
                let mut scale: f64 = target_spd / cur_spd;
                // Vanilla air drag is 0.91 -> compensating to 0.985 never needs > 1.12x scaling.
                if scale > 1.12f64 {
                    scale = 1.12f64;
                }
                next_spd = cur_spd * scale;
            }

            // Source-2-style Air-Strafe: smoothly curve airborne trajectory toward player wish input
            // without bleeding speed, enabling fluid mid-air turns around trees and corners.
            let mut dir_x: f64 = cur_x / cur_spd;
            let mut dir_z: f64 = cur_z / cur_spd;
            if state.has_air_wish {
                let blend_x: f64 = dir_x * 0.90f64 + state.air_wish_x * 0.10f64;
                let blend_z: f64 = dir_z * 0.90f64 + state.air_wish_z * 0.10f64;
                let blend_len: f64 = JMath::sqrt(blend_x * blend_x + blend_z * blend_z);
                if blend_len > 0.0001f64 {
                    dir_x = blend_x / blend_len;
                    dir_z = blend_z / blend_len;
                }
            }
            Entity::setDeltaMovement_1(ent, dir_x * next_spd, cur_y, dir_z * next_spd);
        }
    }
}
