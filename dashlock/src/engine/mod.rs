//! Deadlock-inspired movement physics, terrain probes, and core state machine
//! (100% pure JVM bytecode).

use mc_26_4_sys::net::minecraft::client::KeyMapping;
use mc_26_4_sys::net::minecraft::client::player::{ClientInput, LocalPlayer};
use mc_26_4_sys::net::minecraft::core::BlockPos;
use mc_26_4_sys::net::minecraft::core::particles::{ParticleOptions, ParticleTypes};
use mc_26_4_sys::net::minecraft::sounds::SoundEvents;
use mc_26_4_sys::net::minecraft::world::entity::player::{Abilities, Input, Player};
use mc_26_4_sys::net::minecraft::world::entity::{Entity, LivingEntity};
use mc_26_4_sys::net::minecraft::world::level::Level;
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
    pub const WALL_COYOTE_TICKS: i32 = 3i32;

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

    /// Requires at least 2 distinct stacked vertical solid blocks (sampled >= 1.05 blocks apart
    /// so two samples can NEVER land inside the same 1-block-tall block).
    pub fn has_wall_column(level: Level, x: f64, z: f64, y_low: f64, y_mid: f64) -> bool {
        let mid: bool = Self::is_solid_at(level, x, y_mid, z);
        if !mid {
            return false;
        }
        Self::is_solid_at(level, x, y_low, z) || Self::is_solid_at(level, x, y_mid + 1.05f64, z)
    }

    /// Detects an adjacent vertical wall (>= 2 stacked blocks tall) with tight proximity (0.28 blocks)
    /// while sampling corners/edges so pillars and wall corners never miss.
    pub fn probe_wall(player: Player, state: PlayerMovementState) {
        let ent: Entity = player.cast::<Entity>();
        let level: Level = Entity::level(ent);
        let bb: AABB = Entity::getBoundingBox(ent);
        let cx: f64 = (AABB::minX(bb) + AABB::maxX(bb)) * 0.5f64;
        let cz: f64 = (AABB::minZ(bb) + AABB::maxZ(bb)) * 0.5f64;
        let y_low: f64 = AABB::minY(bb) + 0.20f64;
        let y_mid: f64 = AABB::minY(bb) + 1.25f64;
        let pad: f64 = 0.28f64;
        let edge: f64 = 0.22f64;

        let mut nx: f64 = 0.0f64;
        let mut nz: f64 = 0.0f64;

        let px_hi: f64 = AABB::maxX(bb) + pad;
        if Self::has_wall_column(level, px_hi, cz, y_low, y_mid)
            || Self::has_wall_column(level, px_hi, cz - edge, y_low, y_mid)
            || Self::has_wall_column(level, px_hi, cz + edge, y_low, y_mid)
        {
            nx = nx - 1.0f64;
        }
        let px_lo: f64 = AABB::minX(bb) - pad;
        if Self::has_wall_column(level, px_lo, cz, y_low, y_mid)
            || Self::has_wall_column(level, px_lo, cz - edge, y_low, y_mid)
            || Self::has_wall_column(level, px_lo, cz + edge, y_low, y_mid)
        {
            nx = nx + 1.0f64;
        }
        let pz_hi: f64 = AABB::maxZ(bb) + pad;
        if Self::has_wall_column(level, cx, pz_hi, y_low, y_mid)
            || Self::has_wall_column(level, cx - edge, pz_hi, y_low, y_mid)
            || Self::has_wall_column(level, cx + edge, pz_hi, y_low, y_mid)
        {
            nz = nz - 1.0f64;
        }
        let pz_lo: f64 = AABB::minZ(bb) - pad;
        if Self::has_wall_column(level, cx, pz_lo, y_low, y_mid)
            || Self::has_wall_column(level, cx - edge, pz_lo, y_low, y_mid)
            || Self::has_wall_column(level, cx + edge, pz_lo, y_low, y_mid)
        {
            nz = nz + 1.0f64;
        }

        let len: f64 = JMath::sqrt(nx * nx + nz * nz);
        if len > 0.01f64 {
            state.wall_normal_x = nx / len;
            state.wall_normal_z = nz / len;
            state.wall_coyote_ticks = Self::WALL_COYOTE_TICKS;
        } else if state.wall_coyote_ticks > 0i32 {
            // Clear coyote immediately if actively moving away from the wall so jumping forward
            // off a wall behind you cleanly triggers Double Jump instead of a phantom wall-kick.
            let vel: Vec3 = Entity::getDeltaMovement(ent);
            let away_spd: f64 =
                Vec3::x(vel) * state.wall_normal_x + Vec3::z(vel) * state.wall_normal_z;
            if away_spd > 0.15f64 {
                state.wall_coyote_ticks = 0i32;
            } else {
                state.wall_coyote_ticks = state.wall_coyote_ticks - 1i32;
            }
        }
    }

    /// Returns `true` if the player's current horizontal velocity will contact a solid wall
    /// within the next tick, allowing a 1-tick early Space press to buffer into Wall-Jump
    /// instead of prematurely burning a 1-stamina Double Jump.
    pub fn is_approaching_wall(player: Player, vx: f64, vz: f64) -> bool {
        let spd: f64 = JMath::sqrt(vx * vx + vz * vz);
        if spd < 0.08f64 {
            return false;
        }
        let ent: Entity = player.cast::<Entity>();
        let level: Level = Entity::level(ent);
        let px: f64 = Entity::getX(ent);
        let py: f64 = Entity::getY(ent);
        let pz: f64 = Entity::getZ(ent);
        let probe_dist: f64 = 0.55f64;
        let nx: f64 = px + (vx / spd) * probe_dist;
        let nz: f64 = pz + (vz / spd) * probe_dist;
        Self::has_wall_column(level, nx, nz, py + 0.20f64, py + 1.25f64)
    }

    /// Returns `true` if there is a low ceiling (1-block gap or top trapdoor) directly above
    /// or immediately ahead along the slide direction, requiring full 0.6-block prone ducking.
    pub fn needs_low_slide_clearance(player: Player, dir_x: f64, dir_z: f64) -> bool {
        let ent: Entity = player.cast::<Entity>();
        let level: Level = Entity::level(ent);
        let px: f64 = Entity::getX(ent);
        let py: f64 = Entity::getY(ent);
        let pz: f64 = Entity::getZ(ent);
        let ax: f64 = px + dir_x * 0.70f64;
        let az: f64 = pz + dir_z * 0.70f64;
        Self::is_solid_at(level, px, py + 0.90f64, pz)
            || Self::is_solid_at(level, px, py + 1.15f64, pz)
            || Self::is_solid_at(level, ax, py + 0.90f64, az)
            || Self::is_solid_at(level, ax, py + 1.15f64, az)
    }

    /// Checks if the player's toes are barely clipping (0.05..0.22 blocks) below a clear walkable
    /// ledge directly ahead (subtle anti-snag forgiveness, never levitates up taller walls).
    pub fn has_ledge_forgiveness(player: Player, dir_x: f64, dir_z: f64) -> bool {
        let ent: Entity = player.cast::<Entity>();
        let level: Level = Entity::level(ent);
        let px: f64 = Entity::getX(ent);
        let py: f64 = Entity::getY(ent);
        let pz: f64 = Entity::getZ(ent);

        let ledge_top: f64 = JMath::floor(py) + 1.0f64;
        let dh: f64 = ledge_top - py;
        if dh < 0.05f64 || dh > 0.22f64 {
            return false;
        }
        let front_x: f64 = px + dir_x * 0.52f64;
        let front_z: f64 = pz + dir_z * 0.52f64;
        let has_ledge: bool = Self::is_solid_at(level, front_x, ledge_top - 0.25f64, front_z);
        let clear_low: bool = !Self::is_solid_at(level, front_x, ledge_top + 0.20f64, front_z);
        let clear_high: bool = !Self::is_solid_at(level, front_x, ledge_top + 1.20f64, front_z);
        has_ledge && clear_low && clear_high
    }

    /// Returns `true` if the player is genuinely descending stairs, slabs, or a terrain drop.
    pub fn is_sliding_downhill(
        player: Player,
        state: PlayerMovementState,
        dir_x: f64,
        dir_z: f64,
    ) -> bool {
        let ent: Entity = player.cast::<Entity>();
        let level: Level = Entity::level(ent);
        let px: f64 = Entity::getX(ent);
        let py: f64 = Entity::getY(ent);
        let pz: f64 = Entity::getZ(ent);

        // Actively descending right now (stairs, slabs, or slopes).
        if py < state.prev_py - 0.02f64 {
            return true;
        }

        // Check for a half-block or 1-block drop ahead along the slide direction.
        let ahead_x: f64 = px + dir_x * 1.10f64;
        let ahead_z: f64 = pz + dir_z * 1.10f64;
        let ahead_same: bool = Self::is_solid_at(level, ahead_x, py - 0.25f64, ahead_z);
        if !ahead_same {
            let ahead_half_drop: bool = Self::is_solid_at(level, ahead_x, py - 0.75f64, ahead_z);
            let ahead_full_drop: bool = Self::is_solid_at(level, ahead_x, py - 1.25f64, ahead_z);
            if ahead_half_drop || ahead_full_drop {
                return true;
            }
        }
        false
    }

    /// Spawns subtle foot-level directional cloud burst particles without obstructing first-person view.
    pub fn spawn_burst_particles(player: Player, dir_x: f64, dir_z: f64, count: i32) {
        let ent: Entity = player.cast::<Entity>();
        let level: Level = Entity::level(ent);
        let px: f64 = Entity::getX(ent);
        let py: f64 = Entity::getY(ent) + 0.12f64;
        let pz: f64 = Entity::getZ(ent);
        let cloud: ParticleOptions = ParticleTypes::CLOUD().cast::<ParticleOptions>();

        // Perpendicular vector for spreading puffs slightly left/right of the feet.
        let perp_x: f64 = -dir_z;
        let perp_z: f64 = dir_x;
        let mut i: i32 = 0i32;
        while i < count {
            let spread: f64 = ((i as f64) - ((count - 1i32) as f64) * 0.5f64) * 0.22f64;
            let sx: f64 = px - dir_x * 0.22f64 + perp_x * spread;
            let sz: f64 = pz - dir_z * 0.22f64 + perp_z * spread;
            Level::addParticle(
                level,
                cloud,
                sx,
                py,
                sz,
                -dir_x * 0.08f64,
                0.02f64,
                -dir_z * 0.08f64,
            );
            i = i + 1i32;
        }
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
    pub const DASH_POST_GLIDE_TICKS: i32 = 2i32;
    pub const DASH_SPEED: f64 = 0.46f64;
    pub const AIR_DASH_SPEED: f64 = 0.42f64;
    pub const DASH_JUMP_WINDOW_START: i32 = 3i32;
    pub const DASH_JUMP_WINDOW_END: i32 = 9i32;
    pub const DASH_JUMP_HORIZ_SPEED: f64 = 0.58f64;
    pub const DASH_JUMP_VERT_SPEED: f64 = 0.41f64;
    pub const DOUBLE_JUMP_VERT_SPEED: f64 = 0.42f64;
    pub const DOUBLE_JUMP_HORIZ_BOOST: f64 = 0.20f64;
    pub const DOWN_DASH_VERT_SPEED: f64 = -0.72f64;
    pub const SLIDE_MIN_ENTRY_SPEED: f64 = 0.23f64;
    pub const SLIDE_MIN_CONTINUE_SPEED: f64 = 0.12f64;
    pub const SLIDE_MAX_SPEED: f64 = 0.44f64;
    pub const SLIDE_INHERIT_CAP: f64 = 0.62f64;
    pub const SLIDE_DECAY_DASH_TICKS: i32 = 16i32;
    pub const SLIDE_DECAY_AIR_TICKS: i32 = 12i32;
    pub const SLIDE_DECAY_GROUND_TICKS: i32 = 9i32;
    pub const SLIDE_NORMAL_DRAG: f64 = 0.972f64;
    pub const SLIDE_HEAVY_DRAG: f64 = 0.760f64;
    pub const SLIDE_SLOPE_ACCEL: f64 = 0.012f64;
    pub const SLIDE_HOP_MIN_TICKS: i32 = 10i32;
    pub const WALL_JUMP_AWAY_SPEED: f64 = 0.46f64;
    pub const WALL_JUMP_PARALLEL_SPEED: f64 = 0.40f64;
    pub const WALL_JUMP_MAX_SPEED: f64 = 0.62f64;
    pub const WALL_JUMP_BASE_UP: f64 = 0.50f64;
    pub const WALL_JUMP_UP_FATIGUE: f64 = 0.06f64;
    pub const WALL_JUMP_SAME_WALL_PENALTY: f64 = 0.08f64;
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
            if active {
                state.slide_low_clearance = DashlockPhysics::needs_low_slide_clearance(
                    player,
                    state.slide_dir_x,
                    state.slide_dir_z,
                );
            } else {
                state.slide_low_clearance = false;
            }
            let ent: Entity = player.cast::<Entity>();
            Entity::refreshDimensions(ent);
        }
    }

    /// Client-side per-tick driver invoked from `LocalPlayerMixin#aiStep` before `super.aiStep()`.
    pub fn tick_client_player(local_player: LocalPlayer) {
        let player: Player = local_player.cast::<Player>();
        let ent: Entity = local_player.cast::<Entity>();
        let living: LivingEntity = local_player.cast::<LivingEntity>();
        let state: PlayerMovementState = DashlockApi::get_player_state(player);
        let stats: DashlockStats = state.cached_stats;
        DashlockApi::compute_stats(player, stats);

        state.suppress_vanilla_jump = false;
        if state.dash_post_ticks > 0i32 {
            state.dash_post_ticks = state.dash_post_ticks - 1i32;
        }

        Self::tick_stamina(state, stats);

        // Smoothly decay FOV boost toward 0.
        if state.fov_boost > 0.002f32 {
            state.fov_boost = state.fov_boost * 0.84f32;
        } else {
            state.fov_boost = 0.0f32;
        }

        let py: f64 = Entity::getY(ent);

        // Sustain seamless slide-to-swim dive for ~0.5s so holding Shift during entry
        // doesn't immediately cancel vanilla sprint-swimming.
        if state.dive_swim_ticks > 0i32 {
            if Entity::isInWater(ent) {
                state.dive_swim_ticks = state.dive_swim_ticks - 1i32;
                Entity::setSprinting(ent, true);
                Entity::setSwimming(ent, true);
            } else {
                state.dive_swim_ticks = 0i32;
            }
        }

        if DashlockPhysics::is_movement_blocked(player, stats) {
            if state.sliding {
                let into_water: bool = Entity::isInWater(ent);
                let carry_spd: f64 = state.slide_speed * 0.85f64;
                let carry_x: f64 = state.slide_dir_x;
                let carry_z: f64 = state.slide_dir_z;
                Self::set_sliding(player, state, false);
                DashlockNetworkBridge::send_action(Self::ACT_SLIDE_END, false);
                if into_water {
                    state.dive_swim_ticks = 10i32;
                    Entity::setSprinting(ent, true);
                    Entity::setSwimming(ent, true);
                    Entity::setDeltaMovement_1(
                        ent,
                        carry_x * carry_spd,
                        -0.14f64,
                        carry_z * carry_spd,
                    );
                }
            }
            state.dash_ticks = 0i32;
            state.dash_post_ticks = 0i32;
            state.dash_jump_window_ticks = 0i32;
            state.momentum_airborne = false;
            state.dash_jump_airborne = false;
            state.down_dashing = false;
            state.prev_py = py;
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
        // Only buffer Jump while airborne (for Wall-Jump) or during a Ground Dash / Dash-Jump window.
        // A plain ground jump is consumed immediately by vanilla jumpFromGround() and must never
        // bleed into airborne Wall-Jump on tick 2.
        let allow_jump_buffer: bool =
            !on_ground || state.dash_ticks > 0i32 || state.dash_elapsed > 0i32;
        if jump_pressed && allow_jump_buffer {
            state.jump_buffer_ticks = 3i32;
        } else if !allow_jump_buffer {
            state.jump_buffer_ticks = 0i32;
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
            state.last_wall_normal_x = 0.0f64;
            state.last_wall_normal_z = 0.0f64;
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
        let wish_x: f64 = DashlockPhysics::wish_dir_x(yaw, forward, backward, left, right);
        let wish_z: f64 = DashlockPhysics::wish_dir_z(yaw, forward, backward, left, right);

        let vel: Vec3 = Entity::getDeltaMovement(ent);
        let vx: f64 = Vec3::x(vel);
        let vy: f64 = Vec3::y(vel);
        let vz: f64 = Vec3::z(vel);
        let horiz_speed: f64 = JMath::sqrt(vx * vx + vz * vz);

        let has_dir_input: bool = forward || backward || left || right;

        // Track airborne horizontal speed and steering input for lossless Air-Slide & Air-Strafe.
        state.air_wish_x = wish_x;
        state.air_wish_z = wish_z;
        state.has_air_wish = has_dir_input;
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
                state.dash_post_ticks = 0i32;
                state.dash_elapsed = 0i32;
                state.dash_jump_window_ticks = 0i32;
                state.jump_buffer_ticks = 0i32;
                state.ground_coyote_ticks = 0i32;
                state.suppress_vanilla_jump = true;
                LivingEntity::setJumping(living, false);
                Self::set_sliding(player, state, false);

                // Subtle 15% directional steering on takeoff if holding WASD.
                let mut dj_x: f64 = state.dash_dir_x;
                let mut dj_z: f64 = state.dash_dir_z;
                if has_dir_input {
                    let bx: f64 = dj_x * 0.85f64 + wish_x * 0.15f64;
                    let bz: f64 = dj_z * 0.85f64 + wish_z * 0.15f64;
                    let blen: f64 = JMath::sqrt(bx * bx + bz * bz);
                    if blen > 0.0001f64 {
                        dj_x = bx / blen;
                        dj_z = bz / blen;
                    }
                }
                let speed: f64 = Self::DASH_JUMP_HORIZ_SPEED * stats.dash_jump_multiplier;
                Entity::setDeltaMovement_1(
                    ent,
                    dj_x * speed,
                    Self::DASH_JUMP_VERT_SPEED,
                    dj_z * speed,
                );
                state.momentum_airborne = true;
                state.dash_jump_airborne = true;
                state.fov_boost = 0.18f32;
                LivingEntity::set_xxa(living, 0.0f32);
                LivingEntity::set_zza(living, 0.0f32);
                Player::playSound(player, SoundEvents::AMETHYST_BLOCK_CHIME(), 0.75f32, 1.55f32);
                Player::playSound(player, SoundEvents::BREEZE_JUMP(), 0.85f32, 1.15f32);
                DashlockPhysics::spawn_burst_particles(player, dj_x, dj_z, 3i32);
                DashlockNetworkBridge::send_action(Self::ACT_DASH_JUMP, false);
                Self::store_prev_inputs(state, dash_down, jump_down, crouch_down, on_ground, py);
                return;
            }
        }

        // If Jump is pressed 1-2 ticks early during a Ground Dash (before the cyan window opens),
        // suppress vanilla jumpFromGround() so the 3-tick jump buffer fires a clean Dash-Jump.
        if state.dash_ticks > 0i32
            && !state.dash_is_air
            && (jump_pressed || state.jump_buffer_ticks > 0i32)
            && state.stamina >= 1.0f64
        {
            state.suppress_vanilla_jump = true;
            LivingEntity::setJumping(living, false);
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
                    state.dash_post_ticks = 0i32;
                    Entity::setDeltaMovement_1(
                        ent,
                        vx * 0.9f64,
                        Self::DOWN_DASH_VERT_SPEED,
                        vz * 0.9f64,
                    );
                    state.fov_boost = 0.08f32;
                    LivingEntity::set_xxa(living, 0.0f32);
                    LivingEntity::set_zza(living, 0.0f32);
                    Player::playSound(player, SoundEvents::BREEZE_LAND(), 0.70f32, 1.30f32);
                    DashlockNetworkBridge::send_action(Self::ACT_DOWN_DASH, false);
                    Self::store_prev_inputs(
                        state,
                        dash_down,
                        jump_down,
                        crouch_down,
                        on_ground,
                        py,
                    );
                    return;
                }
            } else if grounded_or_coyote {
                // Ground Dash (supports 4-tick ground coyote time when running off a ledge).
                let ctx: DashlockActionContext =
                    DashlockApi::fire_action(player, Self::ACT_DASH, 1.0f64, stats);
                if !ctx.canceled && state.stamina >= ctx.stamina_cost {
                    state.stamina = state.stamina - ctx.stamina_cost;
                    state.dash_ticks = Self::DASH_DURATION_TICKS;
                    state.dash_post_ticks = 0i32;
                    state.dash_elapsed = 1i32;
                    state.dash_is_air = false;
                    state.ground_coyote_ticks = 0i32;
                    state.dash_dir_x = wish_x;
                    state.dash_dir_z = wish_z;
                    Self::set_sliding(player, state, false);
                    let speed: f64 = Self::DASH_SPEED * stats.dash_strength_multiplier;
                    Entity::setDeltaMovement_1(ent, wish_x * speed, vy, wish_z * speed);
                    state.fov_boost = 0.10f32;
                    LivingEntity::set_xxa(living, 0.0f32);
                    LivingEntity::set_zza(living, 0.0f32);
                    Player::playSound(player, SoundEvents::PLAYER_ATTACK_SWEEP(), 0.35f32, 1.45f32);
                    Player::playSound(player, SoundEvents::BREEZE_CHARGE(), 0.40f32, 1.40f32);
                    DashlockPhysics::spawn_burst_particles(player, wish_x, wish_z, 2i32);
                    DashlockNetworkBridge::send_action(Self::ACT_DASH, false);
                    Self::store_prev_inputs(
                        state,
                        dash_down,
                        jump_down,
                        crouch_down,
                        on_ground,
                        py,
                    );
                    return;
                }
            } else {
                // Air Dash (true zero-gravity horizontal burst).
                let max_air_dashes: i32 = 1i32 + stats.extra_air_dashes;
                if state.air_dashes_used < max_air_dashes {
                    let ctx: DashlockActionContext =
                        DashlockApi::fire_action(player, Self::ACT_AIR_DASH, 1.0f64, stats);
                    if !ctx.canceled && state.stamina >= ctx.stamina_cost {
                        state.stamina = state.stamina - ctx.stamina_cost;
                        state.air_dashes_used = state.air_dashes_used + 1i32;
                        state.dash_ticks = Self::DASH_DURATION_TICKS;
                        state.dash_post_ticks = 0i32;
                        state.dash_elapsed = 0i32;
                        state.dash_is_air = true;
                        state.dash_dir_x = wish_x;
                        state.dash_dir_z = wish_z;
                        state.momentum_airborne = true;
                        state.down_dashing = false;
                        let speed: f64 = Self::AIR_DASH_SPEED * stats.dash_strength_multiplier;
                        Entity::setDeltaMovement_1(ent, wish_x * speed, 0.02f64, wish_z * speed);
                        Entity::resetFallDistance(ent);
                        state.fov_boost = 0.11f32;
                        LivingEntity::set_xxa(living, 0.0f32);
                        LivingEntity::set_zza(living, 0.0f32);
                        Player::playSound(
                            player,
                            SoundEvents::BREEZE_SHOOT(),
                            0.55f32,
                            1.40f32,
                        );
                        DashlockPhysics::spawn_burst_particles(player, wish_x, wish_z, 2i32);
                        DashlockNetworkBridge::send_action(Self::ACT_AIR_DASH, false);
                        Self::store_prev_inputs(
                            state,
                            dash_down,
                            jump_down,
                            crouch_down,
                            on_ground,
                            py,
                        );
                        return;
                    }
                }
            }
        }

        // 4. Ongoing Dash impulse maintenance (and Dash-Slide cancel on crouch).
        if state.dash_ticks > 0i32 {
            if on_ground && crouch_down {
                // Cancel ground dash directly into Dash-Slide (0.8s decay window) and clear
                // Dash-Jump window so pressing Jump while sliding fires a free Slide-Hop.
                state.dash_ticks = 0i32;
                state.dash_post_ticks = 0i32;
                state.dash_elapsed = 0i32;
                state.dash_jump_window_ticks = 0i32;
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
                // Front-loaded ease-out curve; Air Dash keeps a higher floor so momentum never stalls.
                let progress: f64 =
                    (state.dash_ticks as f64) / (Self::DASH_DURATION_TICKS as f64);
                let envelope: f64 = if state.dash_is_air {
                    0.62f64 + 0.38f64 * progress
                } else {
                    0.52f64 + 0.48f64 * progress
                };
                state.dash_ticks = state.dash_ticks - 1i32;
                if state.dash_ticks == 0i32 && !state.dash_is_air {
                    state.dash_post_ticks = Self::DASH_POST_GLIDE_TICKS;
                }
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

        let in_water: bool = Entity::isInWater(ent);

        // 5. Wall Jump & Double Jump (only when genuinely airborne and out of water!).
        // Authentic Deadlock Wall Jump: works facing the wall (higher vault + light rebound),
        // parallel along the wall, or pushing away (stronger horizontal fling).
        if !on_ground
            && !in_water
            && !state.prev_on_ground
            && state.airborne_ticks >= 2i32
            && (jump_pressed || state.jump_buffer_ticks > 0i32)
        {
            let nx: f64 = state.wall_normal_x;
            let nz: f64 = state.wall_normal_z;
            let w_dot_n: f64 = wish_x * nx + wish_z * nz;
            if state.wall_coyote_ticks > 0i32 {
                let raw_cost: f64 = if state.wall_jumps_used == 0i32 {
                    0.0f64
                } else {
                    0.5f64 * stats.wall_jump_cost_multiplier
                };
                let ctx: DashlockActionContext =
                    DashlockApi::fire_action(player, Self::ACT_WALL_JUMP, raw_cost, stats);
                if !ctx.canceled && state.stamina >= ctx.stamina_cost {
                    state.stamina = state.stamina - ctx.stamina_cost;
                    let same_wall: bool = state.wall_jumps_used > 0i32
                        && (nx * state.last_wall_normal_x + nz * state.last_wall_normal_z)
                            > 0.75f64;
                    let facing_into_wall: bool = !has_dir_input || w_dot_n < -0.25f64;
                    let mut up_speed: f64 = Self::WALL_JUMP_BASE_UP
                        - (state.wall_jumps_used as f64) * Self::WALL_JUMP_UP_FATIGUE;
                    if facing_into_wall {
                        // Holding into the wall / neutral boosts vertical height for mantling ledges.
                        up_speed = up_speed + 0.05f64;
                    }
                    if same_wall {
                        up_speed = up_speed - Self::WALL_JUMP_SAME_WALL_PENALTY;
                    }
                    if up_speed < Self::WALL_JUMP_MIN_UP {
                        up_speed = Self::WALL_JUMP_MIN_UP;
                    }
                    state.wall_jumps_used = state.wall_jumps_used + 1i32;
                    state.wall_fatigue_ticks = Self::WALL_FATIGUE_TICKS;
                    state.wall_coyote_ticks = 0i32;
                    state.last_wall_normal_x = nx;
                    state.last_wall_normal_z = nz;
                    state.jump_buffer_ticks = 0i32;
                    state.suppress_vanilla_jump = true;
                    LivingEntity::setJumping(living, false);
                    state.momentum_airborne = true;
                    state.dash_jump_airborne = false;
                    state.down_dashing = false;

                    // Deadlock-style Wall Jump:
                    // 1. Measure wall-parallel momentum (strip into-wall component).
                    let v_dot_n: f64 = vx * nx + vz * nz;
                    let mut par_x: f64 = vx;
                    let mut par_z: f64 = vz;
                    if v_dot_n < 0.0f64 {
                        par_x = vx - v_dot_n * nx;
                        par_z = vz - v_dot_n * nz;
                    }
                    let par_spd: f64 = JMath::sqrt(par_x * par_x + par_z * par_z);

                    // 2. Shape trajectory by directional input:
                    //    - Facing/into wall: crisp rebound along normal with extra vertical lift
                    //    - Pushing away: strong horizontal fling toward wish_dir
                    //    - Parallel: smooth tangent carry along the wall
                    let mut dir_x: f64 = nx;
                    let mut dir_z: f64 = nz;
                    let mut min_launch_spd: f64 = Self::WALL_JUMP_PARALLEL_SPEED;
                    if facing_into_wall {
                        min_launch_spd = 0.30f64;
                    } else if w_dot_n > 0.25f64 {
                        let bx: f64 = wish_x * 0.72f64 + nx * 0.45f64;
                        let bz: f64 = wish_z * 0.72f64 + nz * 0.45f64;
                        let blen: f64 = JMath::sqrt(bx * bx + bz * bz);
                        if blen > 0.0001f64 {
                            dir_x = bx / blen;
                            dir_z = bz / blen;
                        }
                        min_launch_spd = Self::WALL_JUMP_AWAY_SPEED;
                    } else {
                        let mut tw_x: f64 = wish_x;
                        let mut tw_z: f64 = wish_z;
                        if w_dot_n < 0.0f64 {
                            tw_x = wish_x - w_dot_n * nx;
                            tw_z = wish_z - w_dot_n * nz;
                        }
                        let bx: f64 = tw_x * 0.80f64 + nx * 0.38f64;
                        let bz: f64 = tw_z * 0.80f64 + nz * 0.38f64;
                        let blen: f64 = JMath::sqrt(bx * bx + bz * bz);
                        if blen > 0.0001f64 {
                            dir_x = bx / blen;
                            dir_z = bz / blen;
                        }
                    }

                    // 3. Guarantee punchy Deadlock burst speed while preserving high incoming momentum.
                    let mut launch_spd: f64 = par_spd * 0.95f64;
                    if launch_spd < min_launch_spd {
                        launch_spd = min_launch_spd;
                    }
                    if launch_spd > Self::WALL_JUMP_MAX_SPEED {
                        launch_spd = Self::WALL_JUMP_MAX_SPEED;
                    }

                    let out_x: f64 = dir_x * launch_spd;
                    let out_z: f64 = dir_z * launch_spd;
                    Entity::setDeltaMovement_1(ent, out_x, up_speed, out_z);
                    Entity::resetFallDistance(ent);
                    state.fov_boost = 0.13f32;
                    LivingEntity::set_xxa(living, 0.0f32);
                    LivingEntity::set_zza(living, 0.0f32);
                    Player::playSound(player, SoundEvents::BREEZE_DEFLECT(), 0.70f32, 1.35f32);
                    Player::playSound(player, SoundEvents::BRUSH_GRAVEL(), 0.60f32, 1.20f32);
                    DashlockPhysics::spawn_burst_particles(player, dir_x, dir_z, 3i32);
                    DashlockNetworkBridge::send_action(Self::ACT_WALL_JUMP, false);
                    Self::store_prev_inputs(
                        state,
                        dash_down,
                        jump_down,
                        crouch_down,
                        on_ground,
                        py,
                    );
                    return;
                }
            } else if jump_pressed && !DashlockPhysics::is_approaching_wall(player, vx, vz) {
                let max_air_jumps: i32 = 1i32 + stats.extra_air_jumps;
                if state.air_jumps_used < max_air_jumps {
                    let ctx: DashlockActionContext =
                        DashlockApi::fire_action(player, Self::ACT_DOUBLE_JUMP, 1.0f64, stats);
                    if !ctx.canceled && state.stamina >= ctx.stamina_cost {
                        state.stamina = state.stamina - ctx.stamina_cost;
                        state.air_jumps_used = state.air_jumps_used + 1i32;
                        state.jump_buffer_ticks = 0i32;
                        state.suppress_vanilla_jump = true;
                        LivingEntity::setJumping(living, false);
                        state.down_dashing = false;

                        // Preserve high-speed momentum when jumping with travel direction;
                        // allow crisp mid-air pivot when jumping across/against travel direction.
                        let mut next_vx: f64 = vx * 0.90f64;
                        let mut next_vz: f64 = vz * 0.90f64;
                        if has_dir_input {
                            if horiz_speed > 0.25f64 {
                                let align: f64 = (vx * wish_x + vz * wish_z) / horiz_speed;
                                if align > 0.20f64 {
                                    let mut keep_spd: f64 = horiz_speed * 0.94f64;
                                    if keep_spd < 0.30f64 {
                                        keep_spd = 0.30f64;
                                    }
                                    let bx: f64 = (vx / horiz_speed) * 0.82f64 + wish_x * 0.18f64;
                                    let bz: f64 = (vz / horiz_speed) * 0.82f64 + wish_z * 0.18f64;
                                    let blen: f64 = JMath::sqrt(bx * bx + bz * bz);
                                    if blen > 0.0001f64 {
                                        next_vx = (bx / blen) * keep_spd;
                                        next_vz = (bz / blen) * keep_spd;
                                    }
                                } else {
                                    next_vx = vx * 0.55f64 + wish_x * 0.28f64;
                                    next_vz = vz * 0.55f64 + wish_z * 0.28f64;
                                }
                            } else {
                                next_vx = vx * 0.70f64 + wish_x * Self::DOUBLE_JUMP_HORIZ_BOOST;
                                next_vz = vz * 0.70f64 + wish_z * Self::DOUBLE_JUMP_HORIZ_BOOST;
                            }
                        }
                        let res_spd: f64 = JMath::sqrt(next_vx * next_vx + next_vz * next_vz);
                        if res_spd >= 0.26f64 {
                            state.momentum_airborne = true;
                        }
                        Entity::setDeltaMovement_1(
                            ent,
                            next_vx,
                            Self::DOUBLE_JUMP_VERT_SPEED,
                            next_vz,
                        );
                        Entity::resetFallDistance(ent);
                        LivingEntity::set_xxa(living, 0.0f32);
                        LivingEntity::set_zza(living, 0.0f32);
                        Player::playSound(player, SoundEvents::BREEZE_JUMP(), 0.45f32, 1.25f32);
                        DashlockPhysics::spawn_burst_particles(player, wish_x, wish_z, 2i32);
                        DashlockNetworkBridge::send_action(Self::ACT_DOUBLE_JUMP, false);
                        Self::store_prev_inputs(
                            state,
                            dash_down,
                            jump_down,
                            crouch_down,
                            on_ground,
                            py,
                        );
                        return;
                    }
                }
            }
        }

        // 5.5. Subtle toe-clip Ledge Forgiveness: only nudges over the final <= 0.22 blocks of a
        // walkable edge with a 12-tick cooldown so it never pops or levitates up taller walls.
        if !on_ground
            && !in_water
            && forward
            && state.dash_ticks <= 0i32
            && state.mantle_cooldown <= 0i32
            && Entity::horizontalCollision(ent)
            && vy <= 0.12f64
            && vy >= -0.22f64
            && DashlockPhysics::has_ledge_forgiveness(player, wish_x, wish_z)
        {
            let step_spd: f64 = if horiz_speed > 0.20f64 {
                horiz_speed
            } else {
                0.20f64
            };
            let step_vy: f64 = if vy > 0.16f64 { vy } else { 0.16f64 };
            state.mantle_cooldown = 12i32;
            Entity::setDeltaMovement_1(ent, wish_x * step_spd, step_vy, wish_z * step_spd);
        }

        // 6. Slide entry & active Slide / Slide-Hop handling.
        if state.sliding {
            if jump_pressed {
                // Slide-Hop: carry slide velocity into an aerial jump without vanilla jump interference.
                let mut hop_speed: f64 = state.slide_speed;
                if state.slide_ticks < Self::SLIDE_HOP_MIN_TICKS {
                    hop_speed = hop_speed * 0.85f64;
                }
                let ctx: DashlockActionContext =
                    DashlockApi::fire_action(player, Self::ACT_SLIDE_HOP, 0.0f64, stats);
                Self::set_sliding(player, state, false);
                if !ctx.canceled {
                    state.suppress_vanilla_jump = true;
                    state.jump_buffer_ticks = 0i32;
                    LivingEntity::setJumping(living, false);
                    Entity::setDeltaMovement_1(
                        ent,
                        state.slide_dir_x * hop_speed,
                        0.42f64,
                        state.slide_dir_z * hop_speed,
                    );
                    state.momentum_airborne = true;
                    LivingEntity::set_xxa(living, 0.0f32);
                    LivingEntity::set_zza(living, 0.0f32);
                    Player::playSound(player, SoundEvents::BREEZE_JUMP(), 0.45f32, 1.40f32);
                    DashlockNetworkBridge::send_action(Self::ACT_SLIDE_HOP, false);
                } else {
                    DashlockNetworkBridge::send_action(Self::ACT_SLIDE_END, false);
                }
            } else if Entity::isInWater(ent) && !on_ground {
                // Seamless dive from slide straight into sprint-swimming.
                let dive_spd: f64 = state.slide_speed * 0.85f64;
                let dive_x: f64 = state.slide_dir_x;
                let dive_z: f64 = state.slide_dir_z;
                state.slide_air_ticks = 0i32;
                state.dive_swim_ticks = 10i32;
                Self::set_sliding(player, state, false);
                DashlockNetworkBridge::send_action(Self::ACT_SLIDE_END, false);
                Entity::setSprinting(ent, true);
                Entity::setSwimming(ent, true);
                Entity::setDeltaMovement_1(ent, dive_x * dive_spd, -0.14f64, dive_z * dive_spd);
            } else if !crouch_down || state.slide_speed < Self::SLIDE_MIN_CONTINUE_SPEED {
                let exit_speed: f64 = state.slide_speed;
                state.slide_air_ticks = 0i32;
                Self::set_sliding(player, state, false);
                DashlockNetworkBridge::send_action(Self::ACT_SLIDE_END, false);
                // Seamless sprint continuity when standing up out of a fast slide while holding Forward.
                if forward && on_ground && exit_speed >= 0.16f64 {
                    Entity::setSprinting(ent, true);
                }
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
                let low_clear: bool = DashlockPhysics::needs_low_slide_clearance(
                    player,
                    state.slide_dir_x,
                    state.slide_dir_z,
                );
                if low_clear != state.slide_low_clearance {
                    state.slide_low_clearance = low_clear;
                    Entity::refreshDimensions(ent);
                }
                let downhill: bool = DashlockPhysics::is_sliding_downhill(
                    player,
                    state,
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
                // Deadlock free-look slide: lock momentum direction unless actively pressing WASD.
                if has_dir_input {
                    let steer_x: f64 = state.slide_dir_x * 0.95f64 + wish_x * 0.05f64;
                    let steer_z: f64 = state.slide_dir_z * 0.95f64 + wish_z * 0.05f64;
                    let steer_len: f64 = JMath::sqrt(steer_x * steer_x + steer_z * steer_z);
                    if steer_len > 0.0001f64 {
                        state.slide_dir_x = steer_x / steer_len;
                        state.slide_dir_z = steer_z / steer_len;
                    }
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
                && (state.crouch_buffer_ticks > 0i32 || just_landed || state.down_dashing);
            let inherited_speed: f64 = if just_landed && state.last_air_speed * 0.98f64 > horiz_speed
            {
                state.last_air_speed * 0.98f64
            } else {
                horiz_speed
            };
            let fast_enough: bool = inherited_speed >= Self::SLIDE_MIN_ENTRY_SPEED
                || state.down_dashing;
            if want_slide && fast_enough {
                let mut dir_x: f64 = wish_x;
                let mut dir_z: f64 = wish_z;
                if horiz_speed > 0.05f64 {
                    dir_x = vx / horiz_speed;
                    dir_z = vz / horiz_speed;
                }
                let min_entry: f64 = if state.down_dashing { 0.44f64 } else { 0.29f64 };
                let base_entry: f64 = if inherited_speed > min_entry {
                    inherited_speed
                } else {
                    min_entry
                };
                let entry_speed: f64 = base_entry * stats.slide_speed_multiplier;
                let decay_ticks: i32 = if just_landed || state.down_dashing {
                    Self::SLIDE_DECAY_AIR_TICKS + stats.slide_decay_bonus_ticks
                } else {
                    Self::SLIDE_DECAY_GROUND_TICKS + stats.slide_decay_bonus_ticks
                };
                state.down_dashing = false;
                state.just_mantled = false;
                state.dash_post_ticks = 0i32;
                state.last_air_speed = 0.0f64;
                Self::enter_slide(player, state, stats, dir_x, dir_z, entry_speed, decay_ticks);
            } else if just_landed {
                state.down_dashing = false;
                state.just_mantled = false;
                state.last_air_speed = 0.0f64;
            }
        }

        // Suppress vanilla LivingEntity#travel WASD moveRelative interference during Dash, Slide,
        // and momentum airborne states so Source 2 physics runs with zero fighting/jitter.
        if state.dash_ticks > 0i32 || state.sliding || (!on_ground && state.momentum_airborne) {
            LivingEntity::set_xxa(living, 0.0f32);
            LivingEntity::set_zza(living, 0.0f32);
        }

        Self::store_prev_inputs(state, dash_down, jump_down, crouch_down, on_ground, py);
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
        Player::playSound(player, SoundEvents::BREEZE_SLIDE(), 0.50f32, 1.15f32);
        Player::playSound(player, SoundEvents::BRUSH_SAND(), 0.45f32, 1.25f32);
        DashlockNetworkBridge::send_action(Self::ACT_SLIDE_START, true);
    }

    pub fn store_prev_inputs(
        state: PlayerMovementState,
        dash_down: bool,
        jump_down: bool,
        crouch_down: bool,
        on_ground: bool,
        py: f64,
    ) {
        state.prev_dash_down = dash_down;
        state.prev_jump_down = jump_down;
        state.prev_crouch_down = crouch_down;
        state.prev_on_ground = on_ground;
        state.prev_py = py;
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
            state.wall_jumps_used = 0i32;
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
                || action == Self::ACT_SLIDE_HOP
                || action == Self::ACT_WALL_JUMP
                || action == Self::ACT_DOWN_DASH
                || action == Self::ACT_MANTLE
            {
                state.momentum_airborne = true;
                let ent: Entity = player.cast::<Entity>();
                Entity::resetFallDistance(ent);
            }
        }

        if action == Self::ACT_SLIDE_START && sliding {
            Self::set_sliding(player, state, true);
        } else if !sliding {
            Self::set_sliding(player, state, false);
        }
    }

    /// Executes Source 2 / Deadlock post-travel physics right after `LivingEntity#travel`:
    /// - Zero-gravity Air Dash & frictionless Ground Dash / Slide
    /// - Smooth post-dash ground glide (0.84 vs vanilla 0.546)
    /// - Deadlock low-gravity airborne arc (-0.056 rising/apex, -0.068 falling)
    /// - Source 2 Wall-Clip / Surf (preserves surviving tangent speed on corner grazes)
    /// - Authentic Source 2 `CGameMovement::AirAccelerate` vector projection for silky
    ///   air-strafing AND crisp reverse air-braking on both momentum and standard jumps.
    pub fn apply_momentum_after_travel(player: Player, pre_vx: f64, pre_vz: f64) {
        let ent: Entity = player.cast::<Entity>();
        if !Level::isClientSide(Entity::level(ent)) {
            return;
        }
        let state: PlayerMovementState = DashlockApi::get_player_state(player);
        if DashlockPhysics::is_movement_blocked(player, state.cached_stats) {
            return;
        }
        let on_ground: bool = Entity::onGround(ent);
        let cur: Vec3 = Entity::getDeltaMovement(ent);
        let cur_x: f64 = Vec3::x(cur);
        let cur_y: f64 = Vec3::y(cur);
        let cur_z: f64 = Vec3::z(cur);

        // 1. Active Air Dash: neutralize vanilla -0.08 gravity and air drag for a crisp horizontal cut.
        if state.dash_ticks > 0i32 && state.dash_is_air && !on_ground {
            if !Entity::horizontalCollision(ent) {
                Entity::setDeltaMovement_1(ent, pre_vx, 0.0f64, pre_vz);
            }
            return;
        }

        // 2. Active Ground Dash: prevent vanilla 0.546 ground friction from crushing dash velocity between ticks.
        if state.dash_ticks > 0i32 && !state.dash_is_air && on_ground {
            if !Entity::horizontalCollision(ent) {
                Entity::setDeltaMovement_1(ent, pre_vx, cur_y, pre_vz);
            }
            return;
        }

        // 3. Active Slide on Ground: keep slide velocity governed by our two-stage decay, not vanilla friction.
        if state.sliding && on_ground {
            if !Entity::horizontalCollision(ent) {
                Entity::setDeltaMovement_1(
                    ent,
                    state.slide_dir_x * state.slide_speed,
                    cur_y,
                    state.slide_dir_z * state.slide_speed,
                );
            }
            return;
        }

        // 4. Brief Post-Dash Ground Glide: only while holding a movement key so releasing WASD stops crisply.
        if state.dash_post_ticks > 0i32 && on_ground && !state.sliding && state.has_air_wish {
            let pre_spd: f64 = JMath::sqrt(pre_vx * pre_vx + pre_vz * pre_vz);
            if !Entity::horizontalCollision(ent) && pre_spd > 0.24f64 {
                Entity::setDeltaMovement_1(ent, pre_vx * 0.72f64, cur_y, pre_vz * 0.72f64);
            }
            return;
        }

        // Never touch normal walking, stepping down stairs, or plain vanilla jumps!
        if on_ground || !state.momentum_airborne || state.dash_ticks > 0i32 || Entity::isInWater(ent)
        {
            return;
        }

        let mut vx: f64 = cur_x;
        let mut vy: f64 = cur_y;
        let mut vz: f64 = cur_z;
        let pre_spd: f64 = JMath::sqrt(pre_vx * pre_vx + pre_vz * pre_vz);
        let cur_spd: f64 = JMath::sqrt(cur_x * cur_x + cur_z * cur_z);

        // 5. Momentum Airborne (Dash-Jump, Air-Dash exit, Wall-Jump, Slide-Hop, Double-Jump):
        // Source 2 Wall-Clip / Surf: only cancel momentum on a true head-on slam
        // (speed dropped >65% or below 0.18). Shallow corner/wall grazes preserve
        // the surviving tangent velocity cleanly!
        if pre_spd < 0.20f64 || cur_spd < 0.18f64 || cur_spd < pre_spd * 0.35f64 {
            state.momentum_airborne = false;
            state.dash_jump_airborne = false;
            return;
        }

        // Mild Deadlock gravity softening (-0.064 rising/apex, -0.072 falling)
        // for smooth hang-time without moon-gravity floatiness.
        if !state.down_dashing {
            if vy > -0.18f64 {
                vy = vy + 0.016f64;
            } else {
                vy = vy + 0.008f64;
            }
        }

        // Counteract vanilla 0.91 air drag to Deadlock's 0.978 (Dash-Jump) / 0.962 (other).
        // On a wall graze, preserve the surviving clipped speed instead of inflating into the wall.
        if !Entity::horizontalCollision(ent) && cur_spd > 0.01f64 {
            let retention: f64 = if state.dash_jump_airborne {
                0.978f64
            } else {
                0.962f64
            };
            let target_spd: f64 = pre_spd * retention;
            if cur_spd < target_spd {
                let mut scale: f64 = target_spd / cur_spd;
                if scale > 1.10f64 {
                    scale = 1.10f64;
                }
                vx = cur_x * scale;
                vz = cur_z * scale;
            }
        }

        // 6. Controlled Source 2 `AirAccelerate(wishdir, wishspeed, accel)` ONLY during
        //    momentum airborne states (Dash-Jump, Wall-Jump, Air-Dash, Slide-Hop, Double-Jump).
        if state.has_air_wish {
            let speed_before_strafe: f64 = JMath::sqrt(vx * vx + vz * vz);
            let wish_spd: f64 = 0.14f64;
            let air_accel: f64 = 8.0f64;
            let current_spd: f64 = vx * state.air_wish_x + vz * state.air_wish_z;
            let add_spd: f64 = wish_spd - current_spd;
            if add_spd > 0.0f64 {
                // dt = 0.05s (20 TPS)
                let mut accel_spd: f64 = air_accel * 0.05f64 * wish_spd;
                if accel_spd > add_spd {
                    accel_spd = add_spd;
                }
                vx = vx + accel_spd * state.air_wish_x;
                vz = vz + accel_spd * state.air_wish_z;
                // Cap strafe-induced speed gain so bhopping stays grounded and controllable.
                let mut max_strafe_spd: f64 = speed_before_strafe + 0.008f64;
                if max_strafe_spd < 0.30f64 {
                    max_strafe_spd = 0.30f64;
                }
                if max_strafe_spd > 0.64f64 {
                    max_strafe_spd = 0.64f64;
                }
                let after_spd: f64 = JMath::sqrt(vx * vx + vz * vz);
                if after_spd > max_strafe_spd && after_spd > 0.0001f64 {
                    let clamp_scale: f64 = max_strafe_spd / after_spd;
                    vx = vx * clamp_scale;
                    vz = vz * clamp_scale;
                }
            }
        }

        Entity::setDeltaMovement_1(ent, vx, vy, vz);
    }
}
