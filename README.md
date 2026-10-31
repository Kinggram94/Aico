# Aico

> 本地优先的 AI 创作工作台：一个窗口同时管住 ComfyUI、本地大模型和声音模型，谁要出活谁拿显存；人在外面用手机点一下技能，家里那台电脑就开始画图、配音。

![Aico 首页](docs/manual/screenshots/hero-home.webp)

当前版本：**1.5** ｜ 平台：Windows 10 / 11 x64 ｜ 完整文档：[Aico 1.5 使用说明书](docs/manual/Aico-1.5-使用说明书.md)

---

## 为什么用它

- **模型自己带，隐私自己守**：Aico 不内置任何权重，也不上传任何内容；断网照样聊天（本地模型）、出图（本地 ComfyUI）、配音（本地引擎）。
- **三个引擎一个管家**：ComfyUI、本地大模型、音坊 TTS 统一启停、统一看状态、统一清理日志与缓存。
- **显存自动排队**：生图时大模型和音坊主动让位，图一出完大模型又自动回来接着聊，不用手动切来切去。
- **手机就是遥控器**：首页右上角扫个码，配对完成，出门也能发指令、看进度、收结果。
- **技能一键复用**：提示词、参数、工作流打包存成技能，下次一句话（或一下手指）直接开跑。

---

## 界面与功能

### 主界面

左侧选工作区，中间干活；顶栏只放窗口控制和直达手机的入口，其余都收进设置。侧栏分三段：创作入口（新对话 / 搜索 / Agent / 技能 / 模型 / 画布 / 音坊）、工作区（项目 / 资产 / 图库）、会话列表。

![主界面地图](docs/manual/screenshots/detail-sidebar.webp)

### 聊天与 Agent

输入框一行放下全部关键开关：项目归属、Agent 角色、`@` 引用资产、附件、执行权限、模型选择。回复支持 Markdown、图片卡片、继续创作、朗读。

![聊天与消息](docs/manual/screenshots/chat-thread.webp)

Agent 是「会动手」的对话：读文件、调工作流、跑命令、装节点，需要拍板时停下来。三档权限——每次询问 / 自动执行 / 完全访问，高影响工具默认必须确认。

![Agent 与工具](docs/manual/screenshots/agent.webp)

### 技能库

把稳定的做法固化成模板（提示词结构、参数、步骤），对话里输入 `/` 即可调用。写分镜、控风格、跑流程，一次调用顶十次追问。

![技能库](docs/manual/screenshots/skills.webp)

### 模型与本地运行时

在线 Provider 与本地运行时统一在一个下拉框里。本地支持 llama.cpp / Ninfer / KVMem 三种引擎，导入 `.gguf` / `.ninfer` 即可；启动后自动注册为对话 Provider，空闲到点自动卸载，再发消息时按上次配置自动拉起。

![模型与本地运行时](docs/manual/screenshots/models.webp)

### 画布与 ComfyUI

内嵌 ComfyUI：左边是引擎状态与启停，右边是真实工作流画布。对话里说一句「生成一张图」，Aico 会按角色（文生图 / 视频 / 放大修复 / 改图编辑）自动挑工作流，结果同时回到对话与图库。

![画布与 ComfyUI](docs/manual/screenshots/canvas.webp)

### 音坊

外置 Breeze 引擎，五个页签覆盖从设计到管理：声音设计、声音克隆、声音指导、声音变换、声音库。支持上传视频截取片段做参考音频，作品可一键加入资产库，聊天回复也能直接朗读。

![音坊](docs/manual/screenshots/audio.webp)

### 项目 · 资产 · 图库

项目管上下文，资产管要留下的东西，图库直接索引 ComfyUI 输出目录。图库支持多选批量入资产、批量删除，以及两张图的擦除式对比。

![图片对比](docs/manual/screenshots/gallery-compare.webp)

### 手机连接

首页右上角「手机连接」直接弹出远程面板：局域网 / 公网隧道切换、带令牌的地址、二维码、临时配对码与倒计时。手机扫码即可接管这台电脑的会话与生成。

![手机连接](docs/manual/screenshots/phone-connect.webp)

### 设置全景

通用 / 外观 / 模型 / 性能 / Agent / 画布 / 音坊 / MCP / 远程 / 数据 / 用量 / 关于，共 12 页。

![设置全景](docs/manual/screenshots/set-general.webp)

---

## 资源调度（可选，默认关闭）

打开「设置 → 性能」的总开关后，按固定优先级让位：

| 优先级 | 任务 | 行为 |
| --- | --- | --- |
| 1（最高） | ComfyUI 生成 | 直接卸载音坊、停止本地大模型，显存全部让出来 |
| 2 | 本地大模型 | 启动或推理时清理音坊；ComfyUI 空闲则 `/free`，有任务则等待 |
| 3（最低） | 音坊 | ComfyUI 正在跑时拒绝启动；显存不足时提示先停大模型 |

「一键优化」纯本地扫描显卡、显存、内存与首选模型体积，写入参考预算、安全余量、空闲卸载时间与缺失的启动参数——不联网、不读云端、不改你的模型预设。

---

## 快捷键与端口

| 快捷键 | 作用 |
| --- | --- |
| `Ctrl + N` | 新建对话 |
| `Ctrl + K` | 全局搜索 |
| `Ctrl + B` | 显示 / 收起侧栏 |
| `Ctrl + ,` | 打开设置 |
| `Esc` | 关闭搜索与弹窗 |

`F5` / `Ctrl + R` 被刻意屏蔽，误触不会刷新界面丢掉正在编辑的内容。

| 服务 | 默认端口 |
| --- | --- |
| ComfyUI | 8188 |
| ComfyUI MCP | 9100 |
| Breeze 音坊 | 8630 |
| Aico 远程 | 4318 |

---

## 开发

```bash
pnpm install
pnpm dev
pnpm build          # tsc --noEmit + vite build
pnpm lint:lines
cargo test --manifest-path src-tauri/Cargo.toml --lib
pnpm tauri build    # NSIS 安装包
```

安装包输出：`src-tauri/target/release/bundle/nsis/Aico_1.5.0_x64-setup.exe`。

## 数据与隐私

- 数据目录：`%LOCALAPPDATA%\com.aico.desktop`（旧 `com.koder.desktop` 首次启动自动迁移）。
- API Key 用 Windows DPAPI 加密后落盘；每日自动备份配置、会话与技能，保留 7 份，不含附件。
- 卸载只移除程序本体，数据目录保留。

---

## 交流

- 交流学习群：**@1130548062**（关于页肥鱼图标下方也有）
- 默认内置壁纸来自 **@是古手梨花sama**，可在「设置 → 外观 → 首页背景 → 自定义」换成自己的图。
