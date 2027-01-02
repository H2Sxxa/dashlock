//! Client-only Dashlock keybinding and Deadlock-style crosshair stamina HUD
//! (100% pure JVM bytecode).

use mc_26_4_sys::com::mojang::blaze3d::platform::InputConstants;
use mc_26_4_sys::net::minecraft::client::gui::GuiGraphicsExtractor;
use mc_26_4_sys::net::minecraft::client::player::LocalPlayer;
use mc_26_4_sys::net::minecraft::client::{KeyMapping, KeyMapping_Category, Minecraft};
use mc_26_4_sys::net::minecraft::world::entity::player::Player;
use mocha_jvm::{Array, JvmObject, JvmStatic, mocha_class, mocha_class_impl};

use crate::api::{DashlockApi, PlayerMovementState};
use crate::bindings::TypedHandleExt;
use crate::bindings::jdk::{JReflectArray, JSystem};

/// Holds the Dash `KeyMapping` (default: Left Alt via `InputConstants.KEY_LALT` SDL scancode)
/// and idempotently registers it into vanilla `Options.keyMappings` so both Fabric and NeoForge
/// share identical keybind persistence and Controls menu support.
#[mocha_class("io/github/h2sxxa/dashlock/client/DashlockKeybinds")]
pub struct DashlockKeybinds;

#[mocha_class_impl]
impl DashlockKeybinds {
    pub const DASH_KEY: JvmStatic<KeyMapping> = JvmStatic::new();
    pub const INIT: JvmStatic<bool> = JvmStatic::new();

    pub fn get_dash_key() -> KeyMapping {
        if !Self::INIT.get() {
            let cat: KeyMapping_Category = KeyMapping_Category::MOVEMENT();
            let default_key: i32 = InputConstants::KEY_LALT();
            let km: KeyMapping = KeyMapping::new("key.dashlock.dash", default_key, cat);
            Self::DASH_KEY.set(km);
            Self::INIT.set(true);
        }
        Self::DASH_KEY.get()
    }

    /// Appends the Dash keybind to `existing` if not already present.
    pub fn append_if_missing(existing: Array<KeyMapping>) -> Array<KeyMapping> {
        let dash: KeyMapping = Self::get_dash_key();
        let dash_obj: JvmObject = dash.cast::<JvmObject>();
        let existing_obj: JvmObject = existing.cast::<JvmObject>();
        let len: i32 = JReflectArray::get_length(existing_obj);
        let mut idx: i32 = 0i32;
        while idx < len {
            let cur_obj: JvmObject = JReflectArray::get(existing_obj, idx);
            if cur_obj == dash_obj {
                return existing;
            }
            idx = idx + 1i32;
        }
        let expanded: Array<KeyMapping> = Array::<KeyMapping>::new(len + 1i32);
        let expanded_obj: JvmObject = expanded.cast::<JvmObject>();
        JSystem::arraycopy(existing_obj, 0i32, expanded_obj, 0i32, len);
        JReflectArray::set(expanded_obj, len, dash_obj);
        expanded
    }
}

/// Minimalist Deadlock-style stamina pip HUD drawn immediately to the right of the crosshair:
/// - Full pips: crisp white
/// - Recharging pip: amber/yellow bottom-to-top fill
/// - Dash-Jump timing window: bright cyan flash on the active pip
/// - Sliding: subtle cyan accent strip
#[mocha_class("io/github/h2sxxa/dashlock/client/DashlockHud")]
pub struct DashlockHud;

