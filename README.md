# Edge · Rust（edge-rs）

用 Rust 重构的 Edge 风格桌面浏览器外壳：窗口、标签页、导航、历史、收藏、设置、会话恢复等全部由 Rust 实现，网页渲染交给系统自带的 WebView2（Chromium 内核）。界面用 HTML/CSS 写成 Edge 风格，通过 IPC 与 Rust 核心通信。

## 功能

- **多标签页**：新建 / 切换 / 关闭、标签标题、加载动画、真实 favicon、**拖拽重排**、**右键菜单**（关闭 / 关闭其他 / 关闭右侧 / 复制链接）
- **标签页布局**：设置里可切换 **顶部横排** 与 **左侧竖排**（竖排时侧栏占满左侧，网页内容自动右移）
- **导航**：后退 / 前进 / 刷新 / 停止 / 主页，独立的前进后退栈
- **地址栏**：自动识别网址（补全 `https://`）或关键词搜索，支持多搜索引擎（Bing / 百度 / Google / DuckDuckGo / B 站 / GitHub）；输入时弹出 **毛玻璃建议浮层**（历史记录 + 收藏 + 搜索），`↑`/`↓` 选择、`Enter` 打开、`Esc` 关闭
- **页内查找**：`Ctrl+F` 打开查找浮层，`Enter` 下一个、`Shift+Enter` 上一个
- **页面缩放**：`Ctrl+加号 / 减号 / 0`，地址栏右侧显示当前百分比徽标
- **新标签页**：毛玻璃搜索框（Bing）+ 常用站点快捷入口
- **历史记录**：自动记录（上限 500 条），支持关键词筛选、单条删除或清空
- **收藏夹**：地址栏星标一键收藏，支持当前页 / 新标签页打开、筛选、删除；**收藏夹栏**（工具栏下方，带 favicon，设置里可关闭）；**从 Edge / Chrome 导入书签**（读取 `Bookmarks` 文件并去重）
- **下载**：接管 WebView2 下载（默认保存到系统"下载"文件夹），记录文件名、大小、路径和状态；下载中会实时刷新已接收大小并显示进度条；支持打开文件、定位到所在文件夹、删除 / 清空记录
- **多窗口**：菜单 → 新建窗口，每个窗口有独立的标签页与界面；关掉一个窗口不影响其他窗口，全部关掉才退出
- **阅读模式**：菜单 / 右键菜单 → 阅读模式，提取文章正文重新排版（衬线正文、可调字号 A- / A+、退出阅读），按 Esc 或「退出阅读」关闭
- **翻译此页**：菜单 / 右键菜单 → 翻译此页，按段落调用 MyMemory 翻译（英→中），译完可再点一次还原原文（需要外网能访问 api.mymemory.translated.net）
- **整页截图**：菜单 / 右键菜单 → 整页截图，自动滚动拼接整页画面并保存为 PNG 到 `图片\Edge-Rust-Screenshots`，完成后弹出提示路径
- **更多菜单 / 右键菜单**：独立浮层 WebView 覆盖在网页上方，不遮挡、不打断当前页面；网页空白处右键也有自定义菜单（后退 / 前进 / 刷新 / 复制 / 全选 / 阅读模式 / 翻译此页 / 整页截图 / 开发者工具，链接上多了新标签页打开与复制链接）
- **无痕标签页**：菜单 → 新建无痕标签页，标签带 🕶 标记，使用 WebView2 InPrivate（不写入会话记录）
- **扩展**：菜单 → 扩展，可把解压后的 Chrome / Edge 扩展（含 `manifest.json`）加载进浏览器，存放于 `%APPDATA%\edge-rs\extensions`，启动时自动挂到所有标签页；面板里可加载、启用 / 禁用、移除、打开扩展目录（禁用会把扩展目录移到 `extensions-disabled`，变更后重启生效）
- **内置分流代理**（默认关闭直连）：Rust 实现的本机 HTTP 代理（`127.0.0.1:随机端口`），所有 WebView2 流量都走它。自动模式下按域名分流：`.cn`、常见国内站点/域名直连；其他域名通过上游代理用 HTTP CONNECT 隧道转发；上游不可达时自动退回直连。设置里可切换 自动分流 / 全局代理 / 全部直连，并可修改上游代理地址
- **设置**：搜索引擎、主页、启动时恢复标签页、显示收藏夹栏、标签页布局、界面主题（深色 / 浅色 / 跟随系统）、代理模式与上游地址，并列出快捷键表
- **会话恢复**：每次标签变化都会保存当前打开的标签页，下次启动恢复
- **弹窗处理**：`target=_blank` / `window.open` 在当前窗口新建标签页打开
- **开发者工具**：菜单或右键菜单里打开当前页面的 DevTools
- **无边框窗口**：去掉系统标题栏，标签栏右侧自带最小化 / 最大化 / 关闭按钮；拖动标签栏空白处移动窗口，双击空白处最大化/还原
- **持久化**：`%APPDATA%\edge-rs\state.json`
- **LinkSwift 直链助手**（内置注入）：启动时读取 `E:\edge-addons\LinkSwift\（改）网盘直链下载助手.user.js` 的 `// @match` 规则生成匹配列表，在每个匹配的网盘页面（百度/夸克/阿里/123/迅雷/天翼/移动/UC 等）通过 WebView2 初始化脚本注入 GM shim + jQuery / SweetAlert2 / md5 + 用户脚本本体，注入在 `DOMContentLoaded` 后执行
- **Microsoft 账户登录与同步**：设置 →「Microsoft 账户」→「使用 Microsoft 账户登录」，采用 OAuth 2.0 设备码流程（在 `https://www.microsoft.com/link` 输入面板显示的 6~8 位代码；会自动打开该页面）。登录后把收藏夹 + 历史记录（合并去重）同步到 OneDrive 应用文件夹的 `edge-rs-sync.json`（Microsoft Graph `Files.ReadWrite`，`src/account.rs` 用 PowerShell `Invoke-WebRequest` 发请求），支持「立即同步」「退出登录」，令牌存于 `state.json` 并自动刷新。地址：`%APPDATA%\edge-rs\state.json` 的 `account` 字段。
- **下载浮层 / 历史页面（Edge 风格）**：下载面板改为工具栏右下角的窄浮层（430px），文件类型色块图标 + 文件名 + 「打开文件 · 在文件夹中显示」，悬停显示 ✕，右上角有「打开下载文件夹」「清空记录」；历史改为整页布局（居中 980px），日期分组 + 搜索框 + 圆形首字母 + 标题/域名/时间，悬停显示 ✕ 删除。
- **打印 / 另存为 PDF**：`Ctrl+P` 或菜单/右键 → 打印…，调起系统打印对话框（WebView2 `ShowPrintUI`）；菜单「另存为 PDF…」用 `PrintToPdf` 导出到指定文件。
- **跟踪防护**：内置代理按域名拦截常见广告/追踪域名（doubleclick、google-analytics、criteo、taboola、facebook pixel 等 80+ 后缀），设置里可开关，面板显示「已拦截 N 次」。
- **历史记录分组与导出**：历史按「今天 / 昨天 / 日期+星期」分组；历史与收藏夹都可导出为 HTML 到桌面。
- **新标签页音乐入口**：快捷入口的「百度」替换为「音乐」，指向本地音云播放器 `http://127.0.0.1:19527/`（yinyun-lxserver，源码在 `E:\edge-addons\yinyun-lxserver`，需先 `node index.js` 启动）

