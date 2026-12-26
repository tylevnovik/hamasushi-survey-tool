# 滨寿司满意度问卷自动填写与提取编号工具 (Hamasushi Survey Tool)

面向 **滨寿司中国（`cn-hamasushi.csfeedback.net`）** 顾客满意度问卷的自动化填答工具。

> **这个问卷有什么用？**
> 每次在滨寿司消费拿到的收银小票底部都有一个问卷二维码/链接，手动填写完整套问卷大约有 20 页题目。**填完问卷把生成的验证码写回这张小票上，下次到店消费时就能直接当「立减 10 元（-10 块）」优惠券使用，而且可以和美团、抖音代金券叠加使用**（具体兑换及使用门槛以小票与门店实际说明为准）。

---

## 推荐使用方式

### 方式一：单文件免安装桌面程序（Rust / Go）

**[下载 Windows x64 原生版 · hamasushi-tool.exe](https://github.com/tylevnovik/hamasushi-survey-tool/releases/latest/download/hamasushi-tool.exe)** · [发布说明](https://github.com/tylevnovik/hamasushi-survey-tool/releases/latest) · [SHA-256 校验值](https://github.com/tylevnovik/hamasushi-survey-tool/releases/latest/download/SHA256SUMS.txt)

双击 `hamasushi-tool.exe` 直接打开 [GPUI Liquid Glass](https://github.com/tylevnovik/gpui-liquid-glass) 原生窗口，默认不启动浏览器或本地 HTTP 服务。界面和二维码识别引擎都在 EXE 内，只有填答问卷需要联网。Windows 原生版 1.6.1 使用 [GPUI Liquid Glass 0.3.1](https://github.com/tylevnovik/gpui-liquid-glass/releases/tag/v0.3.1)，在非整数显示缩放下按实际显示位置切换输入标签。原生界面无需 WebView2。首次启动跟随系统浅色或深色设置，点标题栏的月亮或太阳即可切换。关闭 Windows 透明效果时使用实色面板。

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/desktop-dark.png">
  <img src="docs/desktop-light.png" alt="滨寿司小票助手的 Windows 原生窗口，可选择小票照片、相机扫码或手动输入" width="820">
</picture>

| 入口 | 使用方法 |
| --- | --- |
| 小票照片 | 将一张小票照片拖到窗口或 EXE 上，也可以用 Ctrl+O 选图，或用 Ctrl+V 粘贴截图。 |
| 相机扫码 | 点「打开相机」后对准小票底部的二维码。切换标签、按 Esc 或识别成功后会关闭相机。 |
| 手动输入 | 输入 RCN 编号或粘贴问卷链接，按回车或点「开始填答」。 |

照片和相机画面由本机的 `rqrr` 识别。**识别到滨寿司问卷后自动填答**。窗口显示当前页数和问卷返回的进度。完成后可按 Ctrl+C 复制验证码，再点「下一张」或按 Esc 返回。

原生窗口需要 Windows x64 和 Direct3D 11。程序未做数字签名，可用 `Get-FileHash .\hamasushi-tool.exe -Algorithm SHA256` 核对下载文件。若显卡不支持原生窗口，可用 `--web` 打开原网页界面。[Go 版](go) 继续使用内嵌网页，提供 Windows、macOS (Apple Silicon) 和 Linux 构建。

```powershell
.\hamasushi-tool.exe --solve "小票照片.jpg"          # 命令行识别并填答
.\hamasushi-tool.exe --solve "RCN你的小票编号" --json
.\hamasushi-tool.exe --web                         # 原网页界面
.\hamasushi-tool.exe --lan                         # 网页模式，允许局域网访问
.\hamasushi-tool.exe --no-browser --port 8765      # 只启动本地服务
```

---

### 方式二：部署成个人手机 H5 网页（Vercel 一键部署，自带摄像头扫码）

后台为无浏览器依赖的纯 Python HTTP 引擎，适配 **Vercel Serverless Functions**（[api/solve.py](api/solve.py) + [public/index.html](public/index.html)）：

- [![Deploy with Vercel](https://vercel.com/button)](https://vercel.com/new/clone?repository-url=https://github.com/tylevnovik/hamasushi-survey-tool)
- 部署完成后你会获得一个免费的专属 `https://xxx.vercel.app` 网址，收藏到手机桌面或微信收藏里即可：
  - 手机打开页面 → 点 **“📷 打开摄像头直接扫码”** 或从相册选小票照片 → **约 4~5 秒直接出验证码**，手机端免装任何插件也不用开电脑。

---

### 方式三：Tampermonkey 油猴脚本（适合手机 Safari / 支持扩展的浏览器）

1. 在浏览器安装 **Tampermonkey（篡改猴）**、**Violentmonkey（暴力猴）** 或 iOS Safari 的 **Userscripts** 扩展。
2. 点击直装链接安装：[点击安装 hamasushi_autofill.user.js](https://github.com/tylevnovik/hamasushi-survey-tool/releases/latest/download/hamasushi_autofill.user.js)
3. 打开任意 `https://cn-hamasushi.csfeedback.net/sv/...` 页面，点击右下角 **“一键自动填答并拿编号”**。

---

### 方式四：免安装 PowerShell 版 & Python 工具

- **Windows PowerShell 免安装版**（[scripts/win_app.ps1](scripts/win_app.ps1)）：下载 Release 中的 `hamasushi-win-noinstall.zip` 解压，或直接双击 [scripts/免安装直接启动.bat](scripts/免安装直接启动.bat)。
- **Python 桌面增强版**（支持本地 OpenCV 多尺度二维码解码）：双击 [scripts/启动拖拽小票工具.bat](scripts/启动拖拽小票工具.bat) 或运行：
  ```powershell
  uv sync --all-extras
  uv run --extra desktop python python/desktop_app.py
  ```
- **Python 命令行**（[python/hamasushi_survey.py](python/hamasushi_survey.py)）：
  ```powershell
  uv run python python/hamasushi_survey.py "https://cn-hamasushi.csfeedback.net/sv/zh/RCN你的小票编号"
  uv run --extra desktop python python/hamasushi_survey.py --qr "C:\path\to\receipt.jpg"
  uv run --all-extras python python/hamasushi_survey.py "RCN你的小票编号" --engine playwright --headless --json-out
  ```

---

## 仓库目录结构

```text
hamasushi-survey-tool/
├── api/                         # Vercel Serverless 后端接口
│   └── solve.py
├── public/                      # 共用 H5 / 桌面端前端页面与离线 jsQR
│   ├── index.html
│   └── vendor/jsQR.js
├── go/                          # Go 单文件实现（根目录下 go.mod / assets.go 供 //go:embed）
├── rust/                        # Rust 原生窗口、命令行与可选网页服务
├── python/                      # Python CLI、桌面服务、OpenCV 二维码识别与测试
├── scripts/                     # Windows 启动脚本与 PowerShell 免安装版
└── hamasushi_autofill.user.js   # Tampermonkey 油猴脚本
```

---

## 本地构建与测试

```powershell
# Python 单元测试与双二进制/PowerShell/Edge UI 集成测试
uv run python python/test_hamasushi_survey.py

# Go 编译与单测
go vet ./...
go test -v ./...
go build -ldflags="-s -w" -o dist/hamasushi-tool-go.exe ./go

# Windows x64 下构建 Rust 版。需要 rustup、MSVC C++ 构建工具和含 fxc.exe 的 Windows SDK。
# 进入 rust 目录后，rustup 会按 rust-toolchain.toml 选择工具链。
cd rust
cargo test --locked
cargo build --release --locked
New-Item -ItemType Directory -Force ..\dist | Out-Null
Copy-Item .\target\release\hamasushi-tool.exe ..\dist\hamasushi-tool.exe
```

[桌面端代码](rust/src/desktop) 通过 Cargo 固定了玻璃组件库和 D3D11 渲染器的同一 Git 版本，无需手动克隆依赖。可在 Windows 桌面会话中运行以下可选的窗口回放。它会在 `target` 下保存浅色、深色、小窗口和模拟结果截图，不调用相机或提交问卷。

```powershell
# 在 rust 目录运行
$env:GLASS_SNAPSHOT = "$PWD\target\preview.png"
$env:GLASS_VERIFY = "1"
try {
    cargo run --locked --features capture
} finally {
    Remove-Item Env:GLASS_SNAPSHOT, Env:GLASS_VERIFY
}
```

---

## 注意事项与免责声明

- 本工具仅用于个人实际消费后的问卷便捷填答辅助，请勿用于恶意刷取或批量滥用行为。
- 验证码及优惠兑换规则以滨寿司门店与小票实际说明为准。
- 开源协议：[MIT License](LICENSE)（前端内置二维码解码库 `public/vendor/jsQR.js` 基于 Apache-2.0 协议）
- 原生窗口使用 GPUI Liquid Glass、修改版 GPUI D3D11 渲染器及 GPUI Kit 图标，详见[第三方许可声明](rust/assets/NOTICE.txt)。
