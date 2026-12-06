//! # Create Query Builder

use crate::builder::table::TableExpr;
use crate::{Column, Error, QueryBuilder, QueryType, ToSql};

fn foreign_key(full_query: &mut String, foreign_keys: Vec<&Column>) {
    let mut keys = Vec::new();
    for foreign_key in foreign_keys {
        let (ctable, ccolumn) = foreign_key
            .get_foreign_key()
            .expect("Failed to get FK in create query");

        keys.push(format!(
            "FOREIGN KEY ({}) REFERENCES {} ({})",
            foreign_key.name_alias(),
            ctable,
            ccolumn
        ));
    }
    full_query.push_str(&keys.join(", "));
}

impl QueryType {
    pub(crate) fn sql_create(&self, query: &QueryBuilder) -> String {
        let mut full_query = String::new();

        if let Some(table) = query.find_table_default() {
            full_query.push_str(&format!("CREATE TABLE IF NOT EXISTS {} (", table.name));

            debug_assert!(
                !table.columns.is_empty(),
                "missing columns for '{}' table",
                table.name
            );

            // Columns with types
            table.columns.to_sql_stream(&mut full_query, query).unwrap();

            let fkeys = table.get_foreign_keys();
            if !fkeys.is_empty() {
                full_query.push_str(", ");
                foreign_key(&mut full_query, fkeys);
            }
        }

        full_query.push_str(");");

        full_query
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        QueryType, Table,
        builder::{
            QueryBuilder,
            columns::{Column, ColumnOptions, Columns},
            columntypes::ColumnType,
            tests::{table_images, table_users},
        },
    };

    #[test]
    fn sqlite_create_query() {
        let table = table_images();
        let query = QueryBuilder::create()
            .table(&table)
            .build()
            .expect("Failed to create query");

        assert_eq!(
            query.query.as_str(),
            "CREATE TABLE IF NOT EXISTS Images (id INTEGER PRIMARY KEY AUTOINCREMENT, title TEXT, url TEXT);"
        );
    }

    #[test]
    fn sqlite_create_joins() {
        let table = table_users();

        let query = QueryBuilder::create()
            .table(&table)
            .build()
            .expect("Failed to create query");

        assert_eq!(
            query.as_sql(),
            "CREATE TABLE IF NOT EXISTS Users (id INTEGER PRIMARY KEY AUTOINCREMENT, username TEXT, email TEXT NOT NULL UNIQUE, roles INTEGER, profile INTEGER, FOREIGN KEY (roles) REFERENCES Roles (id), FOREIGN KEY (profile) REFERENCES Images (id));"
        );
    }

    #[test]
    fn sqlite_create_foreign_keys() {
        let user_table = crate::builder::tests::table_users();
        let roles_table = crate::builder::tests::table_roles();
        let images_table = crate::builder::tests::table_images();

        let query = QueryBuilder::create()
            .table(&user_table)
            .table(&roles_table)
            .table(&images_table)
            .build()
            .expect("Failed to create query");

        assert_eq!(
            query.as_sql(),
            "CREATE TABLE IF NOT EXISTS Users (id INTEGER PRIMARY KEY AUTOINCREMENT, username TEXT, email TEXT NOT NULL UNIQUE, roles INTEGER, profile INTEGER, FOREIGN KEY (roles) REFERENCES Roles (id), FOREIGN KEY (profile) REFERENCES Images (id));"
        );
    }

    #[test]
    fn sqlite_foreign_keys() {
        let user_table = crate::builder::tests::table_users();
        let fkeys = user_table.get_foreign_keys();

        assert_eq!(fkeys.len(), 2);

        let mut stream = String::new();
        foreign_key(&mut stream, fkeys);
        assert_eq!(
            stream.as_str(),
            "FOREIGN KEY (roles) REFERENCES Roles (id), FOREIGN KEY (profile) REFERENCES Images (id)"
        )
    }
}