## 外部插件接入

| 插件 | 位置 | 接入方式 |
| --- | --- | --- |
| yinyun-lxserver（音乐） | `E:\edge-addons\yinyun-lxserver` | 独立 Node 服务，监听 `19527`；新标签页「音乐」快捷入口直达其 Web 播放器 |

- **音云空闲自动退出**：`server/server/server.js` 每次请求重置空闲计时，超过 `YINYUN_IDLE_MINUTES`（默认 10 分钟）无请求即 `process.exit(0)`，释放占用的内存；浏览器启动时（`main()` 里 `ensure_yinyun()`）以及任何导航到 `127.0.0.1:19527` 时（`navigation_handler` / `create_tab` / `navigate_tab` 里的 `ensure_yinyun_wait()`）都会检测端口并在未运行时重新拉起。
| LinkSwift（网盘直链） | `E:\edge-addons\LinkSwift` | `src/main.rs` 的 `linkswift_script()` 拼装 `ui/linkswift_prelude.js` + `vendor/*` + 用户脚本，`with_initialization_script` 注入到每个标签页；缺失文件时静默跳过 |

## 快捷键

| 快捷键                              | 作用                |
| -------------------------------- | ----------------- |
| `Ctrl+T` / `Ctrl+Shift+T`        | 新建标签页 / 恢复刚关闭的标签页 |
| `Ctrl+W`                         | 关闭当前标签页           |
| `Ctrl+Tab` / `Ctrl+Shift+Tab`    | 下一个 / 上一个标签页      |
| `Ctrl+1` ~ `Ctrl+9`              | 切换到第 N 个标签页       |
| `Ctrl+L`                         | 聚焦地址栏             |
| `Ctrl+R` / `F5`                  | 刷新                |
| `Ctrl+F`                         | 页内查找              |
| `Ctrl+加号` / `Ctrl+减号` / `Ctrl+0` | 放大 / 缩小 / 重置缩放    |
| `Ctrl+D`                         | 收藏当前页             |
| `Alt+←` / `Alt+→`                | 后退 / 前进           |
| `Esc`                            | 关闭面板 / 浮层 / 查找框   |

