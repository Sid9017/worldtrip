# 墨游天下 · 开发交接

2026-11-25。换机从 `dev/parchment` 分支继续。分支包含 Rust 游戏、世界地形包、字体及许可、完整设计和选定的羊皮纸样稿。原型基线为 `c863a03`。

## 在另一台机器运行

桌面开发需要 Rust 1.88 或更新版本、CMake、C/C++ 工具链、libclang 和 Git LFS。macOS 可使用 Xcode Command Line Tools。运行下列命令时请使用有权读取仓库的 GitHub 账号。

```bash
git lfs install
```

```bash
git clone --branch dev/parchment --single-branch https://github.com/Sid9017/worldtrip.git
```

```bash
cd worldtrip
```

```bash
git lfs pull
```

```bash
cargo test --locked --workspace
```

```bash
cargo run --locked --release --bin worldtrip
```

如果只想看美术，直接用浏览器打开[羊皮纸三屏样稿](mockups/parchment.html)。地图、脚本、字体都随仓库提供。[静态效果图](mockups/shots/parchment.png)适合快速对照。实际按键见 [README](../README.md)。游戏存档默认在运行目录的 `save/`，换机续玩旧旅程时单独复制整个存档目录。

## 已实现到哪里

| 系统 | 当前可用 | 接手入口 |
|---|---|---|
| 探索 | 真实陆地随机出生、摇杆力度移动、海岸碰撞、镜头跟随和探索进度存取 | `src/world/{travel,map,fog,mod}.rs` |
| 表现 | 640×480 羊皮纸地图、海岸线、纸纹、湿墨边缘、GPU 与 CPU 绘制路径 | `src/ink.rs`、`src/art.rs`、`src/screens.rs` |
| 玩法 | 太阳石转环解谜、一次性材料奖励、工坊召马、上下马、点亮传送点和从地图册返回 | `src/puzzle/sunstone.rs`、`src/app.rs`、`assets/data/*.tsv` |
| 桌面与掌机 | 桌面运行和截图入口、Gizlet 清单、evdev 输入及打包脚本 | `src/main.rs`、`gizlet.toml`、`scripts/package.sh` |

HTML 中的那不勒斯水渠拼图是美术与交互参考。Rust 里的可玩谜题是太阳石。开局目前在约北纬 66° 至南纬 50° 之间筛选可行走且地块相连的陆地，随后在附近布置示范谜点和传送点。按大洲抽样、按史实经纬度布点和验证各出生区解锁路线，是后续内容工作。

## 地图真实性

全球底图来自公有领域 Natural Earth 的 1:10,000,000 陆地、小岛、湖泊和河流矢量数据。`tools/worldgen/src/main.rs` 将它们转换为 16384 × 6912 格的等距圆柱地图，覆盖北纬 80° 至南纬 72°，东西接缝相连。赤道附近每格约 2.45 公里。经纬网决定位置，羊皮纸和墨线决定画法。林地、沙漠和冰雪当前按纬度与噪声生成，山形属于示意笔触。查看或重建底图见 [README 的地图章节](../README.md#the-world-map)。

`assets/world/terrain.bin` 按 64 × 64 格分块并用 LZ4 压缩，经 Git LFS 分发，普通开发可直接使用。浏览器样稿自带 `geo.js`，含那不勒斯湾局部与标题用的低精度世界轮廓。

## 接下来先做分块开雾

**目标观感**是白纸上先后出现几块局部墨迹，每块向周围洇开，相邻墨块最终接成完整地图。横向移动时出现整排竖条推进，即判为失败。

1. 固定 `WORLDTRIP_SEED` 录下现状。当前 `World::reveal` 调用 `Fog::reveal_disc` 记录探索格，再由 `Spread::add` 按距离安排显影。检查持续横走、斜走、停下和折返时的边缘形状。
2. 保留逐格探索位图与 `fog.bin` 兼容性。在表现层按世界坐标为相邻新格分组，每组设置稳定的局部墨心、启动时刻和短暂晕染时间。GPU 与 CPU 回退共用分组和时间。64 × 64 的地形存储块用于加载，屏内的美术墨块要小得多。
3. 用同一种子分别运行默认渲染和 `WORLDTRIP_CPU_FOG=1`。验收时应看到横走时出现多个局部墨心，斜走跨数据块时无直线接缝，停下后已触发的墨块自然收尾。折返及读档后已探索区域保持显现，远处素纸保留。最后在 R36S 上检查实际帧耗时和小字号可读性。

## 后续内容里程碑

- 打通一个带真实坐标的文化区，验证从步行发现古迹、图形解谜、获得材料到召唤坐骑或建造载具的完整流程，记录实际游玩时长。
- 扩展到需要跨水域的第二个文化区，验证海豚或船的地形权限、往返传送和存档兼容性。
- 以试玩数据校准完整版的 **144 小时目标**。设计预算为普通谜点 720 个、奇观 84 个、传送点 120 个、材料 36 种、坐骑与载具 16 种，分布在 48 个文化区。详情见[完整游戏设计](../DESIGN.md)。

## 本次验证记录

在 macOS 上执行 `cargo test --locked --workspace`，21 项测试通过，覆盖真实坐标陆海判断、海岸碰撞、出生点、雾存档、解谜奖励、召马与传送。`cargo clippy --locked --workspace --all-targets` 通过。可用 `WORLDTRIP_SCENE=reveal` 搭配 `WORLDTRIP_CAPTURE` 导出同一种子的对照帧。分块开雾的动态观感、完整时长及 R36S 实机性能待验收。
