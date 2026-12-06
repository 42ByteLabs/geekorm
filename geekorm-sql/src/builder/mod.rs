//! # Query Builder module

pub mod columns;
pub mod columntypes;
pub mod conditions;
pub mod database;
pub mod joins;
pub mod ordering;
pub mod pagination;
pub mod queries;
pub mod table;
#[cfg(test)]
pub(crate) mod tests;

use std::collections::HashMap;
use std::fmt::format;

pub use conditions::{QueryCondition, WhereClause, WhereCondition};
pub use joins::{TableJoin, TableJoinOptions, TableJoins};
pub use ordering::{OrderClause, QueryOrder};
use table::Table;

use crate::{
    Column, Error, Query, QueryBackend, ToSql, Value, Values,
    builder::{pagination::Page, queries::transaction::TransactionQuery},
    query::BatchQueries,
    values::values::ValueBindingMode,
};
use columns::Columns;

use self::queries::alter::{AlterMode, AlterQuery};

/// Query Type enum
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum QueryType {
    /// Create Query
    Create,
    /// Count Query
    Count,
    /// Select Query
    Select,
    /// Insert Query
    Insert,
    /// Update Query
    Update,
    /// Delete Query
    Delete,
    /// Alter Query
    Alter,
    /// Transaction
    Transaction,
    /// Unknown Query
    #[default]
    Unknown,
}

/// Query struct
#[derive(Debug, Clone, Default)]
pub struct QueryBuilder<'a> {
    /// Query Backend
    pub(crate) backend: QueryBackend,
    /// Query type
    pub(crate) query_type: QueryType,

    /// Tables to query
    pub(crate) database: Vec<&'a Table>,
    /// Root table for this builder
    pub(crate) table: Option<&'a Table>,

    /// Query where conditions
    pub(crate) where_clause: WhereClause,
    pub(crate) where_condition_last: bool,

    /// Joins
    pub(crate) joins: TableJoins,

    /// Order by conditions
    pub(crate) order_by: OrderClause,

    /// Page
    pub(crate) page: Option<Page>,

    /// Data Values for the query
    pub(crate) values: Values,
    /// If the values should be ordered or named
    pub(crate) named_values: bool,

    /// For Alter queries
    pub(crate) alter: Option<AlterQuery>,
    /// For Transaction queries
    pub(crate) transaction: Option<TransactionQuery>,

    /// Errors during the process (report all at once)
    pub(crate) errors: Vec<String>,
}

impl ToSql for QueryType {
    fn to_sql(&self, query: &crate::QueryBuilder) -> Result<String, Error> {
        match self {
            QueryType::Create => Ok(self.sql_create(query)),
            QueryType::Select => Ok(self.sql_select(query)),
            QueryType::Count => Ok(self.sql_count(query)),
            QueryType::Insert => Ok(self.sql_insert(query)),
            QueryType::Update => Ok(self.sql_update(query)),
            QueryType::Delete => Ok(self.sql_delete(query)),
            QueryType::Alter => Ok(self.sql_alter(query)),
            QueryType::Transaction => Ok(self.sql_transaction(query)),
            QueryType::Unknown => Err(Error::QueryBuilderError {
                error: String::from("Unknown query type"),
                location: String::from("to_sql"),
            }),
        }
    }
}

impl<'a> QueryBuilder<'a> {
    /// Count query builder
    pub fn count() -> Self {
        Self {
            query_type: QueryType::Count,
            ..Default::default()
        }
    }
    /// Select query builder
    pub fn select() -> Self {
        Self {
            query_type: QueryType::Select,
            ..Default::default()
        }
    }

    /// Build a create query
    pub fn create() -> Self {
        Self {
            query_type: QueryType::Create,
            ..Default::default()
        }
    }

    /// Build a "get all rows" query
    pub fn all() -> Self {
        Self {
            query_type: QueryType::Select,
            ..Default::default()
        }
    }

    /// Build an insert query
    pub fn insert() -> Self {
        Self {
            query_type: QueryType::Insert,
            values: Values::new_with_binding_mode(ValueBindingMode::Numeric),
            ..Default::default()
        }
    }

