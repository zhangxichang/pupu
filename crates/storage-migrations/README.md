# 数据库迁移

迁移 SQL 放在 `sql/`，由 Atlas 根据仓库根目录的 `schema.lt.hcl` 生成。

## 生成迁移

修改 `schema.lt.hcl` 后，在仓库根目录执行：

```bash
atlas migrate diff --env local
```

## 加入迁移列表

生成后，更新 `MIGRATION_ARRAY`，按时间从旧到新追加：

```rust
const MIGRATION_ARRAY: &[rusqlite_migration::M] = &[
    rusqlite_migration::M::up(include_str!("../sql/<timestamp>.sql")),
    rusqlite_migration::M::up(include_str!("../sql/<timestamp>.sql")),
];
```