> 快捷键在工具栏/标签栏以及网页内容里都生效：每个标签页会注入一段快捷键脚本（含页面右键上报），把快捷键转成 IPC 交给 Rust 处理。

## 构建与运行

需要 Rust 工具链（stable，MSVC）与系统自带的 WebView2 Runtime（Win10/11 自带，或安装过 Edge 即有）。

```powershell
cd edge-rs
cargo build --release
.\target\release\edge-rs.exe
```

也可以直接双击项目根目录的 `启动 Edge Rust.bat`，或桌面上的 **Edge Rust** 快捷方式。如果机器内存紧张导致 rustc 崩溃（`STATUS_STACK_BUFFER_OVERRUN`），用 `cargo build --release -j 1` 单线程构建。

开发调试：`cargo run`；单元测试：`cargo test`（覆盖地址栏输入解析、搜索 URL 生成、内置代理的分流/隧道逻辑）。

### 关于 Servo 依赖

`Cargo.toml` 里的 `servo` 是指向本机源码目录的路径依赖（默认 `E:/servo/components/servo`，需自行 `git clone https://github.com/servo/servo` 并构建过依赖）。没放 Servo 源码时：

- 把 `Cargo.toml` 里的 `servo = { path = ... }` 一行删掉；
- 删掉 `src/servo_window.rs`，并在 `src/main.rs` 中去掉 `mod servo_window;` 以及相关分支。

或者直接把 `E:/servo` 改成你的 Servo 源码路径。

在本机用 Servo 源码 + LLVM/Clang-cl 构建时用的环境（`E:\edge-servo-build.sh`）：

```bash
export PATH="/e/LLVM/bin:$PATH"
export LIBCLANG_PATH='E:\LLVMin'
export CARGO_TARGET_DIR='E:\servo	arget'
export RUST_MIN_STACK=67108864
export RUSTC_BOOTSTRAP='crown,script,script_webcrypto,script_webgpu,script_bindings,style_tests,mozjs,mozjs_sys'
export CC_x86_64_pc_windows_msvc='clang-cl.exe'
export CXX_x86_64_pc_windows_msvc='clang-cl.exe'
cargo +1.99.1 build -j 1
```

图标资源：`assets/edge-rs.ico`（多尺寸）由 `assets/icon.rc` 编译成 `assets/icon.res`（`llvm-rc /fo assets/icon.res assets/icon.rc`），`build.rs` 把 `.res` 交给链接器；`assets/icon256.rgba` 作为窗口图标由 `include_bytes!` 内嵌。

