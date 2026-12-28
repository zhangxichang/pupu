use rusqlite_migration::{M, Migrations};

pub const MIGRATIONS: Migrations = Migrations::from_slice(MIGRATION_ARRAY);

const MIGRATION_ARRAY: &[M] = &[M::up(include_str!("../../../drizzle/0000_init.sql"))];
