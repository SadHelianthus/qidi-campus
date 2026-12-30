[栖递](../README.md) / 技术文档

# 系统架构

栖递有两种体验方式。**在线演示**让访客用浏览器探索校园、货架和调度方案。**本机应用**提供账号、入库、取件、寄件和运营管理，业务记录保存在本机 SQLite 中。

```mermaid
flowchart LR
    subgraph static_site["公开展示"]
        Site["官网"] --> Demo["互动演示"]
        Demo --> Sample["浏览器内的模拟数据"]
    end
    subgraph local["本机应用"]
        UI["Vue 工作台与学生端"] -->|HTTP /api| Server["Axum 路由与权限检查"]
        Server -->|事务| DB[("SQLite")]
        Server -->|SSE 变更提示| UI
        Server -.-> Optional["面单识别与本地推理等可选组件"]
    end
    Demo --> Shared["Three.js 校园与仓库、路网和调度算法"]
    UI --> Shared
```

## 从哪个入口读起

| 场景 | 入口 | 运行方式 |
| --- | --- | --- |
| 官网与互动演示 | [官网](../web/src/site/Site.vue) · [演示](../web/src/demo/Demo.vue) · [构建配置](../web/vite.site.ts) | 从预置场景读取示例，独立构建至 `web/dist-site` |
| 本机应用 | [启动程序](../src/main.rs) · [路由](../src/lib.rs) · [应用界面](../web/src/App.vue) | 默认监听 `127.0.0.1:8787`，同一进程提供 `web/dist` 和 `/api` |
| 前后端联调 | [Vite 代理](../web/vite.config.ts) · [请求封装](../web/src/store.ts) | Vite 将 `/api` 转发到本机 Rust 服务，见[开发指南](../CONTRIBUTING.md) |
| 手机联动 | [启动脚本](../启动手机联动.command) · [安全说明](../SECURITY.md) | 可信局域网内通过 HTTPS 访问，使用独立非演示库 |

## 一次合并取件如何完成

假设一名学生有两件包裹存放在同一驿站。学生端可以一次出示凭证，站员先核对清单，再确认交接。核对和提交之间，包裹状态可能变化，因此服务会在确认时再次检查。

```mermaid
sequenceDiagram
    participant S as 学生端
    participant A as Rust 服务
    participant W as 站员端
    participant D as SQLite
    S->>A: 申请同一站点的合并取件凭证
    A->>D: 校验归属与状态，写入各件凭证摘要
    A-->>S: 返回短时凭证和到期时间
    W->>A: 请求核对凭证
    A-->>W: 返回待核对的包裹清单
    W->>A: 发送凭证和已确认的有序清单
    A->>D: 在一个写事务内复查并处理全部包裹
    alt 任一项失效
        D-->>A: 回滚整笔操作
        A-->>W: 提示重新核对
    else 全部通过
        D-->>A: 提交包裹、消息和审计记录
        A-->>W: 返回核销件数
        A-->>S: 发送变更提示，客户端重新读取
    end
```

对应实现见 [student.rs](../src/student.rs) 的 `issue` 与 `verify_group`，以及 [workflows.rs](../tests/workflows.rs) 的 `student_snapshot_and_atomic_group_pickup`。跨站路线可以包含多站，合并核销仍按站点分开进行。

## 三个设计取舍

- **角色和数据范围分别检查。** [账户模块](../src/accounts.rs)读取账号、岗位、所属站点和禁用能力。具体操作再校验本人、本站或全校范围。客户端隐藏按钮仅用于界面展示。
- **写入排队，读取独立。** 常规数据库请求经 `Api::run` 在阻塞线程执行。写请求先取得进程内的单个写入许可，再开始即时事务。读取使用延迟事务。SQLite 开启 WAL，写操作仍需串行。
- **提交后提示刷新。** [事件模块](../src/live.rs)通过 SSE 发送主题或版本。客户端按权限重取数据，重连后可重新同步。事件流不携带完整业务记录，也不承担历史审计。

## 继续阅读

[接口与会话](API.md) · [数据库关系](DATABASE.md) · [校园建模](CAMPUS.md) · [算法与验证](ALGORITHMS.md)

本项目仅限[非商业使用](../LICENSE)。校园、物流、费用和调度场景供教学演示。请勿将演示服务直接暴露到公网，或把真实个人信息带入演示库。
