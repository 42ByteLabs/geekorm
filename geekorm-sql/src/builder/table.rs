//! # Table Expression

use serde::{Deserialize, Serialize};

use super::columns::{Column, Columns};
use crate::{ColumnType, ToSql};

/// Table structure representing a database table.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Table {
    /// Name of the table
    pub name: String,
    /// Columns in the table
    pub columns: Columns,
    /// Name of the database this table is used with
    /// If None, its the current database
    pub database: Option<String>,
}

impl Table {
    /// Create a new table with the given name and columns.
    pub fn new(name: impl Into<String>, columns: Columns) -> Self {
        let name = name.into();
        let mut new_columns = columns.clone();
        for column in new_columns.columns.iter_mut() {
            column.table_name = Some(name.clone());
        }

        Table {
            name,
            columns: new_columns,
            database: None,
        }
    }

    /// Add a column to the table.
    pub fn add_column(&mut self, column: &Column) {
        let mut col = column.clone();
        col.table_name = Some(self.name.clone());

        self.columns.columns.push(col);
    }

    /// Is the table column valid?
    pub fn is_valid_column(&self, name: &str) -> bool {
        self.columns.contains(name)
    }

    /// Get the primary key column, if it exists.
    pub fn get_primary_key(&self) -> Option<&Column> {
        self.columns
            .columns
            .iter()
            .find(|col| col.column_options.primary_key)
    }

    /// Get all of the foreign keys in the table
    pub fn get_foreign_keys(&self) -> Vec<&Column> {
        self.columns
            .columns
            .iter()
            .filter(|col| matches!(col.column_type(), ColumnType::ForeignKey))
            .collect()
    }

    /// Get a foreign key column by its name
    pub fn get_foreign_key(&self, name: String) -> Option<&Column> {
        self.columns.columns.iter().find(|col| {
            // TODO(geekmasher): Is there a better way?
            if let Some((table, column)) = col.get_foreign_key() {
                table == name || format!("{}.{}", table, column) == name
            } else {
                false
            }
        })
    }

    /// Get a column by its name or alias
    pub fn find_column(&self, name: &str) -> Option<&Column> {
        self.columns
            .columns
            .iter()
            .find(|col| col.name == name || col.alias.as_deref() == Some(name))
    }

    /// Get the full name of a column in the format "table.column"
    pub fn get_fullname(&self, column: &str) -> String {
        let column = self
            .find_column(column)
            .map(Column::name_alias)
            .unwrap_or_else(|| column.to_string());
        format!("{}.{}", self.name, column)
    }
}

/// Table expression for SQL queries.
#[derive(Debug, Clone, Default)]
pub struct TableExpr {
    /// Table name
    pub name: String,
    /// Alias for the table
    pub alias: Option<String>,
}

impl ToSql for TableExpr {
    /// Generate the SQL for the table expression
    fn sql(&self) -> String {
        if let Some(ref alias) = self.alias {
            format!("{} AS {}", self.name.to_string(), alias.to_string())
        } else {
            self.name.clone()
        }
    }

    fn to_sql_stream(
        &self,
        stream: &mut String,
        _query: &super::QueryBuilder,
    ) -> Result<(), crate::Error> {
        if !stream.is_empty() && !stream.ends_with(' ') {
            stream.push(' ');
        }

        stream.push_str("FROM ");
        stream.push_str(&self.sql());
        Ok(())
    }
}

impl TableExpr {
    /// Create a new table expression
    pub fn new(name: impl Into<String>) -> Self {
        TableExpr {
            name: name.into(),
            alias: None,
        }
    }

    /// Set the alias for the table expression
    pub fn alias(&mut self, alias: impl Into<String>) {
        self.alias = Some(alias.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::QueryBuilder;

    #[test]
    fn test_table() {
        let table = TableExpr::new("users");
        let mut sql = String::new();
        table
            .to_sql_stream(&mut sql, &QueryBuilder::default())
            .unwrap();
        assert_eq!(sql, "FROM users");
    }

    #[test]
    fn legacy_table_literal() {
        // Historical generated migration modules use this exhaustive literal.
        let table = Table {
            name: "Users".to_string(),
            columns: Columns::new(vec![]),
            database: None,
        };
        assert_eq!(table.name, "Users");
    }

    #[test]
    fn sqlite_join_qualifies_appended_columns() {
        let users = Table::new(
            "Users",
            Columns::new(vec![Column::from((
                "id".to_string(),
                ColumnType::Integer,
                crate::ColumnOptions::primary_key(),
            ))]),
        );
        let mut posts = Table::new(
            "Posts",
            Columns::new(vec![Column::new_foreign_key("author", "Users.id")]),
        );
        let id = Column::from(("id", ColumnType::Integer));
        posts.add_column(&id);

        assert_eq!(id.table_name, None);
        assert_eq!(
            posts.find_column("id").unwrap().table_name.as_deref(),
            Some("Posts")
        );
        let query = QueryBuilder::select()
            .table(&posts)
            .join(&users)
            .build()
            .unwrap();
        assert_eq!(
            query.as_sql(),
            "SELECT Posts.author, Posts.id, Users.id FROM Posts JOIN Users ON Posts.author = Users.id;"
        );
    }

    #[test]
    fn test_table_expr_alias() {
        let mut table = TableExpr::new("users");
        table.alias("u".to_string());
        let mut sql = String::new();
        table
            .to_sql_stream(&mut sql, &QueryBuilder::default())
            .unwrap();
        assert_eq!(sql, "FROM users AS u");
    }
}
