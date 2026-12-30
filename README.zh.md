# Dashlock

[English](README.md) | 简体中文

**面向 Minecraft 26.4 的 Deadlock 风格移动引擎与轻量饰品修饰器 API（Fabric + NeoForge 通用单 JAR）。**

使用 Rust 与 [Mocha](https://github.com/H2Sxxa/mocha) 编译为 **100% 纯 JVM 字节码**——零原生库（`.dll`/`.so`/`.dylib`）、零 JNI/FFM，单个通用 JAR 跨 Windows / Linux / macOS 与双加载器开箱即用。

---

## 核心移动机制

| 动作 | 默认按键 | 耐力消耗 | 说明 |
| :--- | :--- | :--- | :--- |
| **耐力条（Stamina）** | 被动 | — | 默认 3 格、4.5 秒/格自动恢复；极简 HUD 渲染在准星右侧 |
| **地面 / 空中冲刺（Dash）** | `Left Alt`（可改键） | 1.0 | 缓出衰减曲线的方向爆发位移；支持 4 ticks 地面土狼时间；每次滞空 1 次空中冲刺 |
| **冲刺跳（Dash-Jump）** | 蓝闪期间按 `空格` | 1.0（+1.0 冲刺） | 地面冲刺后 0.20s–0.55s 耐力条青蓝闪烁时按跳跃（含 3 ticks 输入缓冲），触发超远低阻飞跃 |
| **滑铲 & 滑铲跳（Slide）** | 高速移动/落地按 `Shift` | 0 | 碰撞箱压低至 `0.6 × 0.85`（可钻 1 格缝隙），滑铲/冲刺期间自动关闭原版边缘防摔落；两段式衰减（冲刺滑铲 1.0s / 落地滑铲 0.75s / 平地 0.6s），支持楼梯/半砖/山坡下坡加速与 5 ticks 出边宽容 |
| **攀爬翻越（Mantle）** | 贴近 1–2 格障碍物按 `W` / `空格` | 0 | 丝滑翻上 1–2 格高台或屋檐；落地瞬间按住 `Shift` 无缝接 **Mantle-Slide** |
| **蹬墙跳（Wall Jump）** | 空中贴 ≥2 格高墙按 `空格` | 首次 0，后续 0.5 | 4 ticks 离墙土狼时间，连蹬带垂直疲劳与短暂 25% 耐力恢复衰减 |
| **二段跳（Double Jump）** | 滞空按 `空格` | 1.0 | 每次滞空 1 次（第一段普通起跳 0 消耗） |
| **空中速降（Down Dash）** | 空中 `冲刺 + Shift` | 0.5 | 快速下砸，落地自动无缝接 Air-Slide |

支持联机：客户端通过轻量 `dashlock:action` C2S 包同步至服务端，自动校验耐力、同步滑铲碰撞箱并在动作宽限期内防拉回/防误踢。

---

## 第三方饰品 / 模组 API

Dashlock 保持纯粹，不内置具体物品或饰品；其他饰品模组（Curios / Accessories / Trinkets）、装备或技能模组可通过 `io.github.h2sxxa.dashlock.api` 直接扩展：

```java
import io.github.h2sxxa.dashlock.api.*;
import net.minecraft.world.entity.player.Player;

// 1. 按佩戴饰品动态修改移动性能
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

// 2. 监听、调整耐力消耗或取消动作
DashlockApi.registerActionListener(new MovementActionListener() {
    @Override
    public void onAction(Player player, DashlockActionContext ctx) {
        if (ctx.isDashJump() && MyTrinkets.hasFeatherCharm(player)) {
            ctx.setStaminaCost(0.5);
        }
    }
});
```

---

## 从源码构建

将 `mocha` 克隆为 `dashlock` 的同级目录：

```bash
git clone https://github.com/H2Sxxa/mocha.git
git clone https://github.com/H2Sxxa/dashlock.git

cd mocha && cargo build --release -p mocha-cli && cd ..

cd dashlock
cargo check -p dashlock
../mocha/target/release/mocha pack dashlock --release -o target/dashlock-26.4-universal.jar
```

---

## 开源协议

基于 [MIT License](LICENSE) 开源。