    /// Build an UPDATE query.
    ///
    /// Update queries use named parametered for the query.
    pub fn update() -> Self {
        Self {
            query_type: QueryType::Update,
            values: Values::new_with_binding_mode(ValueBindingMode::Numeric),
            ..Default::default()
        }
    }

    /// Build a delete query
    pub fn delete() -> Self {
        Self {
            query_type: QueryType::Delete,
            ..Default::default()
        }
    }

    /// Alter query
    pub fn alter() -> AlterQuery {
        AlterQuery::new()
    }

    /// Transactions
    pub fn transaction() -> TransactionQuery {
        TransactionQuery::new()
    }

    /// Sets the Backend for the query
    pub fn backend(&mut self, backend: QueryBackend) -> &mut Self {
        self.backend = backend;
        self
    }

    /// Set the database to query
    pub fn database(&mut self, database: Vec<&'a Table>) -> &mut Self {
        self.database = database;
        self
    }

    /// Set the table to query
    pub fn table(&mut self, table: &'a Table) -> &mut Self {
        if self.table.is_none() {
            self.table = Some(table);
        }
        if !self.database.iter().any(|t| t.name == table.name) {
            self.database.push(table);
        }
        self
    }

    /// Get the current table name, blank if no table is set
    pub fn get_table_name(&self) -> &str {
        match self.table {
            Some(t) => &t.name,
            None => "",
        }
    }

    /// Add a value to the list of values for parameterized queries
    pub fn add_value(&mut self, column: &str, value: impl Into<Value>) -> &mut Self {
        if let Some(table) = self.table {
            // TODO(geekmasher): What happens with values used for joins?

            // SECURITY: Names of values has to be in a table
            if table.find_column(column).is_none() {
                self.set_error(Error::QueryBuilderError {
                    error: format!("column '{}' does not exist", column),
                    location: String::from("QueryBuilder::add_value"),
                });
                return self;
            }

            self.values.push(column.to_string(), value.into());
        }
        self
    }

    /// Set the value binding mode
    pub(crate) fn set_value_mode(&mut self, mode: ValueBindingMode) -> &mut Self {
        self.values.binding_mode = mode;
        self
    }

    /// Add an AND condition to the where clause
    pub fn and(&mut self) -> &mut Self {
        match self.where_clause.push_condition(WhereCondition::And) {
            Ok(_) => {
                self.where_condition_last = true;
            }
            Err(e) => {
                self.set_error(e);
            }
        }
        self
    }

    /// Add an OR condition to the where clause
    pub fn or(&mut self) -> &mut Self {
        match self.where_clause.push_condition(WhereCondition::Or) {
            Ok(_) => {
                self.where_condition_last = true;
            }
            Err(e) => {
                self.set_error(e);
            }
        }
        self
    }

    /// The underlying function to add a where clause
    fn add_where(&mut self, column: &str, condition: QueryCondition, value: Value) {
        let mut column_name: &str = column;

        // Check if there is a `.` in the column name
        let table = if let Some((ftable, fcolumn)) = column.split_once('.') {
            match self.joins.get(ftable) {
                Some(TableJoin::Join { .. }) => {
                    column_name = fcolumn;
                    self.find_table(ftable).expect("No join table found")
                }
                _ => {
                    self.set_error(Error::QueryBuilderError {
                        error: format!("Table `{}` does not exist", ftable),
                        location: String::from("where_eq"),
                    });

                    self.database
                        .iter()
                        .find(|t| t.name == ftable)
                        .clone()
                        .unwrap()
                }
            }
        } else if let Some(table) = self.find_table_default() {
            table
        } else {
            self.set_error(Error::QueryBuilderError {
                error: String::from("No table specified"),
                location: String::from("where_eq"),
            });
            return;
        };

        if self.validate_table_column(column_name).is_err() {
            self.set_error(Error::QueryBuilderError {
                error: format!(
                    "Column `{column_name}` does not exist in table `{}`",
                    table.name
                ),
                location: String::from("where_eq"),
            });
        }

        // Check if the last condition was set
        if !self.where_clause.is_empty() && !self.where_condition_last {
            // Use the default where condition
            if let Err(err) = self.where_clause.push_condition(WhereCondition::default()) {
                self.set_error(err);
            }
        }

        self.add_value(column, value);
        self.where_clause.push(column.to_string(), condition);
        self.where_condition_last = false;
    }

