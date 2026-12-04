//! # v1
//!
//! This is the database spec files from geekorm v0.1 to v0.12

use anyhow::Result;
use geekorm::{Column, ColumnOptions, ColumnType, Columns, Table};

use crate::utils::database::v2::DatabaseV2;

/// This struct represents a database and is based on the `internal`
/// module of the `geekorm_derive` crate.
#[derive(Debug, Clone, serde::Deserialize)]
pub(crate) struct DatabaseV1 {
    /// The tables in the database
    pub tables: Vec<TableV1>,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub(crate) struct TableV1 {
    pub name: String,
    pub columns: ColumnsV1,
}

impl From<TableV1> for Table {
    fn from(value: TableV1) -> Self {
        Self {
            name: value.name,
            columns: value.columns.into(),
            database: None,
        }
    }
}

#[derive(Debug, Clone, serde::Deserialize)]
pub(crate) struct ColumnsV1 {
    pub columns: Vec<ColumnV1>,
}

impl From<ColumnsV1> for Columns {
    fn from(value: ColumnsV1) -> Self {
        Self::new(
            value
                .columns
                .into_iter()
                .filter(|column| !column.skip)
                .map(Column::from)
                .collect(),
        )
    }
}

#[derive(Debug, Clone, serde::Deserialize)]
pub(crate) struct ColumnV1 {
    name: String,
    column_type: ColumnTypeV1,
    alias: String,
    skip: bool,
}

impl From<ColumnV1> for Column {
    fn from(value: ColumnV1) -> Self {
        let (column_type, column_options) = match value.column_type {
            ColumnTypeV1::Text(opts) => (ColumnType::Text, opts),
            ColumnTypeV1::Integer(opts) => (ColumnType::Integer, opts),
            ColumnTypeV1::Blob(opts) => (ColumnType::Blob, opts),
            ColumnTypeV1::Identifier(opts) => (ColumnType::Text, opts),
            ColumnTypeV1::ForeignKey(opts) => (ColumnType::ForeignKey, opts),
        };

        let (column_options, foreign_key) = {
            let opts = ColumnOptions {
                primary_key: column_options.primary_key,
                unique: column_options.unique,
                not_null: column_options.not_null,
                auto_increment: column_options.auto_increment,
            };
            (opts, column_options.foreign_key)
        };

        Self {
            name: value.name,
            column_type,
            column_options,
            alias: Some(value.alias),
            foreign_key: Some(foreign_key),
            table_name: None,
        }
    }
}

#[derive(Debug, Clone, serde::Deserialize)]
pub(crate) enum ColumnTypeV1 {
    Identifier(ColumnOptionsV1),
    ForeignKey(ColumnOptionsV1),
    Text(ColumnOptionsV1),
    Integer(ColumnOptionsV1),
    Blob(ColumnOptionsV1),
}

#[derive(Debug, Clone, serde::Deserialize)]
pub(crate) struct ColumnOptionsV1 {
    primary_key: bool,
    foreign_key: String,
    unique: bool,
    not_null: bool,
    auto_increment: bool,
}

impl DatabaseV1 {
    /// Migrate helper
    pub fn migrate(self) -> Result<super::DatabaseV2> {
        let tables = self.tables.iter().map(|t| t.clone().into()).collect();
        let now = chrono::Utc::now();
        Ok(DatabaseV2 {
            name: String::from("Database"),
            tables,
            created_at: now,
            updated_at: now,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use geekorm::QueryBuilder;
    use geekorm_core::backends::TableInfo;
    use geekorm_core::migrations::{
        MigrationState,
        validate::{Validator, validate_database},
    };

    #[test]
    fn legacy_schema_excludes_skipped_fields() {
        let options = serde_json::json!({
            "primary_key": false,
            "foreign_key": "",
            "unique": false,
            "not_null": false,
            "auto_increment": false
        });
        let json = serde_json::json!({
            "tables": [{
                "name": "Users",
                "columns": {
                    "columns": [
                        {
                            "name": "name",
                            "column_type": { "Text": options.clone() },
                            "alias": "",
                            "skip": false
                        },
                        {
                            "name": "cached_label",
                            "column_type": { "Text": options },
                            "alias": "",
                            "skip": true
                        }
                    ]
                }
            }]
        });
        let legacy: DatabaseV1 = serde_json::from_value(json).unwrap();
        let database = legacy.migrate().unwrap();
        let table = &database.tables[0];

        assert_eq!(database.get_table_columns("Users"), vec!["name"]);
        let query = QueryBuilder::create().table(table).build().unwrap();
        assert_eq!(
            query.as_sql(),
            "CREATE TABLE IF NOT EXISTS Users (name TEXT);"
        );

        // A database with only the persisted field must not need a migration.
        let live_tables = vec![(
            "Users".to_string(),
            vec![TableInfo {
                name: "name".to_string(),
                coltype: "TEXT".to_string(),
                ..Default::default()
            }],
        )];
        let schema = geekorm_core::Database {
            tables: database.tables,
        };
        let mut validator = Validator {
            errors: Vec::new(),
            quick: false,
        };
        let state = validate_database(&live_tables, &schema, &mut validator).unwrap();
        assert!(matches!(state, MigrationState::UpToDate), "{state:?}");
        assert!(validator.errors.is_empty(), "{:?}", validator.errors);
    }
}
