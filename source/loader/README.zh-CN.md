<div align="center">

<img alt="VISE — VI Script Extender" src="docs/assets/banner.jpg" width="100%">

<br/>

[![最新版本](https://img.shields.io/github/v/release/letilav0/VISE?style=flat-square&label=Download&color=ec4899)](https://github.com/letilav0/VISE/releases/latest)
[![Fluxer 社区](https://img.shields.io/badge/Fluxer-Join%20Community-5865F2?style=flat-square)](https://fluxer.gg/qVj9nZUv)
[![Windows + Linux CI](https://img.shields.io/github/actions/workflow/status/letilav0/VISE/offline-smoke.yml?branch=main&style=flat-square&label=CI&logo=githubactions&logoColor=white)](https://github.com/letilav0/VISE/actions/workflows/offline-smoke.yml)
[![Native 数据库](https://img.shields.io/badge/1.0.2.1%20Natives-6%2C829%2F6%2C829%20Verified-f59e0b?style=flat-square)](https://letilav0.github.io/VISE/)
[![C ABI](https://img.shields.io/badge/C%2FC%2B%2B%20SDK-ABI%201.7-06b6d4?style=flat-square)](docs/abi.md)
[![平台支持](https://img.shields.io/badge/Windows%20%7C%20Linux-45%2B%20Runners%20%C2%B7%208%20Launchers-6366f1?style=flat-square)](#安装30-秒)
[![许可证](https://img.shields.io/github/license/letilav0/VISE?style=flat-square&color=10b981)](LICENSE)

<br/>

[English](README.md) | [Русский](README.ru.md) | [Türkçe](README.tr.md) | [한국어](README.ko.md) | **简体中文**

<br/>

[安装](#安装30-秒) &nbsp;&middot;&nbsp;
[菜单预览](#vise-菜单预览) &nbsp;&middot;&nbsp;
[按键操作](#按键操作) &nbsp;&middot;&nbsp;
[安装 Mod](#安装-mod) &nbsp;&middot;&nbsp;
[编写 Mod](#编写-mod) &nbsp;&middot;&nbsp;
[Fluxer 社区](https://fluxer.gg/qVj9nZUv) &nbsp;&middot;&nbsp;
[Native 数据库](https://letilav0.github.io/VISE/) &nbsp;&middot;&nbsp;
[更新日志](CHANGELOG.md) &nbsp;&middot;&nbsp;
[技术概览](#技术概览)

</div>

---

**VISE**（*VI Script Extender*）是一款面向离线单人模式 GTA VI（`1.0.2.1`）的开源 Mod 加载器、脚本框架（支持**热重载的 Luau** + **C++ `.asi`/`.so`**，兼容 **ViceHook 与 ScriptHook-VI Mod**）以及内置菜单（`vise-menu.asi`）。

它可以在 **VODKA**、**LarpCity**、**CNF-Larp**、**DILIH**、**Jaxe**、**Sousa**、**LARPSLOP**、**ReVIctory**、**Vesper**、**VIctory** 以及 **Linux（`PengVIn` / `xmem`）** 上开箱即用，同时支持 **VODKA Launcher** 和 **AmericasLauncher** 版本。无需修改游戏 exe 文件，无额外依赖，直接拖放文件即可。欢迎加入官方 [**VISE Fluxer 社区**](https://fluxer.gg/qVj9nZUv)，获取 Mod 发布、故障排查和脚本开发讨论支持。

---

## 安装（30 秒）

### Windows

安装器可识别 Aura、VODKA 和 VODKA RDNA、Tequila、LarpCity、CNF-Larp、Larp-AMD、DILIH、Jaxe、Sousa、MiniXS、LARPSLOP、GIMZZY、ReVIctory、Vesper、VIctory、Foxhound、Darner、OceanDrive、Anachronic，以及 DarlingLucia、JustCity、Clancy、Kestrel-Next、Project ReVIve 等较新的分支版本。

- **正在使用 VODKA `0.7.0+` 或 Ignition `1.3.11`？** VODKA 自带 **Mods → VISE** 管理标签页，Ignition 的 **Mods** 标签页可以一键自动安装和更新 VISE。
- **手动安装 / 一键安装器：**
  1. 前往 [**Releases**](https://github.com/letilav0/VISE/releases/latest) 下载 **`VISE-Runner-Bundle-*-windows-x64.zip`**（包含 VISE Core + 内置 **VISE 菜单** + **PC 鼠标键盘支持（`vise-mnk.asi`）** + **运行时 VFS（`vise-vfs.asi`）** + **运行时贴图（`vise-textures.asi`）** + **Luau 脚本加载器** + **ViceHook/ScriptHook-VI 兼容层** + **`Install-VISE.cmd`**）。
  2. **解压整个 ZIP 并双击 `Install-VISE.cmd`。** 安装器会备份已存在的 `xinput1_4.dll`，并保留你的 `vise.ini`、插件设置和自定义 Mod。你也可以使用 `Install-VISE.cmd /install "<dir>"` 和 `/uninstall "<dir>"`，或手动把文件复制到运行器可执行文件旁边。

自动检测支持 VODKA Launcher、Tequila Launcher、AmericasLauncher、Ignition、XSEmu、VILauncher、ViceLauncher、MiniXS Launcher 和 LARP Launcher。如果带标记的 `bin\` 文件夹或 AmericasLauncher 构建目录下只有一个符合条件的可执行文件，也能识别改过重命名的运行器。如果所选文件夹只包含原始的 GTA VI 游戏数据，请改选存放运行器程序的文件夹。

| 运行器（Runner） | 文件放置位置 |
| :--- | :--- |
| **VODKA / VODKA Launcher** | 包含 `vodka.exe` 的文件夹（*由 `Install-VISE.cmd` 自动检测*） |
| **Tequila / Tequila Launcher** | 包含 `tequila.exe` 的文件夹，与 `tequila-launcher.exe` 同级（*由 `Install-VISE.cmd` 自动检测，不要放进 `native\` 文件夹*） |
| **Aura** | v1.1.0 的 `AURA\engine\` 目录，与 `aura.exe` 同级 |
| **LarpCity / CNF-Larp / Larp** | `Larp\bin\`（*与 `larp.exe` 同一文件夹*） |
| **DILIH / Jaxe / Sousa / MiniXS** | 包含运行器可执行文件的文件夹，例如整合包的 `bin\` 目录 |
| **AmericasLauncher** | `%LOCALAPPDATA%\AmericasLauncher\sources\<runner>\` 下或配置的自定义运行器目录中，放在已安装或已构建的运行器旁边 |
| **LARPSLOP** | `LARPSLOP\`（*与 `larp.exe` 同一文件夹*） |
| **ReVIctory / VIctory** | 包含 `revictory.exe` 或 `victory.exe` 的文件夹 |
| **Vesper** | `vesper\`（*与 `vesper.exe` 同一文件夹*） |
| **Coroq（`v1.5.1+`）/ Kelvaroq** | 脚本钩子模式（*忽略 `xinput1_4.dll`*）：把 `VISE-Kelvaroq-*-windows-x64.zip` 解压到独立文件夹，然后通过 Coroq **Mods → Add a mod...** 添加 `vise_kelvaroq_hook.dll`（`coroq_on_title_mapped`），或通过 Kelvaroq **Mods → Add a script hook.** 添加（详见 [docs/kelvaroq.md](docs/kelvaroq.md)） |
| **Linux（`PengVIn` / `xmem` / Linux Vesper）** | 运行 `./Install-VISE.sh`（*适用于 PengVIn Proton `run.sh` 或原生 `LD_PRELOAD`，见下文*） |

   此时你的运行器文件夹里应该已经有 `xinput1_4.dll`、`vise_core.dll`、`vise.ini`、`profiles/`、`plugins/` 和 `scripts/`，并与运行器的 `.exe` 放在一起。
3. **正常启动游戏。** 如果安装了内置菜单，等着色器编译完成后，按 **`Insert`** 打开 VISE 菜单（*全新安装默认使用 `Insert`*，*升级安装保留原来的 **`F4`** 键*）。

在 [VODKA 0.7.0](https://github.com/skuza-oss/vodka/blob/v0.7.0/README.md#mods) 上，安装完成后打开 **Mods → VISE** 即可管理 VISE 加载器、插件和 Luau 脚本。启动器的 **Native mods** 开关控制的是另一套独立的 `mods/` 加载器。

`Install-VISE.cmd` 带有可用上下方向键操作的交互式菜单选择器（可选 **VISE Menu**、**Kerosene + VISE Menu**、**Kerosene only**（从发布包内置的固定版本 `optional/kerosene.zip` 离线安装）或 **None**。传入 `--no-trainer` 可在非交互模式下跳过菜单安装），并会写入 `ViceHook.ini`（`reload_key=145`，即 Scroll Lock 键），让 Kerosene（`F4`）和 VISE 菜单（`Insert`）互不冲突。新生成的 `vise.ini` 会在 `[luau]` 下启用 `enable_overlay = true`、`game_tick = frame` 和 `max_scripts = 64`。

**加载器冲突。** 请把 VISE 的 `xinput1_4.dll` 放在运行器可执行文件旁边。其他 Mod 加载器的 `xinput1_4.dll` 会把它覆盖掉。普通 `.asi` Mod 请放进运行器的 `plugins/` 目录，`.luau` 脚本放进 `scripts/`。

**发布包文件说明。** 在 Windows 或 Wine/Proton 下游玩，请使用 `VISE-Runner-Bundle-<version>-windows-x64.zip`。使用 **Kelvaroq 与 Coroq** 的脚本钩子安装方式时，请用 `VISE-Kelvaroq-<version>-windows-x64.zip`（同时导出 `kelvaroq_on_title_mapped` 和 `coroq_on_title_mapped`）。原生 Linux 运行器请用 `VISE-Linux-Runner-Bundle-<version>-linux-x64.tar.gz`。`VISE-Offline-Luau-<version>-windows-x64.zip` 包含用于 Mod 开发和测试的 SDK 与离线测试宿主程序。

> **验证是否成功：** 正常启动过一次游戏后，运行器 `.exe` 旁边会出现一个 `vise.log` 文件。日志中应能看到 `matched target image: build='1.0.2.1'`，如果安装了内置菜单，还会看到 `loaded plugin 'vise-menu.asi'`。

### Linux（`PengVIn` / `xmem` / Linux Vesper）

1. 从 [**Releases**](https://github.com/letilav0/VISE/releases/latest) 解压 **`VISE-Runner-Bundle-*-windows-x64.zip`**（适用于 **PengVIn** Proton/Wine `run.sh`，支持完整 DX12 覆盖层）或 **`VISE-Linux-Runner-Bundle-*-linux-x64.tar.gz`**（适用于原生 Linux ELF 版 `pengvin` / `xmem`），然后运行一键安装脚本：
   ```bash
   ./Install-VISE.sh --install /path/to/runner   # or run ./Install-VISE.sh to auto-detect PengVIn / xmem
   ```
2. 启动你的运行器：
   ```bash
   # PengVIn (Proton / Wine run.sh):
   cd ~/Games/PengVIn && ./run.sh play 'WINEDLLOVERRIDES=mmdevapi=b;d3dcompiler_47=n,b;xinput1_4=n,b;winemenubuilder.exe=d'

   # Native Linux ELF (PengVIn native / xmem):
   cd /path/to/native-runner && LD_PRELOAD="$PWD/libvise_core.so" ./xmem
   ```
   PengVIn 的详细设置、SteamOS 启动参数和故障排查请查看 [docs/linux-runner-guide.md](docs/linux-runner-guide.md)。

---

## 按键操作

| 操作 | 键盘 | 手柄（Xbox / PlayStation DualSense） |
| :--- | :--- | :--- |
| **打开 / 关闭 VISE 菜单** | `Insert`（*全新安装*）或 `F4`（*升级安装*） | `LB / L1 + 十字键右` 或 `RB + 十字键左`（*可自定义*） |
| **共享 Mod 中心（UI Kit）** | [`F7`（默认）](docs/ui/kit.md#one-mods-menu-for-every-mod) | `LB + RB` / `L1 + R1` |
| **游戏内 Native 控制台** | `~`（*需启用 `vise-console.asi`*） | — |
| **菜单导航** | `方向键` 或 `小键盘 8 / 2 / 4 / 6` | `十字键` / `左摇杆` |
| **确认 / 开关切换** | `Enter` 或 `小键盘 5` | `A` / `Cross` |
| **返回** | `Backspace` 或 `小键盘 0` | `B` / `Circle` |
| **快速翻页 / 跳转** | `PageUp` / `PageDown` / `Home` / `End` | — |
| **收藏 / 次要操作** | `F7` 或 `小键盘 *` | `X` / `Square` |
| **快捷热键** | *默认关闭*，可在 **Settings -> Quick Hotkeys** 中按需绑定（`Noclip`、`Freecam`、`First-Person`、`Waypoint TP`、`Heal + Repair`，与第三方钩子零冲突） | — |
| **鼠标视角锁定（`vise-mnk.asi`）** | `F2`（*默认开启，`LMB` 射击/加速、`RMB` 瞄准/刹车、`X` 修正为 Xbox `X` 键 QTE 提示，在原生键鼠运行器和硬件手柄下自动待命*） | 自动优先 |

完整按键绑定、瞄准（ADS）灵敏度调节以及 `plugins/vise-mnk.ini` 配置说明：**[PC 鼠标键盘操作指南](docs/mnk-controls.md)**。

---

## 安装 Mod

- **C++ / C Mod（Windows 为 `.asi`，Linux 为 `.so`）：** 放入运行器 `.exe` 旁边的 **`plugins/`** 文件夹。不使用 VISE SDK 编译的普通 ASI Mod 也可以放这里，VISE 会让它们保持加载状态（但不会主动调用它们）。
- **Luau 脚本 Mod（`.luau`）：** 放入 **`scripts/`** 文件夹，修改后会在游戏内**自动热重载**，无需重启游戏！
- **松散资源与数据覆盖（通过 `plugins/vise-vfs.asi` 使用 `mods/` 和 `mods/stream/`）：**
  - **挂载点覆盖（`mods/<mount>/<path>`）：** 把单独的 `.meta`、`.xml`、`.ymt` 或 `.rpf` 覆盖文件放进 `mods/<mount>/<path>`（例如 `mods/common/data/handling.meta` 覆盖 `common:/data/handling.meta`，`mods/platform/...` 覆盖 `platform:/...`，`mods/g/...` 覆盖 `g:/...`）。
  - **单文件流式覆盖与扩展资产（`mods/stream/`）：** 把单个 RAGE9 流式文件（`.zft`、`.zdr`、`.ztd`、`.zcd`、`.zdd`、`.zbn`、`.zmap`、`.ztyp`、`.zmt` 等，支持子文件夹）直接放进 `mods/stream/`，即可覆盖原版流式资源，或者**完全不复制任何 `.rpf` 文件**就注册全新的扩展资产！详见 **[VFS 与流式 Mod 指南](docs/vfs-modding-guide.md)**。
- **自定义道具 / 武器贴图（通过 `plugins/vise-textures.asi` 使用 `mods/textures/*.dgtex`）：** 把用 `scripts/stream-texture/stream_texture.py` 生成的 `.dgtex` 贴图文件（由 PNG + 原版模板生成）放进 `mods/textures/`，再用 `stream_texture.py slot` 命令把克隆模型的材质槽指向它们。不会修改任何游戏原文件。详见 **[自定义贴图](docs/custom-textures.md)**。
- **独立自定义武器（Luau 中的 `vise.weapon.register`）：** 基于原版武器模板注册全新的武器哈希和武器规格/物品哈希，自带名称标签、图标替换和原生掉落标识，无需重新打包资源文件。详见 **[自定义武器](docs/custom-weapons.md)**。
- 想临时停用某个 Mod 又不想删掉文件？把它移到 `plugins/disabled/` 或 `scripts/disabled/` 文件夹即可（也可以直接在 VISE 菜单里实时开关脚本或 VFS 重定向）。

---

## VISE 菜单预览

内置菜单（`plugins/vise-menu.asi`，严格只导入 `KERNEL32.dll` 静态依赖）基于 VISE 自身的公开 SDK 编写。功能包含：横跨 25 个类别的 **402 辆载具**（**329** 辆基础车型 + **73** 辆警用、勤务与军用变体，支持按名称/`0xHash` 刷车、持久化**我的车库**、操控/漂移/姿态调整、改装店、车漆、车牌、无限氮气/燃油），**剧情流程 Story Flow（`220` 个命名任务 / `266` 个节点 + `105` 项脚本阶段目录）**，**动画播放器（48+ 预设 + 自定义字典/片段）**，**人物比例道具生成器与已保存道具组合**，**无崩溃 NPC 模型替换、衣柜与存档保护**（**2,319** 个 NPC 模型 + **6,311** 件衣柜物品，支持随机搭配与槽位锁定），**742 个已验证场景（Scenarios）**，**117 把武器** + **趣味武器**，**训练与健身**等级，**17 个沙盒玩具**，**2,757 个已验证 Leonida 世界兴趣点（POI）**，**主角核心属性 / 无限专注 / 犯罪档案 / 通缉热度 / Jason 与 Lucia 关系值**，**钱包/银行/藏钱点资金与转账**，**自由视角 / 拍照模式**（横滚、FOV、冻结世界、隐藏 HUD），**插件性能分析器**，**原生 DualSense/DualShock 按键提示**，**11 种语言**（`en`、`zh-CN`、`zh-TW`、`es`、`pt-BR`、`de`、`fr`、`ru`、`tr`、`ko-KR`、`vi` + `plugins/locales/`），**5 套主题**，以及**游戏内 Luau 脚本管理器**：

<table>
  <tr>
    <td align="center" width="49%">
      <img src="docs/assets/vise-menu-preview.png" alt="VISE Menu — Classic Blue Theme" width="100%">
      <br/>
      <sub><strong>Classic Blue（经典蓝）</strong>，默认 GTA 配色 + 遥测 HUD</sub>
    </td>
    <td align="center" width="49%">
      <img src="docs/assets/vise-menu-vicedusk.png" alt="VISE Menu — Vice Dusk Theme" width="100%">
      <br/>
      <sub><strong>Vice Dusk（Vice 黄昏）</strong>，霓虹落日配色 + 遥测 HUD</sub>
    </td>
  </tr>
</table>

---

## 技术概览

**VISE** 是一个完整的 MIT 许可 GTA VI（`1.0.2.1`）Mod 平台，构建于极简核心运行时（`vise_core.dll` / `libvise_core.so`）、严格只增不改的 **C11/C++20 SDK（`ABI 1.7`）**、沙箱化的 **Luau（`0.748`）** 引擎、**双层 VFS**、**游戏内 Native 控制台与实时 Native 调用追踪器**，以及开箱即用的 **ViceHook `0.10.1`（77 个导出函数，兼容 Kerosene）与 ScriptHook-VI 兼容层** 之上。零游戏 exe 补丁、零捆绑游戏文件，全部 7 个随附的 `.asi` 插件均严格只导入 `KERNEL32.dll`。

| 核心模块 | 功能能力 |
| :--- | :--- |
| **C/C++ SDK（`ABI 1.7`）与钩子** | 严格只增不改的 `ABI 1.0 -> 1.7`：实时宿主日志环形缓冲区（`read_log`，`ABI 1.7`）、原生游戏函数 Hook（`register_hook` / `unregister_hook`，带自动 x64 跳板、RIP 相对地址重写、线程挂起与卸载清理，见 [docs/hooks.md](docs/hooks.md)）、协作式纤程（`ABI 1.4`）、零 ImGui 依赖的 2D HUD 绘制 API、键盘回调、原生暂停菜单回调（`ABI 1.5`）、双向 C++ <-> Luau JSON 事件总线（`ABI 1.3`）、`vise_menu_ext_v1`（`ABI 1.2`），以及直接的 `vise_core_get_gameui_api` C 函数表（[docs/ui/c-abi.md](docs/ui/c-abi.md)）。 |
| **实时逆向、控制台与 Native 调用追踪器** | 内置**游戏内 Native 控制台**（`~` 键，`vise-console.asi`，[docs/native-console.md](docs/native-console.md)），支持实时 `vise.log` 流（`ABI 1.7`）、全部 **6,829 / 6,829** 个已验证 `1.0.2.1` Native 的 Tab 自动补全、实时 `me`/`veh`/`pos`/`$last` 变量、带类型参数封送以及带异常保护的内存 `peek` 读取。另有零额外开销的**实时 Native 调用追踪器**（[docs/native-tracer.md](docs/native-tracer.md)），同时追踪游戏脚本派发和 Mod 调用，支持 `unnamed_only` 原生研究过滤、白名单/黑名单、按哈希限流和 `.log`/`.jsonl` 导出，底层依托 **1,051 项已审计 ABI 差异**、**648 个经二进制证实的未命名 Native 发现**以及可搜索的 [Native 数据库门户](https://letilav0.github.io/VISE/)。 |
| **ViceHook `0.10.1`（Kerosene）与 SHVI 兼容层** | 净室重实现（clean-room）的 MIT **`ViceHook.dll`（`0.10.1`，77 个导出函数，`getHookVersion` 为 `0x000A01`，保留原有导出序号）**，支持真实 DX12 GPU 贴图（`createTexture`/`drawImage`）、ViceHook 自身的覆盖层绘制（DirectWrite 字体及 `drawTextFont`/`drawPoly`/`drawImageAdd` 扩展）、实时生成句柄轮询、多显示器 `gameInView()`，并在 `plugins/` 内内置 **ScriptHook-VI（`ABI 1.0–1.14`）加载器**（[docs/compat-layer.md](docs/compat-layer.md)）。可与外部 `ViceHook.dll` 加载器自动共存，保留普通 `.asi` 加载，附带入门示例和 C/C++ 迁移头文件（[docs/migrating-to-vise.md](docs/migrating-to-vise.md)）。 |
| **热重载 Luau（`0.748`）与 Mod 测试工具包** | 沙箱化的 `vise-luau.asi`（仅依赖 `KERNEL32.dll`）与 `libvise-luau.so`，支持 60+ FPS 的 `game_tick = frame`，`require()` 标准库（`world_nav`、`mission_flow`、`npc_director`、`body_prop`、`ui_kit`、`debug_draw`、`spawn_hooks`），热重载时保留状态（`vise.hot`），跨 Mod 导出（`vise.exports`），`vise.time`，`vise.story.*`，带异常隔离的 NPC/载具生成拦截（`vise.spawn.*`，[docs/spawn-intercept.md](docs/spawn-intercept.md)），3D 空间音效 `.wav`/`.opus`（`vise.audio.play_at`），剧情存档级按 Mod 隔离存储（`save_get`/`save_set`），`VISE::_ADD_CASH` / `_CREATE_PED` / `_CREATE_VEHICLE` / `_CREATE_OBJECT` / `_START_GPS_ROUTE` / `_SHOW_SUBTITLE` / `_WARDROBE_*` / `_FLOW_RUN` / `_FLOW_PASS_NODE`，**85 个通过严格校验的脚本**，VS Code IntelliSense（`sdk/vscode/`），以及离线 **Mod 测试工具包**（`vise-manage test` + GitHub Actions CI 检查，[docs/mod-testing.md](docs/mod-testing.md)）。 |
| **原生游戏 UI、手机、地图与电台** | 还原 Rockstar 风格的暂停界面、设置行、HUD 通知/提示，**动态文本哈希（`text_set` / `text_clear`）**，**手机桌面生命周期（`phone_screen_state` / `phone_overlay_set`，Luau 对应 `vise.gameui.phone.screen_state` / `overlay_set`）**，**多页自定义 iFruit 手机应用（最多 32 个）+ 60–144 FPS 实时 RGBA8 画布 + 原生 `UiCallScreen` 通话钩子**（[docs/ui/phone.md](docs/ui/phone.md)），自定义暂停地图筛选行、嵌套分组、地图标记图标/样式/目的地（[docs/ui/map.md](docs/ui/map.md)），以及自定义电台（[docs/ui/radio.md](docs/ui/radio.md)）。 |
| **早期运行时 VFS 与流式加载** | `vise-vfs.asi` 在插件加载早期挂载，实现第 1 层 `mods/<mount>/<path>` 覆盖（`fiDevice`）和第 2 层 `mods/stream/` 单文件 RAGE9 流式覆盖，并在启动时注册 `addon/` `.zdr` 模型，全程无需重新打包任何 `.rpf`（[docs/vfs-modding-guide.md](docs/vfs-modding-guide.md)）。 |
| **运行时贴图添加（`vise-textures.asi`）** | 通过游戏的 DirectStorage 贴图池读取流程加载 `mods/textures/` 下的 `.dgtex` 贴图文件（可向贴图池新增或替换贴图，不触碰任何游戏文件）。`scripts/stream-texture` 利用原版模板从 PNG 构建 `.dgtex` 文件，并把克隆的 `.zdr` 着色器槽位指向它们（[docs/custom-textures.md](docs/custom-textures.md)）。 |
| **跨平台核心、覆盖层与输入** | 原生 Windows x64（`xinput1_4.dll` 代理 + SEH 栈溢出异常保护）与原生 Linux x86_64（`LD_PRELOAD` `libvise_core.so` + POSIX 信号保护），DX12 ImGui 覆盖层支持 `Present1`/`ResizeBuffers1` Hook、`_TYPELESS` RTV/PSO 规范化、字体 SRV 保留、解耦的 8 槽位帧环形队列以及针对 **ReShade 6.8+ / RenoDX HDR / OptiScaler / Streamline / AMD FSR FG** 的交换链自愈，原生 **PlayStation DualSense/DualShock SDL3** 支持，外加通用 `vise-mnk.asi`。 |
| **真实游戏实测与自动化验证** | **已在 `1.0.2.1` 真实游戏环境中实测验证**，覆盖 CNF-Larp、Larp、LarpCity、LARPSLOP、ReVIctory、Vesper、VIctory、VODKA 以及 Linux（`xmem`），详见 **[真实游戏验证矩阵](docs/live-verification.md)**（已验证 **6,829 / 6,829** 个 Native 实时处理器且 `skipped=0`、DX12/ReShade/HDR/AMD FSR FG 覆盖层、DualSense SDL3、早期 VFS 挂载、剧情流程与存档保护、剧情存档数据块），并配有 Windows MSVC `/WX`、Linux GCC ASan+UBSan+LSan、Linux Clang `-Werror` 下的自动化 CTest、`11/11` 项仓库完整性检查以及 CLI 单元测试。 |

<details>
<summary><strong>详细实现矩阵与架构图</strong></summary>

### 实现状态

| 组件 | 状态 | 验证情况 |
| :--- | :--- | :--- |
| 公开 C11 ABI（`1.7`）与 C++20 SDK（`sdk/`） | **已上线并验证** | 严格只增不改的 ABI `1.0 -> 1.7`（`log_read`、`hooks`、`pause_menu`、`fibers`、`overlay_draw`、`keyboard`、`events`），C11 x64 `_Static_assert` 内存布局断言保护，`<vise_natives.hpp>`（6,829 个常量），`<vise_game.hpp>`，`<vise_story.hpp>`，`vise_menu_ext_v1` ABI `1.2`，`vise_core_get_gameui_api`，ViceHook/SHVI 兼容头文件（`sdk/compat/`），VS Code Mod 开发套件（`sdk/vscode/` + 含 6,829 个 Native 的 `sdk/luau/vise.d.luau`） |
| 纯 Windows 核心（`core/` + `adapters/xinput1_4/`） | **已上线并验证** | 脚本线程内联劫持（`0x03DE2550`），128B AVX2 返回缓冲区，基于 `.pdata` 边界验证的 **6,829 / 6,829** 个 Native（`skipped=0`），带 ReShade 6.8+ / RenoDX HDR / OptiScaler 自愈的 DX12 `Present1`/`ResizeBuffers1` 覆盖层，实时 Native 调用追踪器，Win32 纤程，带 `SetThreadStackGuarantee` 栈溢出恢复的 Windows SEH 异常保护，7 序号 `xinput1_4.dll` 代理 |
| 原生 Linux 核心与 Luau（`adapters/linux_preload/`、`plugins/luau/`） | **CI 验证通过（`ubuntu-latest`）** | `libvise_core.so` 与 `libvise-luau.so` ELF64 `-Werror` 构建及导出符号检查，`/proc/self/maps` PE64 扫描器，`ms_abi` + 128B AVX2 桥接，W^X `mmap` 劫持，零 X11 依赖的 `evdev` 输入后端，Linux POSIX（`SIGSEGV`/`SIGBUS`/`SIGILL`/`SIGFPE`）异常隔离与 `dladdr` 遥测，`vise.adapter.linux_portability` |
| ViceHook 与 ScriptHook-VI 兼容层（`compat/`） | **已上线并验证** | 净室重实现 MIT 许可 `ViceHook.dll` + 内置 SHVI ABI `1.0–1.14` 加载器，外部 `ViceHook.dll` 共存及传递依赖导入检查，`vise.compat.*` 与 `vise.compat.stress.*` CTests |
| `1.0.2.1` Native 审计、13 篇深度逆向文档与 ECS 映射（`profiles/`、`docs/`） | **100.0% 已审计** | 跨 58 个命名空间的 **6,829 / 6,829** Native 审计 + **13** 篇深度逆向子系统参考文档 + **1,051** 项 ABI 差异（`ragetools-diff-report.md`、`ragetools-pr-patches.json`）+ 3 轮共 **648** 个经二进制证实的未命名 Native 发现（第 1 轮 `349` 个 + 第 2 轮 `110` 个 + 第 3 轮 `189` 个）+ **494** 个固定域（159 个 ID）及 **357** 个多态（68 个全局 ID）ECS 访问器 |
| 游戏实测 `vise-menu.asi` 菜单与 `vise-console.asi`（`plugins/`） | **已构建并验证** | **402** 辆载具（329 基础车型 + 73 警用、勤务与军用预设 + 按名称/`0xHash` 刷车 + **我的车库**），**117** 把武器，**训练与健身**与 **17 个沙盒玩具**，**已保存道具组合**，**剧情流程**（`220` 个命名任务 / `266` 个节点 + `105` 项阶段目录），**存档保护**，**48+** 动画播放器，操控/漂移/姿态调整，自由视角/拍照模式，插件性能分析器，**10** 种内置语言 + `plugins/locales/`，原生 DualSense SDL3 提示，衣柜随机搭配与槽位锁定，犯罪记录/档案/关系值，加固的钱包/银行/藏钱点资金系统，另有 `~` 游戏内 Native 控制台（带实时 `vise.log` 输出的 `vise-console.asi`），全部 7 个随附 `.asi` 插件均验证严格只导入 `KERNEL32.dll` |
| Luau 运行时、85 个严格校验脚本与 Mod 测试工具包（`plugins/luau/`、`scripts/`、`hosts/mod-test/`） | **已上线并验证** | `vise-luau.asi`（仅依赖 `KERNEL32.dll`）与 `libvise-luau.so`（Luau `0.748`），包含 `vise.hot`、`vise.exports`、`vise.time`、`vise.story`、`vise.spawn.*`、`vise.audio.play_at`、`vise.gameui`、`debug_draw`、游戏玩法库（`world_nav`、`mission_flow`、`npc_director`、`body_prop`），**85** 个严格校验的 `.luau` 脚本（`validate-luau-scripts.py --strict --check`），以及 `vise-mod-test` 离线 Mod 测试运行器（`vise-manage test`） |
| 工具链、示例、开发者门户与 CI（`scripts/`、`examples/`、`site/`） | **CI 验证通过** | `vise-manage.{py,ps1,sh}`（`install`/`doctor`/`mods`/`toggle`/`mnk`/`diff`/`plugins`/`scripts`/`new-mod`/`test`/`lookup`/`validate`），`Install-VISE.cmd`（支持 45+ 运行器与 8 种启动器），GitHub Pages 门户（[`site/`](site/)），**152** 个 Windows + Linux CTest 测试套件（MSVC `/WX`、GCC ASan+UBSan+LSan、Clang `-Werror`）+ `11/11` 项仓库完整性检查与 `83` 个 CLI 单元测试 |

### 架构

```mermaid
flowchart LR
    subgraph WinLive["Windows x64 Runtime (Verified Live on 1.0.2.1)"]
        WinRunner["Windows Runner (45+ Forks / 8 Launchers)"] --> Proxy["xinput1_4.dll Proxy"]
        Proxy --> CoreDLL["vise_core.dll + SEH Guard + Native Tracer + DX12 Present1 Overlay"]
        CoreDLL -- "x64 Inline Hook (0x03DE2550)" --> ScriptThread["Game Script Thread + 6,829/6,829 Verified Natives"]
    end

    subgraph LinuxLive["Linux x64 Runtime (ubuntu-latest CI Verified)"]
        LinuxRunner["Linux Runner (xmem / Linux Vesper)"] -- "LD_PRELOAD" --> CoreSO["libvise_core.so (POSIX Signal Guard + ms_abi)"]
        CoreSO -- "W^X Inline Hook (0x03DE2550)" --> ScriptThread
    end

    subgraph Offline["Automated Test Suite (152 CTests — Win + Linux CI)"]
        OfflineHost["Offline Hosts (smoke / mod-test / sdk-host / dx12-fixture)"] --> OfflineCore["vise::offline_core"]
    end

    CoreDLL -- "C ABI 1.7" --> ViseMenu["vise-menu.asi (402 Vehicles, Missions, DualSense SDL3)"]
    CoreDLL -- "C ABI 1.7" --> ViseConsole["vise-console.asi (~ Live Native Console + Log Feed)"]
    CoreDLL -- "C ABI 1.7" --> ViseVfs["vise-vfs.asi (Early Layer 1 + Layer 2 Stream/Addons)"]
    CoreDLL -- "C ABI 1.7" --> Compat["ViceHook.dll (0.10.1 / 77 exports) + ScriptHook-VI Plugins"]
    CoreDLL -- "C ABI 1.7" --> NativeMods["plugins/*.asi (C11 / C++20)"]
    CoreSO -- "C ABI 1.7" --> LinuxMods["plugins/*.so (C11 / C++20)"]
    CoreDLL -- "C ABI 1.7" --> LuauASI["vise-luau.asi (KERNEL32-only)"]
    CoreSO -- "C ABI 1.7" --> LuauSO["libvise-luau.so"]
    OfflineCore -- "C ABI 1.7" --> NativeMods
    OfflineCore -- "C ABI 1.7" --> LuauASI
    OfflineCore -- "C ABI 1.7" --> LuauSO
    LuauASI --> Scripts["scripts/*.luau (Hot-Reload + GameUI + Spawn Hooks + 3D Audio)"]
    LuauSO --> Scripts
```

有关设计细节、生命周期规则和 GTA VI 引擎内部机制，请参阅 [docs/architecture.md](docs/architecture.md)、[docs/architecture/gta6-scarlett-ecs-reference.md](docs/architecture/gta6-scarlett-ecs-reference.md)、[docs/abi.md](docs/abi.md)、[docs/hooks.md](docs/hooks.md)、[docs/natives-abi-1.1.md](docs/natives-abi-1.1.md) 和 [docs/linux-runner-guide.md](docs/linux-runner-guide.md)。

</details>

---

## 快速安装与诊断（`vise-manage`）

**回退到不支持韩语或越南语的旧版本**

在运行旧版安装器之前，先用当前版本的 `vise-manage.py uninstall --target "<runner>" --dry-run` 预览将要发生的改动。确认无误后去掉 `--dry-run` 再运行一次，并检查之前的 `plugins/locales/ko-KR.json` 或 `plugins/locales/vi.json` 是否已恢复，然后再安装旧版本。旧版工具可能会把这些文件从安装记录中遗漏掉。

使用零依赖的 Python 3 命令行工具（通过 `vise-manage.ps1` / `vise-manage.sh` 调用 `scripts/vise-manage.py`），可以安全安装 VISE、诊断运行器健康状态和 `vise.log`、开关插件/脚本、生成新 Mod 脚手架、离线搜索 `1.0.2.1` Native 与资源目录（`lookup`），或对 Luau 脚本进行严格校验（`validate`）。详见 [docs/installer-cli.md](docs/installer-cli.md) 和 [docs/getting-started.md](docs/getting-started.md)：

```powershell
# Windows (VODKA / LarpCity / DILIH / ReVIctory) — preview install, install, diagnose, and lookup natives offline
.\scripts\vise-manage.ps1 install  --target "F:\gta6\VODKA" --bundle .\VISE-Runner-Bundle-0.6.0-windows-x64.zip --dry-run
.\scripts\vise-manage.ps1 install  --target "F:\gta6\VODKA" --bundle .\VISE-Runner-Bundle-0.6.0-windows-x64.zip
.\scripts\vise-manage.ps1 doctor   --target "F:\gta6\VODKA"
.\scripts\vise-manage.ps1 lookup   SET_PLAYER_WANTED_LEVEL
.\scripts\vise-manage.ps1 validate --strict --check
```

```bash
# Linux (PengVIn / xmem / Linux Vesper) — install tarball, run diagnostics, and launch
./scripts/vise-manage.sh install --target /opt/xmem --bundle ./VISE-Linux-Runner-Bundle-0.6.0-linux-x64.tar.gz
./scripts/vise-manage.sh doctor  --target /opt/xmem
LD_PRELOAD=/opt/xmem/libvise_core.so /opt/xmem/xmem --game /path/to/game_scarlett_master.exe
```

---

## 编写 Mod

> **第一次接触 VISE Mod 开发？** 从 **[5 分钟 Mod 开发快速上手](docs/modder-quickstart.md)** 开始：使用 `--with-vscode` 生成脚手架，通过沙箱化的 `require()` 复用 `scripts/lib/` 库，在几分钟内把自定义控件挂载进 `vise-menu`。每个版本和 ABI 新增内容都可以在 **[CHANGELOG.md](CHANGELOG.md)** 中追踪。

### 一键 Mod 脚手架（C++20 / C11 / Luau）

使用 [`scripts/create-vise-mod.ps1`](scripts/create-vise-mod.ps1)、[`scripts/create-vise-mod.sh`](scripts/create-vise-mod.sh) 或 `vise-manage new-mod --with-vscode`，一条命令即可生成可直接编译的 **C++20**、**C11** 或 **Luau** Mod（Luau 模式已预配置 VS Code `luau-lsp`）：

```powershell
# Windows (PowerShell) — supports -Language cpp | c | luau
.\scripts\create-vise-mod.ps1 -Name MyMod -Language cpp -OutDir .\my-mod -Author "YourName"
.\scripts\create-vise-mod.ps1 -Name MyLuauMod -Language luau -OutDir .\my-luau-mod -Author "YourName"
```

```bash
# Linux / Bash — supports --lang cpp | c | luau
./scripts/create-vise-mod.sh --name MyMod --lang cpp --out ./my-mod --author "YourName"
./scripts/create-vise-mod.sh --name MyLuauMod --lang luau --out ./my-luau-mod --author "YourName"
```

### Luau 脚本（热重载 + `require()` + `vise.menu` + 27+ 已验证脚本）

在 Windows（`vise-luau.asi`，仅依赖 `KERNEL32.dll`）或 Linux（`libvise-luau.so`）上，把任意 `.luau` 文件放进 `scripts/` 目录，修改后会在下一次防抖 tick 自动热重载，语法或运行时错误按脚本单独隔离。可直接复制粘贴的 `1.0.2.1` 代码配方请查看 **[Luau Mod 开发食谱](docs/luau-cookbook.md)**，复制 [`sdk/vscode/settings.recommended.json`](sdk/vscode/settings.recommended.json) 以及 [`sdk/vscode/`](sdk/vscode/) 中的代码片段（或给 `vise-manage new-mod` 传入 `--with-vscode`），即可在 [`sdk/luau/vise.d.luau`](sdk/luau/vise.d.luau) 中获得全部 **6,829** 个 Native 的完整 `luau-lsp` 智能提示。启动游戏前可先运行静态检查：

```bash
python scripts/validate-luau-scripts.py --strict --check
```

[`scripts/lib/`](scripts/lib/) 中内置了 6 个沙箱化的 `require()` 标准库模块（`vise_helpers.luau`、`math_helpers.luau`、`vehicle_helpers.luau`、`menu_bridge.luau`、`prompt_helpers.luau`、`list_menu_helpers.luau`），此外还有全部 **27+** 个通过严格校验的 `.luau` 脚本（完整热键列表见 [`scripts/examples/README.md`](scripts/examples/README.md)），其中包括：
- [`leonida_tour.luau`](scripts/examples/leonida_tour.luau)：带 `vise.storage` 记忆与 `vise.events` 广播的导游式观光脚本，带你游览 10 个经二进制验证的 `1.0.2.1` Leonida 地标建筑
- [`stunt_vehicle_plus.luau`](scripts/examples/stunt_vehicle_plus.luau)：火箭推进、汽车跳跃、瞬间翻转与 6 轮胎修复，以及警笛/远光灯光秀
- [`storm_director.luau`](scripts/examples/storm_director.luau)：Vice Coast 飓风与蒲福氏海洋波浪导演器（`0`–`12` 级），支持与 `leonida_tour:arrived` 海岸事件联动
- [`gravity_sandbox.luau`](scripts/examples/gravity_sandbox.luau)：沿相机瞄准方向生成的引力井（弧度制 `GET_GAMEPLAY_CAM_ROT`）、零重力漂浮以及慢动作子弹时间
- [`native_inspector.luau`](scripts/examples/native_inspector.luau)：实时查看实体/坐标/朝向/模型/主角信息，支持持久化 JSON 书签和 `"inspector:snapshot"` 事件
- [`protagonist_switcher.luau`](scripts/examples/protagonist_switcher.luau)：安全的同步 Path A `Jason <-> Lucia` 角色切换器（基于 `PLAYER::_CHANGE_PLAYER_TO_PED`，零 TLS 崩溃风险）
- 此外还有 [`super_powers.luau`](scripts/examples/super_powers.luau)、[`session_logger_hud.luau`](scripts/examples/session_logger_hud.luau)、[`freecam.luau`](scripts/examples/freecam.luau)、[`chaos_guns.luau`](scripts/examples/chaos_guns.luau)、[`world_director.luau`](scripts/examples/world_director.luau)、[`vehicle_sandbox.luau`](scripts/examples/vehicle_sandbox.luau)、[`ped_companions.luau`](scripts/examples/ped_companions.luau)、[`vise_trainer.luau`](scripts/examples/vise_trainer.luau)、[`custom_hud_example.luau`](scripts/examples/custom_hud_example.luau)、[`heartbeat.luau`](scripts/examples/heartbeat.luau) 和 [`state_machine.luau`](scripts/examples/state_machine.luau)。

```lua
if not vise.native.available() then
    vise.log("natives unavailable; running offline")
    return
end

vise.on_tick(function()
    if vise.input.just_pressed("F8") then
        local ok_h, h = pcall(vise.native.call, "CLOCK::GET_CLOCK_HOURS", "->i32")
        local ok_m, m = pcall(vise.native.call, "CLOCK::GET_CLOCK_MINUTES", "->i32")
        if ok_h and ok_m then
            local next_h = (h + 2) % 24
            pcall(vise.native.call, "CLOCK::SET_CLOCK_TIME", "i32,i32,i32,b->", next_h, m, 0, false)
            vise.storage.set("last_hour", next_h)
            vise.events.emit("clock:advanced", { hour = next_h, minute = m })
            vise.log(string.format("Clock -> %02d:%02d", next_h, m))
        end
    end
end)
```

### 原生 C++20 插件（`.asi` / `.so` 配合 `<vise_game.hpp>` 与 `<vise_natives.hpp>`）

按照 **[C/C++ SDK 快速上手](docs/sdk-quickstart.md)** 操作，使用 `create-vise-mod` 生成脚手架，或者直接参考 VISE 自带的两个完整独立 C++20 示例 Mod：[`examples/cpp-native-mod/`](examples/cpp-native-mod/) 和 [`examples/cpp-telemetry-hud/`](examples/cpp-telemetry-hud/)。示例使用了纯头文件库 [`<vise_game.hpp>`](sdk/include/vise_game.hpp)（包含 `Protagonist`、`Player`、`Ped`、`Entity`、`Vehicle`、`Fire`、`Audio`、`Object`、`Graphics`、`Camera`、`Map`、`Streaming`、`Weapon`、`Inventory`、`Water`、`Clock`、`World`、`Task`）：

```cpp
#include <vise_game.hpp>

namespace {

vise::Host g_host(nullptr);
vise_handle_t g_tick{};

void VISE_CALL on_tick(void*, double)
{
    const vise::game::NativeInvoker inv(g_host);
    if (!inv.ready())
        return;

    const auto player = vise::game::Player::local(inv);
    if (const auto veh = player.current_vehicle(); veh.valid()) {
        veh.add_mod_item("NITROUS_BOOST_BASIC"); // 1.0.2.1 hash-addressed Mod Shop
        veh.repair();
    }
}

} // namespace

VISE_PLUGIN_ENTRY(const vise_host_api_v1* host, vise_plugin_info_v1* info)
{
    const vise::Host api(host);
    if (const auto status = api.check(); status != VISE_OK)
        return status;
    if (!api.has_capability("script_tick"))
        return VISE_ERR_NOT_SUPPORTED;
    if (const auto status = vise::fill_info(info, "example-asi", "0.2.0", "author");
        status != VISE_OK)
        return status;
    if (const auto status = api.register_tick(&on_tick, nullptr, &g_tick);
        status != VISE_OK)
        return status;

    g_host = api;
    g_host.log(VISE_LOG_INFO, "example-asi loaded");
    return VISE_OK;
}

VISE_PLUGIN_SHUTDOWN(const vise_host_api_v1* host)
{
    if (g_host.get() != host)
        return;
    g_host.unregister_tick(g_tick);
    g_host = vise::Host(nullptr);
}
```

<details>
<summary><strong>纯 C11 插件示例</strong></summary>

```c
#include <vise.h>
#include <string.h>

static const vise_host_api_v1 *g_host;
static vise_handle_t g_tick;

static vise_str_view_t str_view(const char *s)
{
    const vise_str_view_t v = {s, strlen(s)};
    return v;
}

static void VISE_CALL on_tick(void *user, double dt_seconds)
{
    (void)user;
    if (dt_seconds > 0.0)
        g_host->log(g_host->ctx, VISE_LOG_INFO, str_view("c11 tick"));
}

VISE_PLUGIN_ENTRY(const vise_host_api_v1 *host, vise_plugin_info_v1 *info)
{
    vise_status_t status;
    if (!vise_host_compatible(host))
        return VISE_ERR_ABI_MISMATCH;
    if (!info || !host->log || !host->register_tick || !host->unregister_tick)
        return VISE_ERR_INVALID_ARG;

    status = host->register_tick(host->ctx, on_tick, NULL, &g_tick);
    if (status != VISE_OK)
        return status;

    *info = (vise_plugin_info_v1){
        sizeof(*info), VISE_ABI_MAJOR, VISE_ABI_MINOR,
        str_view("example-c11"), str_view("0.2.0"), str_view("author")
    };
    g_host = host;
    return VISE_OK;
}

VISE_PLUGIN_SHUTDOWN(const vise_host_api_v1 *host)
{
    if (!g_host || host != g_host)
        return;
    host->unregister_tick(host->ctx, g_tick);
    g_host = NULL;
}
```

</details>

---

## 编译与测试

**Windows x64 环境要求：** Visual Studio 2022（`MSVC 19.44+`），CMake `3.24+`。
**Linux x64 环境要求：** GCC `11+` 或 Clang `14+`（C++20），CMake `3.24+`。

```powershell
# Windows x64 — Configure the full suite (core, adapters, hosts, vise-menu.asi, Luau, DX12 overlay)
cmake -S . -B build -A x64 `
  -DVISE_BUILD_HOSTS=ON `
  -DVISE_BUILD_PLUGINS=ON `
  -DVISE_BUILD_ADAPTERS=ON `
  -DVISE_BUILD_LUAU_TESTS=ON `
  -DVISE_BUILD_LUAU_PLUGIN=ON `
  -DCMAKE_COMPILE_WARNING_AS_ERROR=ON

# Build and run all 152 offline/ABI/fuzz/unit CTests in Release
cmake --build build --config Release --parallel 4
ctest --test-dir build -C Release --output-on-failure --no-tests=error

# Run repo integrity check, Python validator, profiler & CLI unit suites
python scripts/check-repo-integrity.py
python scripts/validate-luau-scripts.py --strict --check
python scripts/test-validate-luau.py
python scripts/test-luau-prof.py
python scripts/test-vise-manage.py
```

```bash
# Linux x64 — Build native libvise_core.so (LD_PRELOAD), libvise-luau.so, offline hosts, and all Linux + Luau CTests
cmake -S . -B build-linux -DCMAKE_BUILD_TYPE=Release \
  -DVISE_BUILD_HOSTS=ON -DVISE_BUILD_PLUGINS=ON -DVISE_BUILD_ADAPTERS=ON \
  -DVISE_BUILD_LUAU_PLUGIN=ON -DVISE_BUILD_LUAU_TESTS=ON \
  -DCMAKE_COMPILE_WARNING_AS_ERROR=ON
cmake --build build-linux --parallel 4
ctest --test-dir build-linux --output-on-failure --no-tests=error
```

<details>
<summary><strong>部署到运行器目录、CMake 选项、独立打包与 SDK 安装</strong></summary>

#### 将 VISE 部署到兼容的 Windows x64 运行器目录

```powershell
# Manifest-tracked, reversible staging (copies xinput1_4.dll, vise_core.dll, profiles, vise-menu.asi, vise-luau.asi, scripts)
powershell -ExecutionPolicy Bypass -File ./scripts/stage-victory-test.ps1 `
  -StageDir "F:\path\to\runner" -BuildDir build -Config Release -IncludeLuau -IncludeMenu

# Cleanly remove only VISE-staged files
powershell -ExecutionPolicy Bypass -File ./scripts/stage-victory-test.ps1 `
  -StageDir "F:\path\to\runner" -Clean
```

#### CMake 选项

| 选项 | 默认值 | 说明 |
| :--- | :---: | :--- |
| `VISE_BUILD_CORE` | `OFF` | 构建静态 `vise::offline_core` 库（Windows 下同时构建 `vise::dx12_overlay`） |
| `VISE_BUILD_HOSTS` | `OFF` | 构建离线测试宿主程序、CTest 测试套件和 Windows DX12 测试夹具 |
| `VISE_BUILD_PLUGINS` | `OFF` | 构建原生插件（Windows 下为 `hello.asi` 和 `vise-menu.asi`） |
| `VISE_BUILD_MENU_PLUGIN` | `ON`（Win） | 构建净室重实现的 `vise-menu.asi` 内置菜单插件、单元测试和预览 CLI（需要开启 `VISE_BUILD_PLUGINS`） |
| `VISE_BUILD_VFS_PLUGIN` | `ON` | 构建双层松散文件 VFS 与 `mods/stream/` 插件（`vise-vfs.asi`，需要开启 `VISE_BUILD_PLUGINS`） |
| `VISE_BUILD_MNK_PLUGIN` | `ON` | 构建通用 PC 鼠标键盘虚拟手柄插件（`vise-mnk.asi`，需要开启 `VISE_BUILD_PLUGINS`） |
| `VISE_BUILD_TEXTURES_PLUGIN` | `ON`（Win） | 构建运行时贴图添加插件（`vise-textures.asi`，需要开启 `VISE_BUILD_PLUGINS`） |
| `VISE_BUILD_ADAPTERS` | `OFF` | 构建 Windows 版 `xinput1_4.dll` 代理 + `vise_core.dll`，或 Linux 版 `libvise_core.so`（`LD_PRELOAD`） |
| `VISE_BUILD_LUAU_PLUGIN` | `OFF` | 构建 `vise-luau.asi`（Windows）或 `libvise-luau.so`（Linux）、离线 CLI 宿主程序和 CPack ZIP 配置 |
| `VISE_BUILD_LUAU_TESTS` | `OFF` | 在 Windows 与 Linux 上启用固定哈希的 Luau `0.748` 离线测试套件（需要开启 `VISE_BUILD_HOSTS`） |
| `VISE_ENABLE_IMGUI_OVERLAY` | `ON`（Win） | 将 Dear ImGui `v1.91.6` 可选 DX12 覆盖层渲染器编译进 `vise::dx12_overlay` |

#### 打包并验证发行归档

```powershell
# Standalone offline Luau + SDK ZIP (KERNEL32.dll-only binaries)
cpack --config build/CPackConfig.cmake -C Release -B build/dist
./scripts/verify-offline-luau-package.ps1 `
  -Archive build/dist/VISE-Offline-Luau-0.1.0-windows-x64.zip `
  -BuiltPlugin build/plugins/luau/Release/vise-luau.asi `
  -BuiltDemo build/hosts/offline-demo/Release/vise-offline-demo.exe `
  -BuiltSdkHost build/hosts/offline-demo/Release/vise-sdk-host.exe

# Drop-in Windows runner bundle ZIP (includes 6,829-native 1.0.2.1 catalog, vise-menu.asi, and Luau scripts)
powershell -ExecutionPolicy Bypass -File ./scripts/package-runner-bundle.ps1 -BuildDir build -Config Release
```

```bash
# Drop-in Linux runner bundle tarball (libvise_core.so, libvise-luau.so, profiles, scripts)
./scripts/package-linux-bundle.sh --build-dir build-linux
```

#### 纯头文件 SDK 安装（`find_package(VISE 0.1 CONFIG REQUIRED)`）

```powershell
cmake -S . -B build/sdk
cmake --install build/sdk --prefix "C:/path/to/VISE-SDK"
```

</details>

---

## 仓库目录结构

<details>
<summary><strong>浏览仓库目录（<code>sdk/</code>、<code>core/</code>、<code>compat/</code>、<code>plugins/</code>、<code>scripts/</code>、<code>docs/</code>）</strong></summary>

| 路径 | 用途 |
| :--- | :--- |
| [`sdk/`](sdk/) | 公开 C11 ABI `1.7`（`vise.h`）、C++20 封装（`vise.hpp`）、6,829 个 Native 目录（`vise_natives.hpp`）、高层 C++20 SDK（`vise_game.hpp`、`vise_story.hpp`）、ViceHook/SHVI 迁移头文件（`sdk/compat/`）、Luau LSP 类型定义（`sdk/luau/vise.d.luau`）、VS Code Mod 开发套件（`sdk/vscode/`）以及 CMake 包配置 |
| [`core/`](core/) | 静态 `vise::offline_core`（扫描器、内联 Hook、128B AVX2 返回缓冲区、`vise.ini`、Native 注册表、实时 Native 调用追踪器、Win32 纤程、跨平台 Windows SEH 与 Linux POSIX 异常保护及崩溃遥测）、DX12 `Present1`/`ResizeBuffers1` ImGui 覆盖层以及 `vise_core.dll` |
| [`compat/`](compat/) | 净室重实现 MIT 许可 ViceHook（`ViceHook.dll`，可与外部加载器共存）与 ScriptHook-VI（`ABI 1.0–1.14`）运行时兼容层及压力测试 |
| [`adapters/`](adapters/) | Windows `xinput1_4.dll` 代理适配器（`adapters/xinput1_4/`）、Kelvaroq / Coroq 脚本钩子适配器 `vise_kelvaroq_hook.dll`（`adapters/kelvaroq/`）以及原生 Linux `LD_PRELOAD` 运行时 `libvise_core.so`（`adapters/linux_preload/`） |
| [`plugins/vise-menu/`](plugins/vise-menu/) | 第一方净室重实现 MIT 内置菜单（`vise-menu.asi`，仅依赖 `KERNEL32.dll`）：402 辆载具（含 73 辆警用、勤务与军用预设）+ 我的车库、117 把武器、训练与健身、17 个沙盒玩具、已保存道具组合、剧情流程（`220` 个命名任务 / `266` 个节点 + `105` 项阶段目录）、存档保护、动画播放器、操控/漂移/姿态、自由视角/拍照模式、插件性能分析器、11 种语言 + `plugins/locales/`、原生 DualSense SDL3 提示、衣柜随机搭配、钱包/银行/藏钱点资金、实时遥测 HUD、Luau 脚本管理器 |
| [`plugins/vise-console/`](plugins/vise-console/) | 游戏内 Native 控制台（`vise-console.asi`，`~` 键）：全部 6,829 个 Native 的 Tab 自动补全、动态 `me`/`veh`/`pos`/`$last` 变量、带类型参数封送、`find`、`hash`、带异常保护的内存 `peek` |
| [`plugins/luau/`](plugins/luau/) | 第一方受限资源 Luau `0.748` 插件（Windows 下 `vise-luau.asi` 仅依赖 `KERNEL32.dll`，Linux 下为 `libvise-luau.so`：包含 `vise.hot`、`vise.exports`、`vise.time`、`vise.spawn`、`vise.audio.play_at`、`vise.gameui`、`vise.events`、`vise.storage`、`vise.input`、`vise.native`、`vise.ui` 以及防抖热重载） |
| [`plugins/vise-vfs/`](plugins/vise-vfs/) | 早期挂载的双层运行时松散文件 VFS 与流式覆盖加载器（`vise-vfs.asi`）：第 1 层 `mods/<mount>/<path>` 虚拟挂载重定向（`fiDevice`）+ 第 2 层 `mods/stream/` 单文件 RAGE9 流式覆盖与启动时 `addon/` 模型注册，零 `.rpf` 复制 |
| [`plugins/vise-mnk/`](plugins/vise-mnk/) | 通用 PC 鼠标键盘插件（`vise-mnk.asi`）：双 `SDL3.dll` + `xinput1_4.dll` 虚拟手柄桥接，在原生键鼠运行器和硬件手柄下自动待命，`F2` 鼠标视角锁定，菜单内实时调参（`plugins/vise-mnk.ini`） |
| [`plugins/vise-textures/`](plugins/vise-textures/) | 运行时贴图添加插件（`vise-textures.asi`）：从 `mods/textures/` 加载 `.dgtex` 文件，并通过游戏的 DirectStorage 队列提供新增/替换的贴图池记录与像素数据，零静态补丁 |
| [`plugins/hello-asi/`](plugins/hello-asi/) | 最简原生 `.asi` 插件示例 |
| [`examples/`](examples/) | 独立 C++20 示例 Mod：[`examples/cpp-native-mod/`](examples/cpp-native-mod/)、[`examples/cpp-telemetry-hud/`](examples/cpp-telemetry-hud/)、[`examples/cpp-fiber-hud-mod/`](examples/cpp-fiber-hud-mod/)、[`examples/cpp-hook-mod/`](examples/cpp-hook-mod/)、[`examples/cpp-v032-messenger/`](examples/cpp-v032-messenger/) 以及 ViceHook/SHVI 兼容层示例 |
| [`profiles/`](profiles/) | 按游戏构建版本区分的 JSON 配置（`1.0.2.1.json`）与同步的 6,829 项 `1.0.2.1` Native 目录（`natives.1.0.2.1.json`） |
| [`hosts/`](hosts/) | 离线冒烟测试宿主、`vise-mod-test` Luau 测试运行器、152 项 CTest 测试框架、`vise-offline-demo`、`vise-sdk-host` 以及独立 DX12 测试夹具 |
| [`scripts/`](scripts/) | `vise-manage.{py,ps1,sh}` 命令行工具（`install`/`doctor`/`diff`/`plugins`/`scripts`/`new-mod`/`test`/`lookup`/`validate`）、`Install-VISE.cmd`、`Install-VISE.sh`、`stream-prop/`、`stream-texture/`、`create-vise-mod.{ps1,sh}`、`validate-luau-scripts.py`、`check-repo-integrity.py`、标准库模块（[`scripts/lib/`](scripts/lib/)）以及 **85** 个严格校验的 `.luau` 脚本（[`scripts/examples/`](scripts/examples/)） |
| [`site/`](site/) | 交互式 GitHub Pages 开发者门户（可搜索的 6,829 个 Native 浏览器、648 个未命名 Native 发现、框架与兼容层浏览器、资源/载具/武器/地图/ECS 数据表） |
| [`docs/`](docs/) | 入门指南、Mod 开发快速上手、ABI `1.7` 与钩子、Native 控制台、实时 Native 调用追踪器、ViceHook/SHVI 兼容与迁移、生成拦截、玩法库、Mod 测试、GameUI/手机/地图/电台、`ragetools` 100.0% ABI 差异报告、GTA VI ECS 参考以及 13 篇深度逆向子系统参考文档 |

</details>

## 文档索引

### 入门与 Mod 开发指南

| 适用人群 | 指南 | 内容涵盖 |
| :--- | :--- | :--- |
| **玩家（鼠标键盘）** | [PC 鼠标键盘操作指南](docs/mnk-controls.md) | `vise-mnk.asi` 在各运行器上的按键绑定、ADS 灵敏度与死区调节、`X` 键 QTE 提示修正、`plugins/vise-mnk.ini` |
| **资源 Mod 制作者** | [运行时 VFS 与流式 Mod 指南](docs/vfs-modding-guide.md) | `vise-vfs.asi` 第 1 层 `mods/<mount>/` 覆盖与第 2 层 `mods/stream/` 单文件流式加载 |
| **Luau 脚本开发者** | [Luau Mod 开发食谱](docs/luau-cookbook.md) | 热重载代码示例、安全的 `1.0.2.1` Native 调用、`menu_bridge` 子菜单、定时器与打包 |
| **资源与 Luau Mod 制作者** | [自定义道具](docs/custom-props.md) | `scripts/stream-prop` 将 OBJ 转为 `mods/stream/addon/` 可用的道具模型，`body_prop` 将其穿戴在 NPC 胸前或任意骨骼上 |
| **角色与 NPC Mod 制作者** | [自定义 NPC 与骨骼绑定](docs/custom-peds.md) | `scripts/stream-ped` 将带骨骼的 `.glb` 角色（包括 Roblox R15 预设）拆分为 `vise-vfs` 扩展包，以及 RAGE9 蒙皮 `.zdr`/`.zdd` 捐赠体克隆，`body_rig` 在 Luau 中实时驱动多关节分部件骨骼模型 |
| **贴图 Mod 制作者** | [自定义贴图](docs/custom-textures.md) | `scripts/stream-texture` 用 PNG 和原版模板生成 `.dgtex` 贴图文件，并把克隆的 `.zdr` 着色器槽位指向它们，`vise-textures.asi` 从 `mods/textures/` 加载这些贴图 |
| **自定义武器 Mod 制作者** | [自定义武器](docs/custom-weapons.md) | `vise.weapon.register` 在运行时注册完整独立武器：新的武器/规格/物品哈希、名称标签、图标键替换，以及继承自原版模板的原生掉落标识 |
| **姿势与武器脚本开发者** | [骨骼姿势与武器信息 Native 参考](docs/pose-and-weapon-natives.md) | 13 个内置 `VISE::_PED_BONE_*` 与 `VISE::_WEAPON_INFO_*` Native，`pose_helpers` / `weapon_helpers` Luau 模块，以及 C++20 `vise::pose` / `vise::weapon` 封装类 |
| **载具 Mod 制作者** | [Vehicle Forge 扩展载具](docs/vehicle-addons.md) | 通过启动 VFS、`vise-vfs` 探测和菜单的 Add-on Vehicles（扩展载具）页面，安装并生成来自 [Vehicle Forge](https://github.com/zexrox/vehicle-forge) 的自定义 GLB/glTF 载具 |
| **载具 Mod 制作者** | [载具调校与部件参数](docs/vehicle-tuning-and-parts.md) | 带类型的 `_SET_VEHICLE_PART_PARAMETER` 查询与读写接口（原版与扩展载具）、18 个支持一键恢复原版值的实时操控/物理参数，以及改装套件目录内省（Luau + C++20） |
| **Luau 脚本开发者** | [测试你的 Mod](docs/mod-testing.md) | `vise-manage test` 针对模拟游戏环境离线运行 Mod 测试，并提供现成的 GitHub 检查用于 Mod 仓库 |
| **C/C++ 插件开发者** | [C/C++ SDK 快速上手](docs/sdk-quickstart.md) 与 [内置 Native SDK](docs/cpp-builtins-sdk.md) | C11/C++20 ABI `1.7`、`find_package(VISE)`、`vise-sdk-host`、`<vise_game.hpp>`、`<vise_builtins.hpp>`（横跨 21 个命名空间的 166 个 `VISE::_*` 封装）、`vise_menu_ext_v1` 与 `register_hook` |
| **逆向与调试人员** | [Native 控制台](docs/native-console.md) 与 [实时 Native 调用追踪器](docs/native-tracer.md) | 游戏内 `~` 控制台覆盖全部 6,829 个 Native、内存 `peek`、实时 `unnamed_only` Native 追踪及 `.jsonl` 数据导出 |
| **移植 Mod 开发者** | [ViceHook 与 SHVI 兼容层](docs/compat-layer.md) 与 [迁移指南](docs/migrating-to-vise.md) | 直接替换使用的 `.asi`/`.so` 兼容支持、与外部 `ViceHook.dll` 共存以及单页 C++ 迁移速查表 |
| **启动器作者** | [启动器与 Mod 管理器集成](docs/launcher-integration.md) | `vise-bundle.json`、`Install-VISE.cmd`、`vise-manage.py --json` 以及运行器目录检测 |

- [5 分钟 Mod 开发快速上手](docs/modder-quickstart.md)：使用 `--with-vscode` 生成 Mod 脚手架，通过沙箱化的 `require()` 复用 `scripts/lib/`，配置 `vise.ini`，并在 `vise-menu` 中挂载自定义子菜单
- [更新日志](CHANGELOG.md)：完整的版本历史与发布时间线
- [入门指南](docs/getting-started.md)：Windows 与 Linux 端到端配置（`vise-manage` 或手动拖放）、`vise-menu.asi` 键盘 + Xbox/DualSense 操作、Luau 脚本运行与校验，以及创建你的第一个 Mod
- [发行说明（`v0.6.0`）](docs/releases/v0.6.0.md)、[（`v0.5.2`）](docs/releases/v0.5.2.md)、[（`v0.5.0`）](docs/releases/v0.5.0.md)、[（`v0.4.0`）](docs/releases/v0.4.0.md)、[（`v0.3.2`）](docs/releases/v0.3.2.md)、[（`v0.3.1`）](docs/releases/v0.3.1.md)、[（`v0.3.0`）](docs/releases/v0.3.0.md) 与 [（`v0.2.0`）](docs/releases/v0.2.0.md)：完整 Kerosene 兼容与菜单选择器、PengVIn 与 `Install-VISE.sh`、剧情流程/车库/道具组合/沙盒玩具、ABI `1.7` 实时控制台日志、`game_tick = frame`、`stream-prop`、多页手机应用与地图筛选行，以及 DX12/VFS/菜单修复
- [生成拦截（`vise.spawn.*`）](docs/spawn-intercept.md)、[游戏玩法库](docs/gameplay-libs.md)、[GPS 路线](docs/gps-route.md)、[载具套件](docs/vehicle-kits.md) 与 [Mod 开发体验优化](docs/modder-dx.md)：带异常隔离的 NPC/载具生成钩子、`world_nav`/`mission_flow`/`npc_director`、`VISE::_START_GPS_ROUTE`、按 Mod 划分的性能分析器以及 `debug_draw`
- [Mod 开发指南](docs/modding-guide.md)：一键脚手架、Luau API（`require`/`menu`/`events`/`storage`/`input`/`stats`/`native`/`ui`）、VS Code Mod 开发套件（`sdk/vscode/`）、静态校验器、C++20 `<vise_game.hpp>` 与 C11 Mod、**GTA VI `1.0.2.1` Mod 开发常见坑点**、`vise.ini` 以及崩溃诊断
- [安装器、诊断 Doctor 与 Mod 管理 CLI（`vise-manage`）](docs/installer-cli.md)：`install`、`doctor`、`diff`、`plugins`、`scripts`、`mods`、`toggle`、`mnk`、`new-mod`、`lookup`、`validate` 以及 `--json` 自动化输出格式说明
- [VISE 菜单（`vise-menu.asi`）](plugins/vise-menu/README.md)：操作按键、主题、菜单树结构以及编译/测试命令
- [松散文件 VFS 与流式覆盖加载器（`vise-vfs.asi`）](plugins/vise-vfs/README.md)：第 1 层 `mods/<mount>/<path>` 挂载覆盖 + 第 2 层 `mods/stream/` 单文件流式覆盖与扩展资产（零 `.rpf` 复制）
- [Vehicle Forge 扩展载具](docs/vehicle-addons.md)：安装并生成使用 Vehicle Forge 构建的自定义 GLB/glTF 载具，涵盖启动 VFS 规范、`vise-vfs` 扩展探测、菜单 Add-on Vehicles 页面以及 Luau 发现接口
- [Luau Mod 入门资源包与辅助库](scripts/examples/README.md)：[`scripts/lib/`](scripts/lib/) 标准库模块、全部演示 `.luau` Mod 与热键说明
- [原生游戏 UI 参考（`vise_gameui_api_v1` / `vise.gameui`）](docs/ui/README.md)：原生 HUD 通知、提示、图片、警告弹窗、暂停/设置行、手机壁纸/应用以及电台轮盘集成
- [游戏函数钩子（C ABI 1.6）](docs/hooks.md)：`register_hook` / `unregister_hook`，通过镜像偏移在游戏函数前挂接 C/C++ 劫持（detour），支持预期字节校验和自动卸载清理
- [C++20 游戏函数钩子示例](examples/cpp-hook-mod/README.md)：独立 C++20 `.asi` 示例，Hook `MISC::GET_GAME_TIMER` 处理器并统计游戏调用次数
- [C++20 Native Mod 模板](examples/cpp-native-mod/README.md)：独立 C++20 `.asi` 模板，包含 `<vise_game.hpp>` 和 `<vise_natives.hpp>`
- [C++20 遥测 HUD 示例](examples/cpp-telemetry-hud/README.md)：独立的零 ImGui 依赖 C++20 遥测 HUD，包含弧度转指南针方位计算、Leonida 区域识别以及单元测试
- [C++20 手机短信示例](examples/cpp-v032-messenger/README.md)：独立 C++20 插件，演示 `VISE::_ADD_TEXT_MESSAGE` 与 `vise_menu_ext_v1` 集成
- [Linux 兼容运行器指南（`PengVIn` / `LD_PRELOAD`）](docs/linux-runner-guide.md)：一键 `Install-VISE.sh`、PengVIn Proton 与原生 ELF 配置，以及在 Linux x86_64 上编译/运行 `libvise_core.so` 和 `libvise-luau.so`（`PengVIn` / `xmem` / Linux Vesper）

### GTA VI `1.0.2.1` 逆向工程与 Native 目录（13 篇深度二进制逆向参考）
- [GTA VI `1.0.2.1` ECS 与引擎架构参考](docs/architecture/gta6-scarlett-ecs-reference.md)：`scrThread` 虚拟机（`0x03DE2550`）、**494** 个固定域 ECS 访问器（159 个 ID）+ **357** 个多态访问器（68 个全局 ID）、MM3-64 与 JOAAT32 哈希对比、异步载具创建以及物品栏/钱包/武器交易
- [GTA VI `1.0.2.1` 主 ABI 差异报告（`ragetools/vi-natives`）](docs/ragetools-diff-report.md)：跨 58 个命名空间的 **6,829 / 6,829（100.0%）** 反汇编审计，汇总 **1,051** 项去重后的差异（**55** 项崩溃/溢出风险、119 项 64 位哈希修正、109 个 NOOP/常量桩函数、**11/11** 项 `signature-differs` 已解决）
- [机器可导入的 `vi-natives` ABI 补丁（`ragetools-pr-patches.json`）](docs/ragetools-pr-patches.json)：由 [`scripts/export-vi-natives-patch.py`](scripts/export-vi-natives-patch.py) 生成的确定性 `vise.vi-natives-abi-audit.v1` JSON 补丁目录
- [经二进制证实的未命名 Native 发现报告（3 轮共 648 个）](docs/re-deep/discovered-unnamed-natives.md)：**349** 个第 1 轮发现（`244 HIGH` + `105 MEDIUM`）、**110** 个 [第 2 轮](docs/re-deep/discovered-unnamed-natives-pass2.md) 发现（`86 HIGH` + `24 MEDIUM`）以及 **189** 个 [第 3 轮](docs/re-deep/discovered-unnamed-natives-pass3.md) 发现（`97 HIGH` + `92 MEDIUM`），另附 [v0.3 晋升筛选清单](docs/re-deep/promotion-candidates-v0.3.md)
- [深度逆向 1：NPC、329 辆载具与 Leonida 地图目录](docs/re-deep/scarlett-1.0.2.1-assets.md)：25 个类别的 329 辆已验证载具、`SET_PLAYER_MODEL` 失效环形缓冲区、`PED::_CREATE_PED_OUTFIT` 以及精确的 Leonida 边界坐标（`X ∈ [-10156, +4712], Y ∈ [-8574, +10742]`）
- [深度逆向 2：角色切换（`Jason <-> Lucia`）、`PersChar` 与载具改装店](docs/re-deep/player-swap-and-mods-1.0.2.1.md)：真实切换核心（`0x01EBA830`）、Path A 与 Path B 对比、`scriptResourceId = -1` 崩溃陷阱以及 `CVehicleModComponent` 偏移堆目录
- [深度逆向 3：爆炸、电台与武器/弹药](docs/re-deep/explosions-radio-weapons-1.0.2.1.md)：69 个 `eExplosionTag` 条目（59 个经双哈希验证）、7 格参数 `FIRE::ADD_EXPLOSION`、79 个 `RadioGenre` 条目与 JOAAT32 `AUDIO::` 电台 API 以及武器/弹药注册表
- [深度逆向 4：Timecycle、AnimPostFX、室内场景 / IPL 与道具](docs/re-deep/interiors-props-timecycles-1.0.2.1.md)：17 个 timecycle 哈希、39 个 AnimPostFX 栈哈希、全部 27 个 `INTERIOR::` Native、64 位 `MM3-64` IPL 哈希以及 `OBJECT::CREATE_OBJECT` `+0x28` 填充槽位
- [深度逆向 5：通缉/法律系统、警力调度与核心沙盒 ABI](docs/re-deep/law-peds-world-1.0.2.1.md)：6 星通缉上限（`0..6`、`CPedECS_C4A`、`CIncident`）、基于 Ped 句柄的 `PLAYER::` 通缉 ABI、14 项 `DispatchType`（K9/步行/飞机）、`PED::SET_PED_ARMOUR` 过期计时器陷阱与 6 区域防弹衣对比，以及无锁 `alignas(16)` 地面 Z 坐标
- [深度逆向 6：相机、HUD / 地图标记 / 导航点与模型 / 世界流式加载](docs/re-deep/cam-hud-streaming-1.0.2.1.md)：100 个已审计的 `CAMERA::`/`MAP::`/`HUD::`/`STREAMING::` Native、弧度旋转与角度 FOV `[1..130]` 对比、`SET_CAM_COORD`/`ROT` 尾部脏标记、`HUD::_SET_NEW_WAYPOINT_AT_COORD` 解包 `f32` 陷阱以及 `NEW_LOAD_SCENE_STOP` 命名错误
- [深度逆向 7：载具物理、操控、氮气/燃油、车门/车窗与车灯](docs/re-deep/vehicle-physics-controls-1.0.2.1.md)：90 个已审计的 `VEHICLE::` Native、归一化 `[0..1]` 引擎/车身/油箱耐久与脏污程度、`SET_VEHICLE_LIGHTS` 仅支持 `1/2`、多油箱燃油与 `CVehicleECS_C12` 氮气以及 10 张提取出的 `parEnumData` 表（`eVehicleClass` `0..29`）
- [深度逆向 8：物品栏、武器槽位上限、金钱/钱包与战斗作弊](docs/re-deep/inventory-weapons-combat-1.0.2.1.md)：97 个 `INVENTORY::` Native、2 长枪 / 2 短枪携带上限（`_SET_LONGARM_CARRY_LIMIT` `2..50`）、钱包/银行/藏钱点 `PATHSET_PLAYER_CURRENCY*`（`MONEY::` 已移除）、原生 `CPlayerInfo+0x10A` 爆炸弹/燃烧弹作弊、`SET_AMMO_IN_CLIP` `Guid*` 异常以及仅作用于受击方的 `_SET_TOTAL_PED_DAMAGE_MODIFIER`
- [深度逆向 9：天气、风、湿度、时钟/时间与水/海洋系统](docs/re-deep/weather-time-water-1.0.2.1.md)：64 个 `MISC::` 天气/风/湿度 Native、统一 7 参数 `SET_WEATHER_TYPE`、孤立的 `SET_RAIN`、误命名的 `SET_WIND_DIRECTION` 湿度覆盖、4 参数 `CLOCK::SET_CLOCK_TIME`（默认 2 小时一天）、蒲福氏海浪（`-1..12`）以及 Flood Leonida 全局水位高度偏移
- [深度逆向 10：NPC 配置/战斗标记、布娃娃/Euphoria 与动画/场景任务](docs/re-deep/ped-flags-anims-tasks-1.0.2.1.md)：1,116 个 `ePedScriptConfigFlags`（`6=Seatbelt`、`51=PreventAutoShuffle`、`209=NoCriticalHits`、`211=DrownsInWater`、`540=InfiniteStamina`）、`SET_PED_RESET_FLAG` 与 `TASK_PLAY_ANIM` 变更、`eCombatAttributes`（`163` 项）、`JOAAT32` 动画字典以及场景/任务 ABI 陷阱
- [RAGE9 `fiDevice` VFS、`RawStreamer` 与 `strPackfileManager`（`1.0.2.1`）](docs/re-deep/rage9-fidevice-vfs-1.0.2.1.md)：第 1 层 `fiDevice::GetDevice` / 81 槽 `fiDeviceLocal` 虚函数表参考 + 第 2 层 `RawStreamer::sm_Instance`、`fiCollection` 和 `strPackfileManager::RegisterStreamingFile` 相对虚拟地址（RVA）
- [衣柜、NPC 模型与道具生成器（`1.0.2.1`）](docs/re-deep/wardrobe-ped-models-1.0.2.1.md)：经实测的 36 个 Native ABI 参考、`g_RawPedPool` 与 `CModelInfo` 对象/NPC 枚举器、`COutfitManager` 预设/单件/套装目录以及失效的 `SET_PLAYER_MODEL` 环形缓冲区分析
- [GTA VI Native 目录同步（`ragetools/vi-natives`）](docs/ragetools-sync.md)：同步工作流、置信度等级、`vise_natives.hpp` 以及 `vise.d.luau`
- [GTA VI `1.0.2.1` 反汇编验证 Native](docs/natives-verified-1.0.2.1.md)：全部 9 个子系统反汇编分片的执行摘要与索引（位于 [`docs/re-shards/`](docs/re-shards/)）

### 框架内部机制与验证
- [真实游戏验证矩阵（`v0.6.0`）](docs/live-verification.md)：已验证的 Windows（`CNF-Larp`、`Larp`、`LarpCity`、`LARPSLOP`、`ReVIctory`、`Vesper`、`VIctory`、`Vodka`）与 Linux（`xmem`）运行器及游戏内功能矩阵
- [剧情流程与存档保护](docs/story-flow.md)：266 个剧情图节点（`220` 个命名任务）、`vise.story.*` 脚本 API 以及 NPC 伪装存档保护
- [Native 与接口调用规范（`C ABI 1.1`）](docs/natives-abi-1.1.md)：只增不改的 Native 与带类型接口派发规范及 JSON Native 映射格式
- [架构概览](docs/architecture.md)：进程模型、启动引导流程、配置文件、脚本线程 Hook 与覆盖层设计
- [C ABI 规范](docs/abi.md)：版本控制、调用约定、入口/关闭契约、句柄以及字符串视图
- [运行器集成指南](docs/runner-integration.md)：即插即用的 `xinput1_4.dll` 目录布局、映射 PE 启动生命周期、DX12 宿主说明以及可逆部署
- [离线核心契约](core/README.md)：会话所有权、核心内部结构、异常隔离、DX12 覆盖层宿主以及 `vise_core.dll` 运行时
- [离线测试宿主与 DX12 测试夹具](hosts/README.md)：运行 CTest、诊断夹具、覆盖层/虚表测试以及 DX12 窗口
- [Luau 插件与 Windows 演示指南](plugins/luau/README.md)：快速上手、热重载语义、`WAIT` 限制以及外部 SDK 构建
- [离线发布检查清单](docs/offline-release-checklist.md)：Windows x64 候选发布包的验证步骤
- [贡献指南](CONTRIBUTING.md)：本地开发工作流、编码规则以及 Pull Request 检查清单

---

## 致谢与法律声明

- **reditec**（[SparkIV](https://github.com/reditec/SparkIV) 与 [OpenRage](https://github.com/reditec/openrage)，MIT 许可）：奠定了 GTA VI `1.0.2.1` Native 处理器的基础开源研究与 RVA 表，结合 VISE 的 x64 反汇编验证使用。
- **zexrox**（[vise-forge](https://github.com/zexrox/vise-forge)，MIT 许可，以及 [vehicle-forge](https://github.com/zexrox/vehicle-forge)）：原生扩展载具启动 VFS、探测与生成的架构已并入 VISE 上游。详见 [Vehicle Forge 扩展载具](docs/vehicle-addons.md)。
- **ragetools**（[vi-natives](https://github.com/ragetools/vi-natives) 与 [rage.tools](https://rage.tools/#/gta6/natives)）：权威的 GTA VI Native 命名对齐、命名空间以及置信度元数据，同步覆盖全部 6,829 个经二进制验证的 `1.0.2.1` 处理器。
- **DeadlineEm**（[RAGE-Tools](https://github.com/Deadlineem/RAGE-Tools) 与 [ragetools.stt.to](https://ragetools.stt.to/)）：创建了最初的 RAGE-Tools 项目以及早期公开的 GTA VI Native 列表，与 [`ragetools/vi-natives`](https://github.com/ragetools/vi-natives) 同源并行发展。
- **ikt32**（[GTAVMenuBase](https://github.com/ikt32/GTAVMenuBase)，MIT 许可）：经典的 GTA 交互菜单布局比例与交互设计，为 VISE 净室重实现的 [`vise-menu.asi`](plugins/vise-menu/) 渲染器提供了灵感。
- **ACDevkit**（[Kerosene](https://github.com/ACDevkit/Kerosene) 与 [ViceHook](https://github.com/ACDevkit/ViceHook)，MIT 许可）：基于 TLS 任务令牌的异步 NPC 生成模式为 VISE 的无崩溃 NPC 模型替换提供了参考，训练与健身等级和沙盒玩具也在 MIT 许可下移植进了 VISE 菜单。
- **joeplenty**（[menyoo-dx12](https://github.com/joeplenty/menyoo-dx12)，MIT 许可）：实时 `g_ObjectPool`（`0x0ABBE2E8`）AABB 人物比例道具筛选参考，用于道具生成器。
- **shyncf-source**（[gta6-runtime-hashes](https://github.com/shyncf-source/gta6-runtime-hashes)）：Leonida 世界兴趣点/商店、标签哈希的实时 1.0.2.1 运行时内存数据，以及 742 个经注册表验证的 NPC 场景，已集成进 VISE 菜单的世界兴趣点与场景目录（显示标签解析自 `1.0.2.1` 文本表中的官方 `en-US` 文本）。
- **ApolloVulpez**（[QuicksilverVI](https://github.com/ApolloVulpez/QuicksilverVI)，MIT 许可）：经二进制验证的 `1.0.2.1` 物理积分器、接触求解器、旋转回退、碰撞体速度上限以及动画时间步长 Hook，为 VISE 菜单的引擎原生快速奔跑（Fast Run）提供支持。
- **Dear ImGui**（[ocornut/imgui](https://github.com/ocornut/imgui)，MIT 许可）与 **Luau**（[luau-lang/luau](https://github.com/luau-lang/luau)，MIT 许可）：内嵌 UI 渲染与沙箱脚本运行时。
- **社区**：欢迎加入官方 [VISE Fluxer 服务器](https://fluxer.gg/qVj9nZUv)，获取支持、演示脚本和版本更新。
- VISE 严格为**离线单人模式使用**而构建，遵循 [MIT 许可证](LICENSE) 开源。本仓库不包含任何游戏二进制文件、资源、内存转储、密钥或官方兼容层。你必须拥有游戏的正版授权副本。

---

## 支持开发

VISE 基于 MIT 许可证免费开源。如果你愿意支持后续开发，欢迎自愿进行加密货币捐赠：

- **USDT（BEP-20 / BNB Smart Chain）：** `0x27B959eFc6901b918d0Dd203A33DbeE77a98B44F`