    /// Where clause for equals
    pub fn where_eq(&mut self, column: &str, value: impl Into<Value>) -> &mut Self {
        QueryBuilder::add_where(self, column, QueryCondition::Eq, value.into());
        self
    }

    /// Where clause for not equals
    pub fn where_ne(&mut self, column: &str, value: impl Into<Value>) -> &mut Self {
        QueryBuilder::add_where(self, column, QueryCondition::Ne, value.into());
        self
    }

    /// Where clause for like
    pub fn where_like(&mut self, column: &str, value: impl Into<Value>) -> &mut Self {
        QueryBuilder::add_where(self, column, QueryCondition::Like, value.into());
        self
    }

    /// Where clause for greater than
    pub fn where_gt(&mut self, column: &str, value: impl Into<Value>) -> &mut Self {
        QueryBuilder::add_where(self, column, QueryCondition::Gt, value.into());
        self
    }

    /// Where clause for less than
    pub fn where_lt(&mut self, column: &str, value: impl Into<Value>) -> &mut Self {
        QueryBuilder::add_where(self, column, QueryCondition::Lt, value.into());
        self
    }

    /// Where clause for greater than or equal to
    pub fn where_gte(&mut self, column: &str, value: impl Into<Value>) -> &mut Self {
        QueryBuilder::add_where(self, column, QueryCondition::Gte, value.into());
        self
    }

    /// Where clause for less than or equal to
    pub fn where_lte(&mut self, column: &str, value: impl Into<Value>) -> &mut Self {
        QueryBuilder::add_where(self, column, QueryCondition::Lte, value.into());
        self
    }

    /// Where Primary Key
    pub fn where_primary_key(&mut self, value: impl Into<Value>) -> &mut Self {
        if let Some(table) = self.find_table("self") {
            let pk = table.get_primary_key().unwrap();
            self.where_eq(&pk.name(), value.into());
        } else {
            self.set_error(Error::QueryBuilderError {
                error: String::from("No table specified"),
                location: String::from("where_primary_key"),
            });
        }
        self
    }

    /// Adds a table to join with the current table
    ///
    /// Current Restrictions:
    /// - INNER JOINS only
    /// - One join per table
    pub fn join(&mut self, right: impl Into<&'a Table>) -> &mut Self {
        let right_table = right.into();

        // TODO(geekmasher): Support recursive joins
        if let Some(left_table) = self.find_table_default() {
            if left_table.name == right_table.name {
                self.set_error(Error::QueryBuilderError {
                    error: String::from("Left and Right tables are the same"),
                    location: String::from("join"),
                });
                return self;
            }

            // Add the table to the database
            self.table(right_table);

            // images_id
            if let Some(left_fk) = left_table.get_foreign_key(right_table.name.to_string()) {
                let right_pk = right_table
                    .get_primary_key()
                    .expect("Failed to get right side FK");

                // Create a Join Table
                self.joins.push(TableJoin::new(
                    left_table.get_fullname(&left_fk.name),
                    right_table.get_fullname(&right_pk.name),
                ));
            } else {
                self.set_error(Error::QueryBuilderError {
                    error: format!(
                        "Column `{}` does not exist in table `{}`",
                        left_table.name, right_table.name
                    ),
                    location: String::from("join"),
                });
            }
        } else {
            self.set_error(Error::QueryBuilderError {
                error: String::from("No table specified"),
                location: String::from("join"),
            });
        }
        self
    }