调试：设置环境变量 `EDGE_REMOTE_DEBUG=9222` 启动可开启 WebView2 远程调试端口（仅用于开发排查，平时不要开）。

## 目录结构

```
edge-rs/
├─ Cargo.toml
├─ src/
│  ├─ main.rs      # 事件循环、App 状态机、标签 WebView 生命周期、IPC 分发、界面状态推送
│  ├─ browser.rs   # 地址栏输入归一化、搜索 URL、host 解析（含单元测试）
│  ├─ shot.rs      # Win32 窗口抓屏 + BMP 写入（整页截图用）
│  └─ store.rs     # 历史 / 收藏 / 设置 / 会话的 JSON 持久化
└─ ui/
   ├─ chrome.html  # Edge 风格浏览器 UI：标签栏、工具栏、地址栏、历史/收藏/设置面板、菜单
   ├─ linkswift_prelude.js  # LinkSwift 注入外壳：GM shim、匹配判断、DOMContentLoaded 后加载 vendor 与用户脚本
   └─ newtab.html  # 新标签页
```

## 架构

```
tao 事件循环 (Windows 消息循环)
   │  UserEvent: ChromeIpc / TabIpc / Navigated / TitleChanged / LoadState / NewWindow
   ▼
App (Rust)
   ├─ 每个标签页一个 wry WebView (WebView2 子窗口，按需显示/隐藏并定位在工具栏下方)
   ├─ chrome WebView (HTML/CSS/JS 浏览器 UI，标准窗口顶部 88px 区域)
   └─ Store (state.json)
```

- UI → Rust：`window.ipc.postMessage(JSON)`，Rust 侧解析 `cmd` 分发。
- Rust → UI：`chrome.evaluate_script("window.__edge(state)")` 推送完整界面状态，前端做声明式重绘。
- 导航状态由 Rust 维护：`Navigated` 事件统一更新地址、标题、前进后退栈、历史记录。

## Servo 引擎（可在浏览器内直接打开）

`src/servo_window.rs` 把 Servo（libservo，源码在 `E:\servo`）作为第二种渲染引擎接进 edge-rs：菜单 →「在 Servo 引擎中打开」会用当前标签页的地址新建一个 Servo 渲染窗口。

- 依赖：`servo = { path = "E:/servo/components/servo" }`，构建时复用 `E:\servo	arget`（`CARGO_TARGET_DIR`）与 `E:\LLVMin` 的 clang-cl，另需 `E:\servo	arget\debug\libEGL.dll` / `libGLESv2.dll`（ANGLE）与 edge-rs.exe 放在同目录。
- 渲染链路：`WindowRenderingContext::new(display, window, size)` → `WebViewBuilder::new(&servo, ctx)` → 每轮事件循环 `servo.spin_event_loop()` + `webview.paint()` + `ctx.present()`。
- 输入：鼠标移动/按键/滚轮与键盘事件经 `webview.notify_input_event` 转发。
- 中文字形：Servo 默认为通用字体族选了 `Microsoft YaHei`，而该族在 DirectWrite 下部分简体字取不到字形（显示成方框）。修法是两层：`servo::Preferences` 里把 `fonts_default/fonts_sans_serif` 设成 `Microsoft YaHei UI`；并把 `E:\servo\componentsonts\platform\windowsont_list.rs` 的 CJK 回落族从 `Microsoft YaHei` 改成 `Microsoft YaHei UI`（已改，重编 servo-fonts 后生效）。
- 已知问题：Servo 窗口暂无地址栏/标签页、键盘映射只覆盖常用键。

## 边界说明

这是"用 Rust 重写浏览器外壳/应用层"，不是从零重写渲染引擎。Blink/V8 级别的内核没有（也不可能在单个项目里）用 Rust 重写，因此页面渲染复用 WebView2。若要完全脱离 Chromium，可`把 wry 换成 servo（Servo 引擎）或 verso`，Rust 侧的标签/导航/存储逻辑基本可以迁移复用。
