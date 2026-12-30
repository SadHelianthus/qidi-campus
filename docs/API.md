[栖递](../README.md) / [技术文档](ARCHITECTURE.md)

# 本机 API

本机默认地址为 `http://127.0.0.1:8787/api`。下文的路径省略 `/api` 前缀。[在线演示](../web/src/demo/Demo.vue)使用独立模拟数据，没有对外开放的业务 API。

## 检查服务和会话

启动本机应用后，在终端执行以下只读请求。第二个请求未携带登录凭证，新建演示库会返回 `{"demo":true,"user":null}`。

```sh
curl -fsS http://127.0.0.1:8787/api/health
curl -fsS http://127.0.0.1:8787/api/session
```

- `GET /health` 正常返回 `{"app":"qidi-rust"}`。`GET /session` 可用于判断当前角色与演示模式。
- `POST /session` 接受 JSON 字段 `username`、`password`，成功后返回 `user` 和 `demo`。浏览器使用 `qidi_session` Cookie 维持会话，期限 12 小时。`DELETE /session` 注销。
- [路由中间件](../src/lib.rs)校验主机名。修改请求携带 `Origin` 时，必须与当前协议和主机端口一致。Cookie 设置 `HttpOnly` 和 `SameSite=Strict`，局域网 HTTPS 模式额外设置 `Secure`。

## 常用接口速查

| 模块 | 请求 | 说明 |
| --- | --- | --- |
| [账号](../src/accounts.rs) | `POST /register` · `PATCH /profile` · `PATCH /password` | 注册学生、修改本人资料与口令 |
| [包裹](../src/parcels.rs) | `GET /parcels/search` · `GET /parcels/{id}` | 管理员可查全站，其他角色按收件人范围查询 |
| [入库](../src/parcels.rs) | `POST /parcels` · `POST /batch` | 管理员单件创建或整批提交，单批 1 至 50 件 |
| [仓库](../src/operations.rs) | `GET /warehouse?site=1` · `POST /checks` | 管理员或有库存管理权限的本站站长查询货位、提交盘点 |
| [学生](../src/student.rs) | `GET /student/activity` · `POST /student/group` | 本人包裹、预约、服务任务与合并取件 |
| [预约](../src/queue.rs) | `GET /branches` · `POST /queue` · `PATCH /queue/{id}` | 查看营业信息、预约与更新队列状态 |
| [站点](../src/network.rs) | `GET /network` · `POST /network` · `GET /trace/{id}` | 站点快照、业务指令与包裹轨迹，逐项检查岗位与范围 |
| [路网](../src/campus_map.rs) | `GET /campus-map` · `PATCH /campus-map` | 登录后读取，管理员提交带版本号的完整地图方案 |
| [运营](../src/intelligence.rs) | `GET /insights?site=1` · `GET /insights/center` | 站长限本站，跨站汇总限管理员，另需报表权限 |
| [寄件](../src/orders.rs) | `GET /orders` · `POST /orders` · `POST /orders/{id}/pay` | 查询、下单与模拟支付 |
| [消息](../src/messages.rs) | `GET /messages` · `GET /messages/updates` · `PATCH /messages/{id}` | 收件箱、变动与已读标记 |

## 示例一　分页查看待取包裹

在已登录的本机应用中，请求 `GET /api/parcels/search?status=stored&page=1&size=10`。返回对象含 `items` 数组和匹配总数 `total`。

| 参数 | 规则 |
| --- | --- |
| `page` / `size` | 从第 1 页开始，默认每页 10 条，上限 100 条 |
| `q` / `carrier` | 搜索词最多 128 个字符，可按承运商筛选 |
| `status` | `pending`、`stored`、`picked`、`closed`，省略时不限制状态 |
| `filter` | `received` 今日入库、`collected` 今日取走、`overdue` 在库超过 72 小时。日期按 UTC+8 计算 |

`stored` 可能包含异常或正在配送的件。先检查 `blocked` 和 `service`。只有符合领取条件的收件人能在这组查询中看到本人的取件码。

## 示例二　合并取件的两次核验

1. 学生向 `POST /student/group` 提交 `ids` 数组，选择本人同一站点的 2 至 24 件可取包裹。响应含 `token` 与 `expires`，有效期 60 秒。
2. 管理员或获授权的本站站长向 `POST /verify/group` 提交 `token`，可附 `site` 校验站点。省略 `confirm` 时返回 `items` 供现场核对。
3. 确认交接后向同一路径提交凭证与 `confirm`。该数组必须与刚才的包裹 ID **顺序完全一致**。服务重新检查全部包裹后一起提交，成功返回 `count`。

## 事件与错误处理

[事件流](../src/live.rs)使用 Server-Sent Events。`GET /events` 首次连接先收到 `refresh`，随后接收变更主题。管理员还可通过 `GET /changes` 接收版本提示，并从 `GET /live` 获取最新快照。

业务错误通常返回 `{"error":"说明文字"}`。参数错误为 400，未登录为 401，权限不足为 403，记录不存在为 404，版本或业务状态冲突为 409。发生冲突先刷新相关记录。写请求遇到网络中断时，先核对结果再决定是否重试。

更多请求体与预期状态码可查阅[路由表](../src/lib.rs)和[集成测试](../tests/workflows.rs)。仅限[非商业教学与体验等许可用途](../LICENSE)。请使用虚构数据，分享报错前按[安全说明](../SECURITY.md)移除个人信息和凭证。
