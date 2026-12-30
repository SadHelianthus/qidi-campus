[栖递](../README.md) / [技术文档](ARCHITECTURE.md)

# 数据库设计

**查一件包裹的位置**，先读 `parcels` 中的站点、货位和状态，再查未完成任务与异常。**回看某天的入库量**，按 `station_flow` 的事件时间统计。两种问题使用的数据口径不同，今天的库存无法还原昨天的调拨过程。

## 核心关系

下图展示常用关系和部分关键字段。多重外键只画出主要业务方向，完整约束以文中的 SQL 链接为准。

```mermaid
erDiagram
    users ||--o{ sessions : "登录"
    users ||--o| staff : "可任职"
    sites ||--o{ staff : "所属站点"
    users ||--o{ parcels : "收件人"
    users ||--o{ orders : "寄件人"
    users ||--o{ visits : "预约"
    visits ||--o{ visit_items : "预约清单"
    parcels ||--o{ visit_items : "关联包裹"
    parcels ||--o{ incidents : "异常记录"
    parcels ||--o{ passes : "取件凭证"
    parcels ||--o{ jobs : "服务任务"
    sites ||--o{ jobs : "发起站"
    jobs ||--o| delivery : "配送附加信息"
    parcels ||--o{ milestones : "轨迹"
    parcels {
        INTEGER id PK
        TEXT tracking UK
        INTEGER recipient_id FK
        INTEGER site_id
        TEXT shelf
        TEXT status
    }
    jobs {
        INTEGER id PK
        INTEGER parcel FK
        INTEGER site FK
        INTEGER dest FK
        TEXT kind
        TEXT finished
    }
```

`parcels.site_id` 由[初始化逻辑](../src/lib.rs)追加，默认值为 1，用来关联 `sites.id`。该列没有声明外键。新增查询时，应显式检查站点范围。

## 读懂包裹状态

| 状态 | 业务含义 | 数据约束 |
| --- | --- | --- |
| `pending` | 预登记 | 尚未写入入库时间，不计入入库量 |
| `stored` | 在库 | 已写入入库时间，持有取件码。是否能领取还取决于任务与异常 |
| `picked` | 已取走 | 有取件时间，取件码已清空 |
| `closed` | 异常结案 | 写入结案时间。只登记过、未入库的记录也可能结案 |

[基础表](../src/schema.sql)通过 `CHECK` 约束状态与时间字段，运单号忽略大小写且唯一。[任务表](../src/network.sql)的部分唯一索引 `one_job` 限制每件包裹最多有一个未完成任务。[异常表](../src/operations.sql)的 `open_incident` 同样限制未解决的异常。

### 为什么在库件数和待取件数不同

在库包裹可能正在配送、转站或处理异常。下列只读查询按站点统计在库总数，以及其中关联未完成任务或未解决异常的件数。同一件即使同时符合两项，也只计一次。

```sql
SELECT p.site_id,
       COUNT(*) AS stored,
       SUM(CASE WHEN EXISTS (
           SELECT 1 FROM jobs j WHERE j.parcel = p.id AND j.finished IS NULL
       ) OR EXISTS (
           SELECT 1 FROM incidents i WHERE i.parcel_id = p.id AND i.stage <> 'resolved'
       ) THEN 1 ELSE 0 END) AS blocked
FROM parcels p
WHERE p.status = 'stored'
GROUP BY p.site_id
ORDER BY p.site_id
```

查询不会列出没有在库件的站点。核销还会检查身份与凭证，详见[接口说明](API.md)。

## 按业务定位表和视图

| 模块 | 关键数据与规则 |
| --- | --- |
| [账号与寄件](../src/schema.sql) | `users.role` 保存基础身份。`staff.duty` 补充岗位，`staff_limits` 记录禁用能力。`orders.fee_cents` 以分为单位，支付与退款为模拟记录 |
| [货架与排队](../src/station.sql) · [分站配置](../src/branches.sql) | 主站用 `rack_map`，分站用 `branch_racks`。`inventory_bins` 统一查询物理货位。`visit_sites` 按站点和日期发号 |
| [跨站协作](../src/network.sql) · [配送与工单](../src/dispatch.sql) | `jobs.kind` 区分转站、寄存柜和配送。`ticket_links` 关联工单、包裹和异常 |
| [审计](../src/operations.sql) · [站务](../src/campus.sql) | 经身份校验的常规写事务临时填写 `acting_user`，触发器据此写入操作记录或员工工作量 |
| [消息](../src/inbox.sql) · [失物招领](../src/student.sql) | `inbox_revision` 追踪消息变动。认领证据与公开帖子分表保存，每帖至多批准一条认领 |
| [运营统计](../src/intelligence.sql) | `station_flow` 将首次入库归至原站，完成转站时分别计出站和进站，避免把同一包裹多次算成新到件 |
| [示例站点](../src/hbeu_sites.rs) · [地图配置](../src/campus_map.rs) | `hbeu_sites` 和 `hbeu_cast` 标记演示数据。`campus_plan` 保存地图改动与版本号 |

## 初始化与备份

- [初始化](../src/lib.rs)先检查库结构，再开启 WAL，并在事务内创建或升级表。`station.demo` 记录库的用途。新建非演示库会创建管理员，启动非演示模式时会拒绝已有演示库。
- 每个连接开启外键检查，忙等待超时为 5 秒。批量入库和合并核销都在各自的单一事务内完成，任一项失败会回滚本次操作。
- [系统备份](../src/system.rs)使用 SQLite 备份接口，并清理副本中的 `sessions` 和 `passes`。**备份仍包含业务数据**，请勿提交到仓库。恢复前需验证管理员口令与备份，系统先保存当前库的副本。

只在独立演示库或副本上验证数据变更。[回归用例](../tests/workflows.rs)覆盖重复核销、批量入库回滚、预约释放与备份恢复。使用范围见[安全说明](../SECURITY.md)和[非商业许可](../LICENSE)。