    /// Filter the query by multiple fields
    pub fn filter(&mut self, fields: Vec<(&str, impl Into<Value>)>) -> &mut Self {
        let length = fields.len();
        let mut current = 0;

        for (field, value) in fields {
            if field.starts_with("=") {
                let field = &field[1..];
                self.where_eq(field, value.into());
            } else if field.starts_with("~") {
                let field = &field[1..];
                self.where_like(field, value.into());
            } else if field.starts_with("!") {
                let field = &field[1..];
                self.where_ne(field, value.into());
            } else {
                // Default to WHERE field = value with an OR operator
                self.where_eq(field, value.into());
                // TODO:

                if current != length - 1 {
                    self.or();
                }
            }

            current += 1;
        }
        self
    }

    /// Order the query by a particular column
    pub fn order_by(&mut self, column: &str, order: QueryOrder) -> &mut Self {
        match self.validate_table_column(column) {
            Ok(true) => self.order_by.push(column.to_string(), order),
            Ok(false) => {
                self.set_error(Error::QueryBuilderError {
                    error: format!(
                        "Column `{column}` does not exist in table `{}`",
                        self.find_table("self").unwrap().name
                    ),
                    location: String::from("order_by"),
                });
            }
            Err(e) => {
                self.set_error(e);
            }
        }
        // TODO(geekmasher): What if there is no table?
        self
    }

    /// Find a table in the database
    fn find_table(&self, table: &str) -> Option<&'a Table> {
        self.database.iter().find(|t| t.name == table).map(|t| &**t)
    }

    /// Find the "default" or "root" table
    fn find_table_default(&self) -> Option<&'a Table> {
        if self.table.is_some() {
            self.table
        } else if !self.database.is_empty() {
            self.database.first().cloned()
        } else {
            None
        }
    }

    /// Resolve SQL identifiers without changing the names used for bindings.
    pub(crate) fn physical_column_name(&self, name: &str) -> String {
        let (table, column, qualifier) = if let Some((table_name, column)) = name.split_once('.') {
            (self.find_table(table_name), column, Some(table_name))
        } else {
            (self.find_table_default(), name, None)
        };
        let physical_name = table
            .and_then(|table| table.find_column(column))
            .map(Column::name_alias)
            .unwrap_or_else(|| column.to_string());
        match qualifier {
            Some(table_name) => format!("{table_name}.{physical_name}"),
            None => physical_name,
        }
    }

    fn validate_table_column(&self, column: &str) -> Result<bool, Error> {
        if let Some(table) = self.find_table_default() {
            Ok(table.columns.contains(column))
        } else {
            Err(Error::QueryBuilderError {
                error: String::from("No table specified"),
                location: String::from("validate_table_column"),
            })
        }
    }

    /// Pagination using a page (cursor)
    pub fn page(&mut self, page: impl Into<Page>) -> &mut Self {
        self.page = Some(page.into());
        self
    }

    /// Add a limit to the query
    pub fn limit(&mut self, limit: u32) -> &mut Self {
        if limit != 0 {
            self.page.get_or_insert(Page::new());
            if let Some(page) = self.page.as_mut() {
                page.limit = limit;
            }
        } else {
            self.set_error(Error::QueryBuilderError {
                error: String::from("Limit cannot be 0"),
                location: String::from("limit"),
            });
        }
        self
    }

    /// Add an offset to the query manually
    /// Its recommended to use `.page()` versus offset
    ///
    /// In v0.13 this changed from calculating based off the limt set but now its an absolute offset
    pub fn offset(&mut self, offset: u32) -> &mut Self {
        self.page.get_or_insert(Page::new());
        if let Some(page) = self.page.as_mut() {
            page.absolute_offset = Some(offset);
        }
        self
    }

    /// Set internal error
    fn set_error(&mut self, error: Error) {
        self.errors.push(error.to_string());
    }

    /// Build a Query from the QueryBuilder
    pub fn build(&self) -> Result<Query, crate::Error> {
        if !self.errors.is_empty() {
            return Err(crate::Error::from(&self.errors));
        }

        let query = Query {
            query: self.query_type.to_sql(self)?,
            query_type: self.query_type.clone(),
            values: self.values.clone(),
        };

        Ok(query)
    }
}
