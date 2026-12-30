<p align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="./docs/cover-dark.webp">
  <img src="./docs/cover-light.webp" width="100%" alt="栖递 Qidi · 校园快递管理系统，湖北工程学院图书馆与春晖湖">
</picture>
</p>

<div align="center">

[官网](https://sadhelianthus.github.io/qidi-campus/) · [在线体验](https://sadhelianthus.github.io/qidi-campus/demo.html) · [下载](https://github.com/SadHelianthus/qidi-campus/releases/latest) · [English](README.en.md)

[![自动检查](https://github.com/SadHelianthus/qidi-campus/actions/workflows/check.yml/badge.svg?branch=main)](https://github.com/SadHelianthus/qidi-campus/actions/workflows/check.yml)　[快速启动](#快速启动) · [非商业许可](LICENSE)

</div>

**栖递 Qidi** 是我在湖北工程学院完成的毕业设计。在这座三维校园里，学生可以规划课间取件路线，站员可以定位包裹，站长可以模拟六个驿站如何分担高峰期的到件压力。

后端采用 Rust、Axum 和 SQLite，前端使用 Vue、TypeScript 与 Three.js。在线体验使用浏览器内的模拟数据，无需安装或登录。

**[观看 52 秒实机短片](https://sadhelianthus.github.io/qidi-campus/qidi-tour.mp4)**　·　[进入九幕互动演示](https://sadhelianthus.github.io/qidi-campus/demo.html#tour)

## 体验路线

### 01　工作台与运营指挥中心

<p align="center">
  <a href="./docs/home.png"><img src="./docs/home.png" width="49%" alt="管理员工作台，校园背景上的入库、取件与库存卡片"></a>
  <a href="./docs/command.png"><img src="./docs/command.png" width="49%" alt="深色运营指挥中心，六站库位负荷、业务动态与当日趋势"></a>
</p>

在工作台点「编辑组件」，把常用数据放到最顺手的位置。打开「指挥中心」，对照地图上的六个站点，看哪一站库位最紧张、哪一站还有余量。

### 02　从校园全景到湖畔图书馆

<p align="center">
  <a href="./docs/campus.png"><img src="./docs/campus.png" width="49%" alt="日间校园全景，六座驿站的位置、库存和排队情况"></a>
  <a href="./docs/library.webp"><img src="./docs/library.webp" width="49%" alt="夜晚 20:15 的湖畔图书馆，地标详情与附近驿站"></a>
</p>

在「校园全景」搜索图书馆，把时间轴拖到 **20:15**，再收起面板，沿春晖湖漫游。时间轴只改变光照。想调整取件路线，可以在地图编辑器里修改道路和站点，发布后同步到导航与运营视图。

### 03　包裹上架

<p align="center">
  <a href="./docs/warehouse.webp"><img src="./docs/warehouse.webp" width="49%" alt="东苑驿站智能仓库，三维货架与 A03 货架的空余货位"></a>
  <a href="./docs/shelves.webp"><img src="./docs/shelves.webp" width="49%" alt="沉浸演示第三幕，橙色轮廓标出 B04 货架上的推荐货位"></a>
</p>

「智能仓库」可以逐架查看空位，按单号定位包裹。第一次体验，建议从工作台打开「沉浸演示」，用一分钟跟着一件快递走完到站、上架、通知和核销。用左右方向键切换九幕演示。演示使用独立数据，不会修改库存。

### 04　课间取件与宿舍配送

<p align="center">
  <a href="./docs/student.png"><img src="./docs/student.png" width="32%" alt="学生卡包，两件待取包裹，取件码已隐藏"></a>
  <a href="./docs/multi.png"><img src="./docs/multi.png" width="32%" alt="三站四件的合并取件路线，预计步行 24 分钟"></a>
  <a href="./docs/delivery.png"><img src="./docs/delivery.png" width="32%" alt="宿舍配送进度卡，当前状态为配送中"></a>
</p>

从头像菜单「切换为学生」。左右滑动切换包裹，上滑查看详情。四件包裹分散在三个站点时，可以合并规划一趟步行路线。选择宿舍配送后，进度会显示在取件卡下方。

<details>
<summary>展开查看课表、单站路线和逐段步行预览</summary>

<p align="center">
  <a href="./docs/plan.png"><img src="./docs/plan.png" width="32%" alt="取件计划，根据常用出发地和每周课程建议出发时间"></a>
  <a href="./docs/walk.png"><img src="./docs/walk.png" width="32%" alt="同大公寓到东苑驿站的单站步行路线"></a>
  <a href="./docs/preview.png"><img src="./docs/preview.png" width="32%" alt="逐段预览步行路线，第一段向东步行 36 米"></a>
</p>

设置常用出发地与上课时间后，取件计划会避开课程。还可以预约取件、查看日历，或在失物招领里私下核对认领信息。支持的浏览器可将应用添加到主屏幕。实时提醒需要保持服务连接，配送进度卡在网页内更新。

</details>

### 05　高峰期的六站调度

<p align="center">
  <a href="./docs/insights.png"><img src="./docs/insights.png" width="49%" alt="运营洞察，未来七天客流、货位占用率和运营日报"></a>
  <a href="./docs/peak.png"><img src="./docs/peak.png" width="49%" alt="调度实验室，400 件包裹在两小时内按原站处理与跨站分流的对比"></a>
</p>

**两小时内到件 400 件，跨站分流能多处理多少件？** 图中的模拟结果是 **多入库 97 件**。按原站处理可入库 271 件，跨站分流后可入库 368 件，待入库的包裹从 129 件降到 32 件。

在「运营洞察」查看历史客流与日报，在「调度实验室」调整到件量、停业站点和缺员比例。到件预测至少需要 14 天历史数据。推演结果仅用于比较方案，不会改动库存。

> 截图取自本地演示库，点击可查看大图。校园以湖北工程学院为原型，站点、路网和业务数据仅供教学演示。项目与学校及快递企业无官方隶属关系，请勿用于实地导航、真实寄递或支付。详见[素材说明](NOTICE.md)。

## 快速启动

- **直接体验**　[漫游校园](https://sadhelianthus.github.io/qidi-campus/demo.html#campus) · [定位包裹](https://sadhelianthus.github.io/qidi-campus/demo.html#warehouse) · [学生取件](https://sadhelianthus.github.io/qidi-campus/demo.html#student) · [高峰调度](https://sadhelianthus.github.io/qidi-campus/demo.html#dispatch)
- **完整本机版**　[选择系统和下载包](https://github.com/SadHelianthus/qidi-campus/releases/latest)，按[部署指南](docs/DEPLOYMENT.md)校验并启动。桌面体验包未经开发者签名或 Apple 公证。
- **Docker Compose**　在完整源码目录执行 `docker compose up --build -d --wait`，通过本机 8787 端口访问。

### 从源码构建

在 macOS 或 Linux 上准备稳定版 Rust（2024 edition）、C/C++ 构建工具、Node.js 24 和 pnpm 11.25.0。macOS 还需要含 Swift 编译器的 Xcode 命令行工具。

```sh
git clone https://github.com/SadHelianthus/qidi-campus.git
cd qidi-campus
```

在项目根目录构建并启动。如果已下载[源码压缩包](https://github.com/SadHelianthus/qidi-campus/releases/latest)，解压后从这一步开始。

```sh
./scripts/build.sh
./bin/qidi
```

打开[本机工作台](http://127.0.0.1:8787/)。首次启动自动生成演示数据，不需要安装 MySQL、配置地图密钥或下载大模型。按 Ctrl+C 停止。端口占用时可运行 `./bin/qidi --port 8790`，再访问 [8790 端口](http://127.0.0.1:8790/)。macOS 构建完成后也可双击 `启动栖递.command`。

| 本机演示角色 | 用户名 | 口令 | 建议先试 |
| --- | --- | --- | --- |
| 管理员 | `admin` | `admin123` | 沉浸演示、校园全景、智能运营 |
| 学生 | `student` | `student123` | 取件卡、取件计划、步行路线 |

**演示口令随源码公开，仅在本机使用虚构数据体验。** 演示库位于 `.data/qidi.sqlite3`。

<details>
<summary>使用独立空白库与自己的管理员口令</summary>

请先通过安全方式设置环境变量 `QIDI_ADMIN_PASSWORD`，再运行 `./bin/qidi --no-demo`。首次初始化后清除该变量。独立库默认位于 `.data/private.sqlite3`，详情见[安全说明](SECURITY.md)。

</details>

## 技术文档

[架构与时序图](docs/ARCHITECTURE.md) · [数据库与 ER 图](docs/DATABASE.md) · [接口示例](docs/API.md) · [校园建模](docs/CAMPUS.md) · [路线与调度](docs/ALGORITHMS.md) · [部署](docs/DEPLOYMENT.md)

[更新记录](CHANGELOG.md) · [后续方向](ROADMAP.md) · [讨论区](https://github.com/SadHelianthus/qidi-campus/discussions) · [问题反馈](https://github.com/SadHelianthus/qidi-campus/issues/new/choose) · [私密漏洞报告](SECURITY.md)

## 开发和可选功能

| 位置 | 内容 |
| --- | --- |
| [src](src) 与 [tests](tests) | Rust 与 Axum 接口、数据迁移、权限、运营逻辑与业务测试 |
| [web/src](web/src) 与 [web/tests](web/tests) | Vue 与 TypeScript 页面、三维场景、路线算法与浏览器回归 |
| [scripts](scripts) | 构建、场景生成、临时库测试和可选本地组件 |
| [native](native) | macOS Vision 面单识别，其他平台可用手动录入 |

<details>
<summary>模型生成、本地 AI、手机联动与旧数据升级</summary>

- 校园模型随源码提供。修改路网时请运行 `python3 scripts/campus.py`（Python 3.9+），再重新构建。模型为本地平面坐标，东为正 x，南为正 z。两点校准仅演示坐标换算。
- 默认可以使用内置统计与业务查询。Apple Silicon Mac 可选运行 `./scripts/install-ai.sh` 下载千问、推理程序和语音模型。使用离线转写还需 CMake 和 `./scripts/build-voice.sh`。可选下载需要网络，详情见[组件说明](NOTICE.md)。
- 在可信局域网内，macOS 的 `启动手机联动.command` 可用独立空白库启动 HTTPS。若已有与访问地址匹配的证书，可在当前终端将 `QIDI_CERT` 和 `QIDI_KEY` 分别设为证书链与私钥的 PEM 文件路径，再运行 `./启动手机联动.command`。请勿将密钥放入仓库。
- 旧数据升级前先备份。使用过其他路网编辑的演示数据时，请指定新的数据库路径体验默认校园。旧布局中的站点和封路记录可能对应不同路段。

</details>

参阅[贡献指南](CONTRIBUTING.md)了解前端开发、回归测试和提交方式。

## 使用许可

本项目公开源码，适用自定义的[栖递非商业使用许可 1.0](LICENSE)。欢迎用于非商业学习、教学、研究、作品展示、修改、部署和再分发。分享原版或修改版时请保留版权声明并附上许可全文，自己的改动可以不公开。

不授权商业使用，包括售卖源码或成品、收费代部署、商业定制、付费托管，以及将系统用于快递站的商业经营。更换名称或修改代码后，原项目受保护内容仍适用上述限制。第三方组件和名称详见 [NOTICE.md](NOTICE.md)。