#[mocha_class_impl]
impl DashlockHud {
    pub fn render_stamina_hud(gui: GuiGraphicsExtractor) {
        let mc: Minecraft = Minecraft::getInstance();
        if mc.cast::<JvmObject>() == JvmObject::null() {
            return;
        }
        let local_player: LocalPlayer = Minecraft::player(mc);
        if local_player.cast::<JvmObject>() == JvmObject::null() {
            return;
        }
        let player: Player = local_player.cast::<Player>();
        if Player::isSpectator(player) {
            return;
        }

        let state: PlayerMovementState = DashlockApi::get_player_state(player);
        let max_stamina: f64 = state.max_stamina;
        if max_stamina <= 0.0f64 {
            return;
        }

        let stamina: f64 = state.stamina;
        let can_dash_jump: bool = state.is_in_dash_jump_window() && stamina >= 1.0f64;
        let sliding: bool = state.sliding;
        let wall_fatigued: bool = state.wall_fatigue_ticks > 0i32;

        // Hide when completely full and idle to keep the crosshair uncluttered.
        if stamina >= max_stamina - 0.001f64
            && !can_dash_jump
            && !sliding
            && state.dash_ticks <= 0i32
        {
            return;
        }

        let mut total_bars: i32 = max_stamina as i32;
        if (total_bars as f64) < max_stamina {
            total_bars = total_bars + 1i32;
        }
        if total_bars > 8i32 {
            total_bars = 8i32;
        }

        // Index of the top-most full pip that will be consumed by Dash-Jump.
        let top_full_idx: i32 = (stamina as i32) - 1i32;

        let cx: i32 = GuiGraphicsExtractor::guiWidth(gui) / 2i32;
        let cy: i32 = GuiGraphicsExtractor::guiHeight(gui) / 2i32;

        let bar_w: i32 = 4i32;
        let bar_h: i32 = 9i32;
        let gap: i32 = 2i32;
        let total_h: i32 = total_bars * bar_h + (total_bars - 1i32) * gap;
        let x0: i32 = cx + 12i32;
        let start_y: i32 = cy - (total_h / 2i32);

        // Colors (ARGB as signed i32).
        let col_bg: i32 = -1728053248i32; // 0x99000000
        let col_full: i32 = -201326593i32; // 0xF3FFFFFF
        let col_regen: i32 = -201342912i32; // 0xF3FFC040 (warm amber)
        let col_fatigue: i32 = -203395024i32; // 0xF3E07030 (dimmed orange during wall-jump regen penalty)
        let col_blue_flash: i32 = -16719105i32; // 0xFF00E2FF (Deadlock Dash-Jump cyan)

        let mut i: i32 = 0i32;
        while i < total_bars {
            // Draw bottom-to-top like Deadlock's stacked stamina pips.
            let slot_from_top: i32 = (total_bars - 1i32) - i;
            let y0: i32 = start_y + slot_from_top * (bar_h + gap);
            let y1: i32 = y0 + bar_h;

            // Dark translucent backing frame.
            GuiGraphicsExtractor::fill(gui, x0 - 1i32, y0 - 1i32, x0 + bar_w + 1i32, y1 + 1i32, col_bg);

            let bar_start: f64 = i as f64;
            let mut fill_frac: f64 = stamina - bar_start;
            if fill_frac < 0.0f64 {
                fill_frac = 0.0f64;
            }
            if fill_frac > 1.0f64 {
                fill_frac = 1.0f64;
            }

            if can_dash_jump && i == top_full_idx {
                // Bright cyan flash on the exact pip that Dash-Jump will consume!
                GuiGraphicsExtractor::fill(
                    gui,
                    x0 - 1i32,
                    y0 - 1i32,
                    x0 + bar_w + 1i32,
                    y1 + 1i32,
                    col_blue_flash,
                );
            } else if fill_frac >= 0.999f64 {
                GuiGraphicsExtractor::fill(gui, x0, y0, x0 + bar_w, y1, col_full);
            } else if fill_frac > 0.01f64 {
                let mut filled_h: i32 = ((bar_h as f64) * fill_frac) as i32;
                if filled_h < 1i32 {
                    filled_h = 1i32;
                }
                let regen_col: i32 = if wall_fatigued { col_fatigue } else { col_regen };
                GuiGraphicsExtractor::fill(gui, x0, y1 - filled_h, x0 + bar_w, y1, regen_col);
            }

            i = i + 1i32;
        }

        // Thin cyan accent bar alongside pips while actively sliding.
        if sliding {
            GuiGraphicsExtractor::fill(
                gui,
                x0 + bar_w + 3i32,
                start_y,
                x0 + bar_w + 5i32,
                start_y + total_h,
                col_blue_flash,
            );
        }
    }
}
