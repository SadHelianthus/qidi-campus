# 参与开发

欢迎提交可复现的问题、界面改进和测试用例。涉及越权、隐私泄露或密钥的问题请先阅读[安全说明](SECURITY.md)。

## 本地开发

在仓库根目录准备稳定版 Rust、Node.js 24 和 pnpm 11.25.0。macOS 需要 Swift 编译器来构建面单识别工具。以下命令分别在两个终端执行。

1. 启动 Rust 服务，使用本地演示数据库。

   ```sh
   cargo run --locked
   ```

2. 启动前端开发服务器，打开 Vite 输出的本机地址。开发代理会把 `/api` 请求发给本机 8787 端口。

   ```sh
   cd web
   pnpm install --frozen-lockfile
   pnpm run dev
   ```

后端入口为 `src/main.rs`，路由和数据库初始化位于 `src/lib.rs`。前端页面和三维场景位于 `web/src/`。修改校园几何时请同步更新 `scripts/` 中的生成逻辑，运行 `python3 scripts/campus.py`，在安装 Chromium 的 `web` 目录运行 `node tests/illustrations.mjs` 更新静态预览，再重新构建前后端。后端编译时会读取校园路网。

## 提交前验证

从仓库根目录运行下列检查。Linux 首次安装 Chromium 时可加 `--with-deps`，中文界面测试需要可用的中文字体。

```sh
cargo test --locked
./scripts/build.sh
(cd web && pnpm exec playwright install --only-shell chromium)
./scripts/test-v5.sh
```

`build.sh` 会按锁文件安装前端依赖，执行类型检查并构建前后端。`test-v5.sh` 沿用原脚本名称，包含当前版的校园路网、调度、工作台、学生取件和运营中心检查。每组浏览器测试都使用独立的临时数据库和随机端口。部分测试会修改数据，请勿将 `QIDI_URL` 指向日常使用的服务。

macOS 上还可运行 `./scripts/test.sh` 验证面单识别和手机联动等流程。手机联动测试通过本机回环地址运行。

## 提交改动

提交前请确认你有权按[本项目的非商业使用许可](LICENSE)分享所贡献的原创内容。第三方代码和素材请注明来源及适用许可。

- 一个拉取请求聚焦一个问题。说明复现步骤、预期效果、改动范围和实际运行的检查，注明未验证的平台。
- 涉及权限、库存或数据库结构时，在 `tests/workflows.rs` 或相应 Rust 模块补充回归用例。交互测试放在 `web/tests/`。
- 调整界面时，用临时演示库提供桌面与窄屏效果。遮挡二维码、取件码和账号信息。截图不要包含系统通知。
- 检查 `git diff --cached` 中的文件及内容。请保留依赖锁文件，排除个人数据库、日志、证书、模型权重和来源不明的地图或图片。

暂存拟提交文件后运行 `python3 scripts/check-public.py`。脚本读取 Git 索引，筛查本机路径、常见凭据、联系方式和图片元数据。不检查旧提交，也不能识别图片中的文字，请逐张人工核对。

## 官网与免登录演示

在 web 目录安装前端依赖和 Playwright Chromium 后，执行下列命令。测试会自行启动临时预览服务。最后一行用于手动浏览，打开 Vite 输出的地址并保留 `/qidi-campus/` 子路径。

```sh
pnpm run site:build
pnpm run site:test
pnpm run site:preview
```

静态站只发布 `web/dist-site`，使用内置示例，不能访问 `/api` 或引入管理端会话。更新短片时先完整检查是否含有真实身份、业务凭证、通知或私密元数据，审核通过后同步更新 `scripts/check-public.py` 中的文件摘要。发布工作流与完整本地版构建分离。
