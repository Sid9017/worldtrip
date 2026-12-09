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

「新的旅程」在真实陆地上随机出生，附近有太阳石和驿站。「继续旅程」读取自由探索存档。`src/puzzle/canal.rs` 保留了通用水渠机关，等待章节地点接入。

## 地图真实性

全球底图来自公有领域 Natural Earth 的 1:10,000,000 陆地、小岛、湖泊和河流矢量数据。`tools/worldgen/src/main.rs` 将它们转换为 16384 × 6912 格的等距圆柱地图，覆盖北纬 80° 至南纬 72°，东西接缝相连。赤道附近每格约 2.45 公里。经纬网决定位置，羊皮纸和墨线决定画法。林地、沙漠和冰雪当前按纬度与噪声生成，山形属于示意笔触。查看或重建底图见 [README 的地图章节](../README.md#the-world-map)。

`assets/world/terrain.bin` 按 64 × 64 格分块并用 LZ4 压缩，经 Git LFS 分发，普通开发可直接使用。浏览器样稿自带 `geo.js`，含基于 Natural Earth 的长江下游示意图与标题用的低精度世界轮廓。

## 分块开雾：实现与验收

**目标观感**是白纸上先后出现几块局部墨迹，每块向周围洇开，相邻墨块最终接成完整地图。横向移动时出现整排竖条推进，即判为失败。

`World::reveal` 仍只把新探索格写入逐格位图，`fog.bin` 格式不变。表现层 `Spread` 在每 4 × 4 格内放一个位置与出墨节拍由世界坐标决定的墨心。每个新格取附近墨滴中最先到达的时刻，因此墨迹能跨过分组和 64 × 64 地形块边界。GPU 与 CPU 回退读取同一张显影深度图。停下后墨迹继续洇开，折返或读档不会重播已探索格。

桌面复查使用 `ink-walk` 固定路线：前 4 秒向东，随后 3 秒斜走，停 3 秒，再沿斜线折返。以下示例截取横走中的一帧；改 `WORLDTRIP_AT` 可检查其他时刻，加 `WORLDTRIP_CPU_FOG=1` 可对照同一帧的回退渲染。

```bash
WORLDTRIP_SCENE=ink-walk WORLDTRIP_SEED=18 WORLDTRIP_AT=3 WORLDTRIP_CAPTURE=ink-walk.png cargo run --locked --release --bin worldtrip
```

种子 `18` 的出生点在草原，斜走段会跨过 64 格地形块的边界。可改用 `ink-ride` 检查同一路线的骑行蹄印。验收重点：横走时多个墨心先后显现，斜走跨块没有直线接缝，停下能自然收尾，折返时远处仍是素纸。R36S 需另查实机帧耗时和小字号可读性。

macOS 世界画面支持左键点选可达地点，再点会改道，键盘或摇杆立即接管。地图册不再保存红色虚线；世界画面的印迹按实际移动距离采样，停下也会渐隐。当前可玩的两种是步行脚印和骏马蹄印；未来车船在 `assets/data/recipes.tsv` 的 `track` 列选择 `wheels` 或 `wake`，不必修改绘制代码。

## 中国篇

标题菜单的「第一章：中国」进入五个时代的 109 件事件。事件的年份、地点与人物身份、剧情与结局分别由 `assets/data/china-events.tsv`、`china-places.tsv` 和 `china-stories.tsv` 按同一事件编号关联。史实在结局和游记中可查。机关、逃生、补给和旅程采用共用玩法，故事卡使用做旧线稿。

五张 `assets/world/china/` 底图使用 Natural Earth 公开数据生成，局部格长 0.5 公里。`src/china/route.rs` 记录生成范围和投影。图册以时代筛选点位，同一区域的地形跨世共用。逃生与送达使用地标附近的短路线。中国篇在每次结局及换场时写入 `china.txt`，退出重进会回到最近的事件检查点。死亡会立即写入结局，下一世保留游记和残图。

## 本次验证记录

原型基线在 macOS 上通过 21 项测试。分块开雾与点击行走版本在 macOS 上通过 `cargo test --locked --workspace`（31 项）、`cargo clippy --locked --workspace --all-targets -- -D warnings` 和桌面构建。新增检查覆盖横向多墨心、跨块与经度接缝、停下与读档折返、点击寻路与手动接管，以及行迹采样、换乘和渐隐。本次运行环境无法打开 raylib 图形窗口，默认渲染和 CPU 回退均未取得对照帧；鼠标实点、最终动态观感、完整时长和 R36S 帧耗时仍待实机验收。
