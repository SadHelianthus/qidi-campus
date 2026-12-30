# 在自己的电脑上运行栖递

[返回仓库](https://github.com/SadHelianthus/qidi-campus) · [版本与下载](https://github.com/SadHelianthus/qidi-campus/releases) · [安全说明](https://github.com/SadHelianthus/qidi-campus/blob/main/SECURITY.md)

只想看看界面可以打开[在线演示](https://sadhelianthus.github.io/qidi-campus/demo.html)。完整业务需要在本机运行。以下方式只用于本地、非商业体验，请使用虚构数据。示例账号、口令和业务数据随源码公开。

## 免编译运行

在发布页选择匹配的压缩包和 `SHA256SUMS`。先核对摘要，再解压到当前用户可写的位置，保留整个目录结构。

| 平台 | 文件名后缀 | 启动方式 |
| --- | --- | --- |
| Apple Silicon Mac | macos-arm64.dmg | 将整个文件夹拖出磁盘映像，打开「启动栖递.command」 |
| Intel Mac | macos-x64.dmg | 复制整个文件夹到本机，打开「启动栖递.command」 |
| Windows x64 | windows-x64.zip | 全部解压后双击 Start-Qidi.cmd |
| Linux x64 | linux-x64.tar.gz | 用 tar 解包，进入目录执行 `./start.sh`。构建环境为 Ubuntu 24.04 |

在 macOS 用 `shasum -a 256 文件名`，在 Linux 用 `sha256sum 文件名`，在 PowerShell 用 `Get-FileHash 文件名 -Algorithm SHA256`。对照该版本的 SHA256SUMS。体验包没有开发者身份签名或 Apple 公证。如果系统阻止启动，可改用[从源码构建](https://github.com/SadHelianthus/qidi-campus#快速启动)或在线体验。macOS 版附带 Vision 面单识别工具，其他平台可手动录入。包内不含 AI 权重。

打开 [127.0.0.1:8787](http://127.0.0.1:8787/)。管理员使用 `admin` 和 `admin123`，学生使用 `student` 和 `student123`。按 Ctrl+C 退出，演示数据保存在项目目录下的 `.data/qidi.sqlite3`。端口占用可在项目目录执行 `./bin/qidi --port 8790`，Windows 下使用 `.\bin\qidi.exe --port 8790`。

## Docker Compose

在带 Docker Compose 的机器上下载完整源码，在仓库根目录运行。首次构建需要联网，预编译体验包不含 Docker 构建文件。

```sh
docker compose up --build -d --wait
docker compose ps
```

打开 [本机工作台](http://127.0.0.1:8787/)。容器内部转发至 8788，宿主机仅发布回环地址。数据保存在名为 demo 的 Compose 卷中。停止容器使用 `docker compose down`，默认保留数据卷。排查启动问题可用 `docker compose logs --tail=50`，分享日志前检查敏感信息。

不应将演示端口绑定到公网、添加公网隧道或接入真实快递业务。局域网手机联动使用独立 HTTPS 模式，请参阅仓库安全说明。升级前关闭服务并备份数据库，切勿用演示库覆盖其他库。

## 维护者打包

在 GitHub Actions 选择 Package 并手动触发。版本输入为空时只生成可下载的构建产物。指定与源码版本一致、尚未发布的标签时，四个平台和 Compose 都通过后创建草稿。发布前核对提交、校验值、运行说明与许可，再公开草稿。
