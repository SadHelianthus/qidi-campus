CREATE TABLE IF NOT EXISTS incidents(
 id INTEGER PRIMARY KEY AUTOINCREMENT, parcel_id INTEGER NOT NULL REFERENCES parcels(id),
 creator INTEGER NOT NULL REFERENCES users(id), kind TEXT NOT NULL, note TEXT NOT NULL,
 stage TEXT NOT NULL DEFAULT 'open' CHECK(stage IN ('open','handling','resolved')),
 progress TEXT NOT NULL DEFAULT '', result TEXT NOT NULL DEFAULT '',
 created_at TEXT NOT NULL, updated_at TEXT NOT NULL, outcome TEXT NOT NULL DEFAULT ''
) STRICT;
CREATE UNIQUE INDEX IF NOT EXISTS open_incident ON incidents(parcel_id) WHERE stage!='resolved';
CREATE TABLE IF NOT EXISTS passes(
 digest TEXT PRIMARY KEY, parcel_id INTEGER NOT NULL REFERENCES parcels(id) ON DELETE CASCADE,
 holder TEXT NOT NULL, expires INTEGER NOT NULL, UNIQUE(parcel_id,holder)
) STRICT;
CREATE TABLE IF NOT EXISTS audit(
 id INTEGER PRIMARY KEY AUTOINCREMENT, actor TEXT NOT NULL, area TEXT NOT NULL, action TEXT NOT NULL,
 object TEXT NOT NULL, detail TEXT NOT NULL, at TEXT NOT NULL
) STRICT;

-- The actor row exists only inside the serialized write transaction, never between requests.
CREATE TABLE IF NOT EXISTS acting_user(id INTEGER PRIMARY KEY REFERENCES users(id)) STRICT;
CREATE VIEW IF NOT EXISTS event_actor AS SELECT name||' · '||username AS who,
 strftime('%Y-%m-%dT%H:%M:%f+08:00','now','+8 hours') AS at
 FROM acting_user JOIN users USING(id);
CREATE TRIGGER IF NOT EXISTS parcel_created AFTER INSERT ON parcels BEGIN
 INSERT INTO audit(actor,area,action,object,detail,at)
 SELECT who,'包裹',CASE WHEN new.status='stored' THEN '入库' ELSE '预登记' END,new.tracking,new.carrier||' '||new.shelf,at FROM event_actor;
END;
CREATE TRIGGER IF NOT EXISTS parcel_changed AFTER UPDATE ON parcels BEGIN
 DELETE FROM passes WHERE parcel_id=old.id AND (new.status!='stored' OR new.recipient_id!=old.recipient_id);
 INSERT INTO audit(actor,area,action,object,detail,at)
 SELECT who,'包裹',CASE WHEN new.status=old.status THEN '修改' WHEN new.status='picked' THEN '取件'
 WHEN new.status='closed' THEN '异常出库' ELSE '上架' END,new.tracking,
 trim(CASE WHEN old.tracking!=new.tracking THEN '原单号 '||old.tracking||' ' ELSE '' END ||
 CASE WHEN old.recipient_id!=new.recipient_id THEN '收件人 #'||old.recipient_id||' → #'||new.recipient_id||' ' ELSE '' END||
 CASE WHEN old.carrier!=new.carrier THEN old.carrier||' → '||new.carrier||' ' ELSE '' END||
 CASE WHEN old.shelf!=new.shelf AND old.shelf!='' THEN old.shelf||' → ' ELSE '' END||new.shelf),at FROM event_actor;
END;
CREATE TRIGGER IF NOT EXISTS parcel_removed AFTER DELETE ON parcels BEGIN
 INSERT INTO audit(actor,area,action,object,detail,at) SELECT who,'包裹','删除',old.tracking,old.shelf,at FROM event_actor;
END;
CREATE TRIGGER IF NOT EXISTS order_created AFTER INSERT ON orders BEGIN
 INSERT INTO audit(actor,area,action,object,detail,at) SELECT who,'寄件','提交订单',new.number,new.carrier,at FROM event_actor;
END;
CREATE TRIGGER IF NOT EXISTS order_changed AFTER UPDATE ON orders BEGIN
 INSERT INTO audit(actor,area,action,object,detail,at)
 SELECT who,'寄件',CASE WHEN new.status='cancelled' AND new.refunded_at IS NOT NULL THEN '取消并模拟退款'
 WHEN new.status='cancelled' THEN '取消订单' WHEN new.status='shipped' THEN '寄出'
 WHEN old.paid_at IS NULL AND new.paid_at IS NOT NULL THEN '模拟支付' ELSE '接单' END,
 new.number,new.carrier||' · ¥'||printf('%.2f',new.fee_cents/100.0),at FROM event_actor;
END;
CREATE TRIGGER IF NOT EXISTS profile_changed AFTER UPDATE ON users BEGIN
 INSERT INTO audit(actor,area,action,object,detail,at) SELECT who,'账户',
 CASE WHEN new.enabled!=old.enabled THEN CASE new.enabled WHEN 1 THEN '恢复账号' ELSE '停用账号' END
 WHEN new.password_hash!=old.password_hash THEN '修改密码' ELSE '修改资料' END,new.username,'',at FROM event_actor;
END;
CREATE TRIGGER IF NOT EXISTS notice_added AFTER INSERT ON notices BEGIN
 INSERT INTO audit(actor,area,action,object,detail,at) SELECT who,'公告','发布公告',new.title,'',at FROM event_actor;
END;
CREATE TRIGGER IF NOT EXISTS notice_updated AFTER UPDATE ON notices BEGIN
 INSERT INTO audit(actor,area,action,object,detail,at) SELECT who,'公告','编辑公告',new.title,'',at FROM event_actor;
END;
CREATE TRIGGER IF NOT EXISTS notice_removed AFTER DELETE ON notices BEGIN
 INSERT INTO audit(actor,area,action,object,detail,at) SELECT who,'公告','删除公告',old.title,'',at FROM event_actor;
END;
