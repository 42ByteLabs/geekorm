//! # Select Query Builder

use crate::builder::table::TableExpr;
use crate::{QueryBuilder, QueryType, ToSql};

impl QueryType {
    pub(crate) fn sql_select(&self, query: &QueryBuilder) -> String {
        let mut full_query = String::new();

        // Resolve the rest of the query, and append if necessary
        if let Some(table) = query.find_table_default() {
            full_query.push_str("SELECT ");

            table.columns.to_sql_stream(&mut full_query, query).unwrap();

            // FROM {table}
            let mut table = TableExpr::new(table.name.clone());
            if let Some(ref alias) = table.alias {
                table.alias(alias.clone());
            }
            table.to_sql_stream(&mut full_query, query).unwrap();

            // JOIN
            query.joins.to_sql_stream(&mut full_query, query).unwrap();

            // WHERE {where_clause}
            query
                .where_clause
                .to_sql_stream(&mut full_query, query)
                .unwrap();

            // ORDER BY {order_by}
            query
                .order_by
                .to_sql_stream(&mut full_query, query)
                .unwrap();

            // LIMIT {limit} OFFSET {offset}
            if let Some(page) = query.page.as_ref() {
                page.to_sql_stream(&mut full_query, query).unwrap();
            }

            // End
            full_query = full_query.trim().to_string();
            full_query.push(';');
        }
        full_query
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        QueryOrder, QueryType, ToSql, Value, Values,
        backends::{QueryBackend, SqliteBackendOptions},
        builder::{
            columns::{Column, ColumnOptions, Columns},
            columntypes::ColumnType,
            table::Table,
            tests::{table_images, table_users},
        },
    };

    #[test]
    fn sqlite_select_basic() {
        let table = table_images();
        let query = QueryBuilder::select()
            .table(&table)
            .build()
            .expect("Failed to build basic SQL query");

        assert_eq!(query.query, "SELECT id, title, url FROM Images;");
    }

    #[test]
    fn sqlite_select_where() {
        let table = table_images();
        let query = QueryBuilder::select()
            .table(&table)
            .where_eq("title", "test")
            .build()
            .unwrap();

        assert_eq!(query.values.len(), 1);
        assert_eq!(
            query.query,
            "SELECT id, title, url FROM Images WHERE title = ?;"
        );

        let mut values = Values::new();
        values.push("title".to_string(), Value::from("test"));
        assert_eq!(query.values, values);
    }

    #[test]
    fn sqlite_select_where_pk() {
        let table = table_images();
        let query = QueryBuilder::select()
            .table(&table)
            .set_value_mode(crate::values::values::ValueBindingMode::Named)
            .where_eq("id", 42)
            .build()
            .unwrap();

        assert_eq!(query.values.len(), 1);
        assert_eq!(
            query.query,
            "SELECT id, title, url FROM Images WHERE id = :id;"
        );
    }

    #[test]
    fn sqlite_order_clause() {
        let table = table_images();
        let query = QueryBuilder::select()
            .backend(QueryBackend::Sqlite {
                options: SqliteBackendOptions::default(),
            })
            .table(&table)
            .order_by("title", QueryOrder::Asc)
            .order_by("url", QueryOrder::Desc)
            .build()
            .unwrap();

        assert_eq!(
            query.query,
            "SELECT id, title, url FROM Images ORDER BY title ASC, url DESC;"
        );
    }

    #[test]
    fn sqlite_column_rename() {
        use geekorm::prelude::{GeekConnector, QueryBuilderTrait, TableBuilder, TablePrimaryKey};

        #[derive(geekorm::Table, Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
        struct RenamedFieldUsers {
            #[geekorm(primary_key, auto_increment)]
            id: geekorm::PrimaryKeyInteger,
            #[geekorm(rename = "full_name")]
            name: String,
        }

        let table = RenamedFieldUsers::table();
        assert_eq!(
            table.columns.get("name").unwrap().alias.as_deref(),
            Some("full_name")
        );
        assert_eq!(table.columns.get("id").unwrap().alias, None);
        assert_eq!(
            RenamedFieldUsers::query_select().build().unwrap().as_sql(),
            "SELECT id, full_name AS name FROM RenamedFieldUsers;"
        );
        let user = RenamedFieldUsers {
            name: "John Doe".to_string(),
            ..Default::default()
        };
        assert_eq!(
            RenamedFieldUsers::query_insert(&user).as_sql(),
            "INSERT INTO RenamedFieldUsers (full_name) VALUES (?1);"
        );
    }

    #[test]
    fn sqlite_table_rename() {
        use geekorm::prelude::{
            ForeignKey, GeekConnector, QueryBuilderTrait, TableBuilder, TablePrimaryKey,
        };

        #[derive(geekorm::Table, Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
        #[geekorm(rename = "renamed_users")]
        struct RenamedTableUsers {
            #[geekorm(primary_key, auto_increment)]
            id: geekorm::PrimaryKeyInteger,
        }

        #[derive(geekorm::Table, Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
        struct RenamedTablePosts {
            #[geekorm(primary_key, auto_increment)]
            id: geekorm::PrimaryKeyInteger,
            #[geekorm(foreign_key = "renamed_users.id")]
            author: ForeignKey<i32, RenamedTableUsers>,
        }

        assert_eq!(
            RenamedTableUsers::query_select().build().unwrap().as_sql(),
            "SELECT id FROM renamed_users;"
        );
        assert_eq!(
            RenamedTableUsers::query_create().build().unwrap().as_sql(),
            "CREATE TABLE IF NOT EXISTS renamed_users (id INTEGER PRIMARY KEY AUTOINCREMENT);"
        );
        assert_eq!(
            RenamedTablePosts::query_select()
                .join(RenamedTableUsers::table())
                .build()
                .unwrap()
                .as_sql(),
            "SELECT RenamedTablePosts.id, RenamedTablePosts.author, renamed_users.id FROM RenamedTablePosts JOIN renamed_users ON RenamedTablePosts.author = renamed_users.id;"
        );
    }

    #[test]
    fn sqlite_derived_join() {
        use geekorm::prelude::{
            ForeignKey, GeekConnector, QueryBuilderTrait, TableBuilder, TablePrimaryKey,
        };

        #[derive(geekorm::Table, Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
        struct JoinUsers {
            #[geekorm(primary_key, auto_increment)]
            id: geekorm::PrimaryKeyInteger,
        }

        #[derive(geekorm::Table, Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
        struct JoinPosts {
            #[geekorm(primary_key, auto_increment)]
            id: geekorm::PrimaryKeyInteger,
            #[geekorm(foreign_key = "JoinUsers.id")]
            author: ForeignKey<i32, JoinUsers>,
        }

        let query = JoinPosts::query_select()
            .join(JoinUsers::table())
            .build()
            .unwrap();

        assert_eq!(
            query.as_sql(),
            "SELECT JoinPosts.id, JoinPosts.author, JoinUsers.id FROM JoinPosts JOIN JoinUsers ON JoinPosts.author = JoinUsers.id;"
        );
    }

    #[test]
    fn sqlite_inner_join() {
        let table = table_users();
        let image_table = table_images();

        let query = QueryBuilder::select()
            .table(&table)
            .join(&image_table)
            .build()
            .unwrap();

        assert_eq!(
            query.query,
            "SELECT Users.id, Users.username, Users.email, Users.roles, Users.profile, Images.id, Images.title, Images.url FROM Users JOIN Images ON Users.profile = Images.id;"
        );
    }
}
