![GlassClip 炭黑主题下的剪贴板，青绿色光纹穿过 HyperGlass 玻璃层](docs/images/glassclip.webp)

# GlassClip

**2.0.0 全面迁移至 Rust + GPUI**，从历史列表、搜索到图文预览和设置，整个界面均由 GPUI 原生绘制。

为 Windows 10 / 11 x64 设计的便携剪贴板管理器。按 <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>V</kbd> 找回曾经复制的文字、截图和文件内容，双击就能粘贴到刚才的窗口。历史保存在本机，重启后仍可搜索。

[快速开始](#快速开始) · [窗口材质](#窗口材质) · [使用指南](docs/guide.md) · [数据与隐私](#数据与隐私) · [从源码构建](#从源码构建)
> 喜欢Glass项目的朋友，恳请帮忙右上角点个Star，感谢🙏

## 快速开始

1. 从 **[Releases](https://github.com/Evelynn226/GlassClip/releases)** 下载 Windows x64 便携包（如 `GlassClip-2.0.0-Windows-x64.zip`），或[自行构建](#从源码构建)。解压到可写目录，运行 `GlassClip.exe`。
2. 复制一段文字，再截一张图。GlassClip 从启动后的第一次复制开始记录，不会导入 Windows 已有的剪贴板历史。
3. 在编辑器里放好光标，按 <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>V</kbd> 呼出面板，双击刚才复制的文字。GlassClip 会切回编辑器并发送一次 <kbd>Ctrl</kbd> + <kbd>V</kbd>。

| 操作 | 用法 |
| --- | --- |
| 呼出或隐藏 | 按 `Ctrl + Alt + V` 切换显示和隐藏，可在设置中更换快捷键。单击托盘图标也能打开面板 |
| 搜索与筛选 | 按 `Ctrl + F` 搜正文或原文件名，按文本、图片、收藏筛选 |
| 只复制 | 单击条目，或用 `↑` / `↓` 选中后按 `Enter` |
| 直接粘贴 | 双击条目。若目标窗口无法接收模拟按键，切回后手动粘贴 |
| 暂停记录 | 点击左下角的「正在记录」。暂停仅在本次运行中有效 |
| 检查更新 | 默认在启动时检查 GitHub 正式版，持续运行时每 24 小时检查一次。可在设置中关闭自动检查或手动检查 |

## 窗口材质

在 **设置 → 外观 → 窗口材质** 选择 HyperGlass 或亚克力。两种材质各自保留一组参数，切换时可以直接预览。「恢复默认」只重置当前材质，点击「保存设置」后生效。

### HyperGlass 实时桌面折射

把窗口拖过一张带线条的壁纸，留意窗口边缘。线条在边缘弯折，进入面板后逐渐变柔和。GlassClip 使用 [rf-glass](https://github.com/gelenmedya/rustyfiles/tree/63fc05072b71a05a74ba8441cfd3857201500262/crates/rf-glass) 在本机处理窗口背后的桌面画面，隐藏时暂停绘制，保留渲染设备。再次唤出时会请求新画面，省去每次重建引擎的开销。

![同一段光纹在三组参数下的局部对比。左图关闭折射，中图增加折射，右图再提高磨砂度](docs/images/refraction.webp)

三张图截取了同一位置的玻璃底层，饱和度均为 58%。从左到中只增加折射度，从中到右只增加磨砂度。你可以在 **设置 → 外观** 拖动滑块实时预览，然后点击「保存设置」。

| 参数 | 默认值 | 调高后的效果 |
| --- | ---: | --- |
| 磨砂度 | 58% | 柔化背景细节，让文字更容易辨认 |
| 折射度 | 58% | 加大窗口边缘的弯折幅度 |
| 饱和度 | 44% | 增强透过玻璃的背景色彩 |

### 亚克力

亚克力使用 Windows 原生模糊，无需采集桌面。拖动**透明度**改变底色透光程度，用**色调**选择颜色，再用**饱和度**调整浓淡。初始值分别为 54%、160° 和 14%。将饱和度调到 0% 可得到中性灰。系统关闭透明效果时，背景可能呈现为实色。

![左侧为炭黑主题的历史列表，右侧为浅色主题的外观设置和三个玻璃滑块](docs/images/interface.webp)

*默认使用 HyperGlass 和炭黑主题，也可以切换为浅色或跟随 Windows。界面图使用 GPUI 预览版和示例数据，折射对比图由玻璃引擎离屏渲染。*

## 文件与历史

- **复制文件就能取用内容。** 在资源管理器里同时复制 `流光.avif` 和 `theme.json`，历史里会分别出现图片和 JSON 源码。原文件名可以搜索，仍可在资源管理器里正常粘贴文件。
- **按需限制导入。** 支持 PNG、JPG、AVIF、WebP 等图片，以及 TXT、Markdown、HTML、JSON 和常见代码文件。图片与文档可分别关闭。文档默认每个最多 2 MB，可设为 0.1–16 MB，超限只跳过该文件。
- **按条数或天数清理。** 默认保留最近 200 条，可改为 1–10,000 条或 1–3,650 天。重复内容移到最前。**收藏也会按规则清理**，重要内容请另存。
- **记住工作习惯。** 窗口宽高自动保存，支持置顶。开启「开机静默启动」后，登录 Windows 时只在托盘运行。

## 数据与隐私

历史与设置存放在程序旁的 `data/history.db`。文本、图片、文件名、预览与缩略图由 Windows DPAPI 按当前用户加密。时间、尺寸、字数、收藏状态和设置等元数据未加密。同一账户下运行的程序仍可能解密内容。

> [!IMPORTANT]
> 便携程序可以移动，加密历史通常只能在原电脑和原 Windows 账户下读取。升级前请退出程序并备份整个目录，保留 `data`。复制密码、密钥或验证码前，建议先暂停记录。

玻璃渲染使用的桌面画面不会保存、上传或加入历史。部分系统在截图、录屏或共享屏幕时会隐藏 GlassClip。若渲染暂不可用，面板会显示可读的底色，下次打开时重试。

查看[完整使用指南](docs/guide.md)，了解文件格式、快捷键冲突。

## 🎉同类轻量级Rust重写软件（完善中）
- 🌟 [GlassImage](https://github.com/Evelynn226/GlassImage) 全能图片查看器
- 🌟 [GlassReader](https://github.com/Evelynn226/GlassReader) PDF、MD、EPUB三合一阅读器
- 🌟 [GlassPlayer](https://github.com/Evelynn226/GlassPlayer) 现代视频播放器
- [GlassClip](https://github.com/Evelynn226/GlassClip) 剪贴板 
- [GlassZip](https://github.com/Evelynn226/GlassZip) 解压缩软件 
- [GlassPulse](https://github.com/Evelynn226/GlassPulse) 性能监控浮窗
- [GlassNote](https://github.com/Evelynn226/GlassNote) 文本代码编辑器

## 😊Glass系列产品小Q&A
<details>
<summary>📌为什么要做Glass？</summary>

> 作为一个注重视觉设计的人，我过去常年使用 Mac 系统。随着 AI 技术的发展，我逐渐转向了 Windows 平台。但习惯了苹果简洁、优雅的设计美学后，总觉得 Windows 上很难找到一款真正符合自己审美的软件。
于是，我决定亲自动手，打造一款自己喜欢的软件。
特别感谢 [Rustyfiles](https://github.com/gelenmedya/rustyfiles)，为本项目提供了宝贵的开发灵感。

</details>

<details>
<summary>📌会不会做全平台？</summary>

> 项目最初只是为了满足自己的使用需求，因此暂时不会投入额外精力进行跨平台适配或兼容性测试。
目前，所有项目均基于我自己的使用环境进行开发和测试：Windows 11 最新版本、NVIDIA 40系显卡，以及 4K 160Hz HDR 显示器。

</details>

<details>
<summary>📌用什么工具写的？</summary>

> 设计方面，所有产品均由我绘制原型图；开发方面，则采用 O&A 两家顶尖商业大模型协同完成编写，结合各自的优势进行开发与优化。

</details>

<details>
<summary>📌后续计划？</summary>

> 目前，我的个人电脑已经全面换装 Glass 系列产品。现有产品在后续修复一些小 Bug 后，便会进入相对稳定的维护阶段。除非有特别值得加入的新功能，否则不会再进行大规模更新。如果有好的功能建议，欢迎通过 Issues 提出。当然，这并不意味着 Glass 系列就此停下脚步，未来也有可能推出全新的 Glass 系列产品。

</details>

## 从源码构建

在 Windows x64 上准备 Rust MSVC 工具链（本次使用 1.100.1）、Visual Studio C++ 生成工具和 Windows SDK。在仓库根目录运行 PowerShell 命令。

```powershell
.\build.ps1
```

脚本会执行 Rust 测试并生成 `target\release\GlassClip.exe`。构建 AVIF 支持需要 NASM，脚本会在本机缺少 NASM 时下载固定版本并校验 SHA-256。首次构建需要联网获取 GPUI 和 rf-glass 等依赖。

Rust 负责[窗口与系统集成](src/native.rs)、[剪贴板监听](src/worker.rs)和[本地存储](src/store.rs)。[界面绘制](src/view.rs)和[交互](src/controls.rs)使用 GPUI，图形渲染由 Direct3D 11 完成。

## 致谢

原生界面和 Windows 亚克力效果通过 [GPUI 的 Windows 分支](https://github.com/gelenmedya/rf-gpui/tree/49ca46f4a5729db2d66ed6e9b6d2d399288f1084) 实现。

HyperGlass 使用 [RustyFiles 的 rf-glass 引擎](https://github.com/gelenmedya/rustyfiles/tree/63fc05072b71a05a74ba8441cfd3857201500262/crates/rf-glass)。该组件采用 [MIT 许可证](https://github.com/gelenmedya/rustyfiles/blob/63fc05072b71a05a74ba8441cfd3857201500262/LICENSE)。[玻璃着色器](https://github.com/gelenmedya/rustyfiles/blob/63fc05072b71a05a74ba8441cfd3857201500262/crates/rf-glass/src/glass.hlsl)的光学模型参考了 Ivan Tomac 的 `tomacco/amazing-glass`。
