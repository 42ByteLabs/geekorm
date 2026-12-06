//! # Update Query Builder
//!
//!

use crate::backends::SqliteBackendOptions;
use crate::builder::WhereClause;
use crate::builder::table::TableExpr;
use crate::values::values::ValueBindingMode;
use crate::{QueryBuilder, QueryType, ToSql, Value, Values};

impl QueryType {
    pub(crate) fn sql_update(&self, query: &QueryBuilder) -> String {
        let mut full_query = String::new();

        let mut columns: Vec<String> = Vec::new();
        let mut parameters = Values::new();

        if let Some(table) = query.find_table_default() {
            // Update or rollback
            full_query = match query.backend {
                crate::QueryBackend::Sqlite {
                    options: SqliteBackendOptions { transactions: true },
                } => format!("UPDATE OR ROLLBACK {} SET ", table.name),
                _ => format!("UPDATE {} SET ", table.name),
            };

            let values = query.values.values();
            assert_ne!(values.len(), 0);

            for nvalue in values {
                // Security: The column must be a column is knows
                let column = table.find_column(nvalue.name()).unwrap();
                // Get the column (might be an alias)
                let column_name = column.name_alias();

                // Skip PK or auto increment columns
                if column.column_options.primary_key {
                    continue;
                }

                // Add to Values
                // SECURITY: String values should never be directly inserted into the query
                let mut value_param = format!("{} = ", column_name);
                // This is to prevent SQL injection attacks
                // SECURITY: Parameterise all the values being passed in
                match query.values.binding_mode {
                    ValueBindingMode::Placeholder => {
                        value_param.push('?');
                    }
                    ValueBindingMode::Named => {
                        value_param.push_str(&format!(":{}", nvalue.name()));
                    }
                    ValueBindingMode::Numeric => {
                        let index = query
                            .values
                            .get_index(nvalue.name())
                            .expect("Failed to fetch value index");
                        value_param.push_str(&format!("?{}", index));
                    }
                }

                columns.push(value_param);
                parameters.push(nvalue.name().to_string(), nvalue.value().clone());
            }

            // Generate the column names
            full_query.push_str(&columns.join(", "));

            // WHERE
            // TODO(geekmasher): We only support updating by primary key
            if let Some(primary_key) = table.get_primary_key() {
                let primary_key_name = primary_key.name.clone();

                // SECURITY: primary keys need to parameters
                let mut pk_where = WhereClause::new();
                pk_where.push(primary_key_name, crate::QueryCondition::Eq);

                let where_clause = pk_where
                    .to_sql(query)
                    .expect("Update Query - PK building error");
                debug_assert_ne!(where_clause.len(), 0);

                full_query.push(' ');
                full_query.push_str(&where_clause);
            }
        }

        full_query.push(';');
        full_query
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backends::SqliteBackendOptions;
    use crate::{QueryType, ToSql, builder::table::Table};
    use crate::{
        backends::QueryBackend,
        builder::{
            QueryBuilder,
            columns::{Column, ColumnOptions, Columns},
            columntypes::ColumnType,
        },
    };

    fn table() -> Table {
        Table::new(
            "Test",
            Columns::new(vec![
                Column::from((
                    "id".to_string(),
                    ColumnType::Integer,
                    ColumnOptions::primary_key(),
                )),
                Column::from((
                    "name".to_string(),
                    ColumnType::Text,
                    ColumnOptions::unique(),
                )),
                Column::from(("email".to_string(), ColumnType::Text)),
                Column::from(("age".to_string(), ColumnType::Integer)),
            ])
            .into(),
        )
    }

    #[test]
    fn sqlite_update_query() {
        let table = table();
        let query = QueryBuilder::update()
            .table(&table)
            .add_value("id", "1")
            .add_value("name", "bob")
            .add_value("email", "bob@example.com")
            .build()
            .unwrap();

        // Named parameters by default
        assert_eq!(
            query.query,
            "UPDATE Test SET name = ?2, email = ?3 WHERE id = ?1;"
        );
        assert_eq!(query.values().len(), 3);
    }

    #[test]
    fn sqlite_renamed_update() {
        let table = Table::new(
            "Users",
            Columns::new(vec![
                Column {
                    alias: Some("user_id".to_string()),
                    ..Column::from((
                        "id".to_string(),
                        ColumnType::Integer,
                        ColumnOptions::primary_key(),
                    ))
                },
                Column {
                    alias: Some("full_name".to_string()),
                    ..Column::from(("name", ColumnType::Text))
                },
            ]),
        );
        for (mode, expected) in [
            (
                ValueBindingMode::Numeric,
                "UPDATE Users SET full_name = ?1 WHERE user_id = ?2;",
            ),
            (
                ValueBindingMode::Named,
                "UPDATE Users SET full_name = :name WHERE user_id = :id;",
            ),
            (
                ValueBindingMode::Placeholder,
                "UPDATE Users SET full_name = ? WHERE user_id = ?;",
            ),
        ] {
            let query = QueryBuilder::update()
                .table(&table)
                .set_value_mode(mode)
                .add_value("name", "Alice")
                .add_value("id", 1)
                .build()
                .unwrap();
            assert_eq!(query.as_sql(), expected);
            assert_eq!(
                query.values().get(&"name".to_string()),
                Some(&Value::Text("Alice".to_string()))
            );
            assert_eq!(
                query.values().get(&"id".to_string()),
                Some(&Value::Integer(1))
            );
        }
    }

    #[test]
    fn sqlite_update_with_null() {
        let table = table();
        let query = QueryBuilder::update()
            .table(&table)
            .add_value("id", "1")
            .add_value("name", "bob")
            .add_value("email", Value::Null)
            .build()
            .unwrap();

        // The trailing NULL must retain its numeric placeholder and binding.
        assert_eq!(
            query.query,
            "UPDATE Test SET name = ?2, email = ?3 WHERE id = ?1;"
        );
        assert_eq!(query.values().len(), 3);
        assert_eq!(
            query.values().values().last().unwrap().value(),
            &Value::Null
        );
    }

    #[test]
    fn sqlite_update_rollback() {
        let table = table();
        let query = QueryBuilder::update()
            .backend(QueryBackend::Sqlite {
                options: SqliteBackendOptions { transactions: true },
            })
            .table(&table)
            .add_value("id", "1")
            .add_value("name", "bob")
            .add_value("email", "bob@example.com")
            .build()
            .unwrap();

        assert_eq!(
            query.query,
            "UPDATE OR ROLLBACK Test SET name = ?2, email = ?3 WHERE id = ?1;"
        );
    }
}
