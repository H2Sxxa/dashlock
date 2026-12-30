# Dashlock

[English](README.md) | [简体中文](README.zh.md)

**Deadlock-inspired movement engine & lightweight trinket modifier API for Minecraft 26.4 (Fabric & NeoForge universal JAR).**

Written in Rust and compiled with [Mocha](https://github.com/H2Sxxa/mocha) into **100% pure JVM bytecode** — zero native libraries (`.dll`/`.so`/`.dylib`), zero JNI/FFM, single universal JAR across Windows, Linux, and macOS.

---

## Movement Mechanics

| Mechanic | Input | Cost | Details |
| :--- | :--- | :--- | :--- |
| **Stamina** | Passive | — | 3 base pips, 4.5s recharge per pip; displayed as a minimalist vertical bar next to the crosshair |
| **Ground / Air Dash** | `Left Alt` (rebindable) | 1.0 | Smooth ease-out directional burst; 4-tick ground coyote time; 1 Air Dash per airborne sequence |
| **Dash-Jump** | `Jump` during cyan flash | 1.0 (+1.0 Dash) | Press Jump during the 0.20s–0.55s cyan flash window (with 3-tick input buffer) for a long low-drag leap |
| **Slide & Slide-Hop** | `Shift` while moving fast / landing | 0 | Compresses hitbox to `0.6 × 0.85` (fits through 1-block gaps), disables sneak edge-clip while sliding, two-stage Slide Decay (1.0s dash-slide / 0.75s air-slide / 0.6s ground-slide), downhill acceleration on stairs/slabs/steps, and 5-tick ledge grace |
| **Mantle** | `Forward` / `Jump` near 1–2 block ledges | 0 | Smoothly climbs 1–2 block obstacles; hold `Shift` on landing for seamless **Mantle-Slide** |
| **Wall Jump** | `Jump` near ≥2-block tall walls | 0 first, 0.5 after | 4-tick wall coyote time, vertical fatigue on chained jumps, brief 25% stamina regen penalty |
| **Double Jump** | `Jump` mid-air | 1.0 | 1 mid-air jump per airborne sequence (first ground jump is always free) |
| **Down Dash** | `Dash + Shift` mid-air | 0.5 | Fast-fall straight into an Air-Slide on landing |

Multiplayer ready: sends a lightweight `dashlock:action` C2S payload so the server validates stamina, syncs the compressed sliding hitbox, and grants anti-rubberband grace.

---

## Third-Party Trinket / Mod API

Dashlock intentionally ships **no items, trinkets, or opinionated gameplay content**. Other mods (Curios, Accessories, Trinkets, armor, status effects, skill trees) integrate cleanly via `io.github.h2sxxa.dashlock.api`:

### 1. Modify Movement Stats (`MovementModifierProvider`)

```java
import io.github.h2sxxa.dashlock.api.DashlockApi;
import io.github.h2sxxa.dashlock.api.DashlockStats;
import io.github.h2sxxa.dashlock.api.MovementModifierProvider;
import net.minecraft.world.entity.player.Player;

DashlockApi.registerModifierProvider(new MovementModifierProvider() {
    @Override
    public void applyModifiers(Player player, DashlockStats stats) {
        if (MyTrinkets.hasExtraStaminaRing(player)) {
            stats.addMaxStamina(1.0);
            stats.multiplyStaminaRegen(1.16);
        }
        if (MyTrinkets.hasStaminaMasteryCharm(player)) {
            stats.addExtraAirDashes(1);
            stats.addExtraAirJumps(1);
            stats.multiplyDashStrength(1.25);
        }
    }
});
```

Available `DashlockStats` modifiers:
- `addMaxStamina(double)` / `multiplyStaminaRegen(double)`
- `multiplyDashStrength(double)` / `multiplyDashJump(double)`
- `addExtraAirDashes(int)` / `addExtraAirJumps(int)`
- `multiplySlideSpeed(double)` / `addSlideDecayBonusTicks(int)`
- `multiplyWallJumpCost(double)`
- `setMovementEnabled(boolean)`

### 2. Listen To or Cancel Actions (`MovementActionListener`)

```java
import io.github.h2sxxa.dashlock.api.DashlockActionContext;
import io.github.h2sxxa.dashlock.api.DashlockApi;
import io.github.h2sxxa.dashlock.api.MovementActionListener;
import net.minecraft.world.entity.player.Player;

DashlockApi.registerActionListener(new MovementActionListener() {
    @Override
    public void onAction(Player player, DashlockActionContext ctx) {
        if (ctx.isDashJump() && MyTrinkets.hasFeatherCharm(player)) {
            ctx.setStaminaCost(0.5);
        }
    }
});
```

### 3. Query Player State (`PlayerMovementState`)

```java
var state = DashlockApi.getPlayerState(player);
boolean sliding = state.isSliding();
boolean dashing = state.isDashing();
boolean blueWindow = state.isInDashJumpWindow();
double stamina = state.getStamina();
```

---

## Building from Source

Clone `mocha` as a sibling directory alongside `dashlock`:

```bash
git clone https://github.com/H2Sxxa/mocha.git
git clone https://github.com/H2Sxxa/dashlock.git

# Build the mocha CLI
cd mocha && cargo build --release -p mocha-cli && cd ..

# Check and pack the pure-JVM universal JAR
cd dashlock
cargo check -p dashlock
../mocha/target/release/mocha pack dashlock --release -o target/dashlock-26.4-universal.jar
```

---

## License

Licensed under the [MIT License](LICENSE).
