# 素材与第三方组件

## 项目内容

本项目可授权的原创内容适用[栖递非商业使用许可 1.0](LICENSE)。以下依赖、标识及引用资料各自的权利和许可不受影响。

- 这是独立毕业设计的教学演示。学校、驿站、商家和承运商名称用于说明场景，相关名称和商标不在项目许可授予范围内。
- 场景以湖北工程学院为原型，参考项目提供的校园地图截图勾勒地块、湖岸、道路和楼群。模型使用本地平面坐标，保留了由截图简化而来的[几何数据](scripts/hbeu_plan.json)。[校园布局与路网](scripts/hbeu_layout.py)定义 18 个地标、宿舍、驿站和路径。站点位置、楼号和可通行路线含有估算，不能用于实际取件导航。
- [场景生成脚本](scripts/campus.py)生成三维模型、步行街道与路线数据。图书馆、体育馆、校门与运动场等建筑参考了学校公开资料，参考链接见 [hbeu_landmarks.py](scripts/hbeu_landmarks.py) 和 [hbeu_sports.py](scripts/hbeu_sports.py)。源码未打包原始地图截图、在线地图瓦片或校方照片。第三方地图资料的授权范围未核实，本项目许可不授予第三方素材的权利。
- [演示种子](src/seed.rs)生成用户、宿舍和包裹样例。[面单脚本](web/tests/label.mjs)生成教学用条码和虚构收件信息。示例号码不用于联络，示例条码不可用于真实发货。
- [插画脚本](web/tests/illustrations.mjs)从本项目三维场景和标记渲染预览、包裹插图与图标。在 web 目录安装依赖和 Playwright Chromium 后可运行 `node tests/illustrations.mjs` 和 `node tests/label.mjs` 重新生成。说明文档截图采自全新的临时演示库。

## 依赖

依赖保留各自的许可和版权声明。发布包含依赖的构建产物时，请核对对应版本的许可和声明文件。

| 用途 | 组件和版本记录 |
| --- | --- |
| Web 服务、数据库与鉴权 | Axum、Tokio、rusqlite、Rustls、Argon2 等，见 [Cargo.toml](Cargo.toml) 与 [Cargo.lock](Cargo.lock) |
| 界面与可视化 | Vue、Three.js、Apache ECharts、Lucide、Inter、ZXing、qrcode 等，见 [package.json](web/package.json) 与 [pnpm-lock.yaml](web/pnpm-lock.yaml) |
| 开发与验证 | Vite、TypeScript、Playwright、JsBarcode 等，版本同前端锁文件 |
| 可选本地推理与语音 | [Qwen2.5 1.5B Instruct GGUF](https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF)、[llama.cpp](https://github.com/ggml-org/llama.cpp)、[whisper.cpp](https://github.com/ggml-org/whisper.cpp) 与[语音模型](https://huggingface.co/ggerganov/whisper.cpp) |

源码包不附带第三方推理引擎、模型权重、预装依赖或 macOS 系统框架。可选组件由用户运行对应脚本时从上游获取，下载地址和预期校验值见 [install-ai.sh](scripts/install-ai.sh) 和 [build-voice.sh](scripts/build-voice.sh)。

## 官网与短片

官网和短片复用上方注明的校园模型及教学示例。宣传片由本项目界面与模拟场景录制，只有画面和字幕。网站使用浏览器内样例数据，不接入实际驿站。桌面体验包附带第三方组件的许可与声明汇编 THIRD-PARTY.txt。项目许可不改变第三方权利。
