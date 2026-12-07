use proc_macro2::{Span, TokenStream};
use quote::{ToTokens, quote};
use std::{
    any::{Any, TypeId},
    fmt::Debug,
};
use syn::{GenericArgument, Ident, Type, TypePath};

use crate::attr::{GeekAttribute, GeekAttributeKeys, GeekAttributeValue};
use crate::derive::column::{ColumnDerive, ColumnsDerive};

use geekorm_core::{PrimaryKey, Table};

#[derive(Debug, Clone)]
pub(crate) struct TableDerive {
    pub name: String,
    pub columns: ColumnsDerive,
    /// Database name
    pub database: Option<String>,
}

impl TableDerive {
    pub(crate) fn apply_attributes(&mut self, attributes: &Vec<GeekAttribute>) {
        for attr in attributes {
            if let Some(GeekAttributeKeys::Key) = &attr.key {
                if let Some(GeekAttributeValue::String(name)) = &attr.value {
                    self.name = name.to_string();
                }
            } else if let Some(GeekAttributeKeys::Rename) = &attr.key {
                if let Some(GeekAttributeValue::String(alias)) = &attr.value {
                    // Query builders use `name` as the physical table identifier.
                    self.name = alias.to_string();
                }
            } else if Some(GeekAttributeKeys::Database {}) == attr.key {
                if let Some(GeekAttributeValue::String(name)) = &attr.value {
                    self.database = Some(name.to_string());
                }
            }
        }
    }
}

impl ToTokens for TableDerive {
    fn to_tokens(&self, tokens: &mut proc_macro2::TokenStream) {
        let name = &self.name;
        let columns = &self.columns;
        let database = self.database.clone().unwrap_or("Database".to_string());

        tokens.extend(quote! {
            geekorm::Table {
                name: String::from(#name),
                columns: #columns,
                database: Some(String::from(#database)),
            }
        });
    }
}

impl From<TableDerive> for Table {
    fn from(value: TableDerive) -> Self {
        Table {
            name: value.name,
            columns: value.columns.into(),
            database: value.database,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::internal::TableState;

    #[test]
    fn schema_state() {
        let fields: [syn::Field; 3] = [
            syn::parse_quote! {
                #[geekorm(primary_key, auto_increment)]
                id: PrimaryKeyInteger
            },
            syn::parse_quote! {
                #[geekorm(foreign_key = "Users.id", rename = "author_id")]
                author: ForeignKey<i32, Users>
            },
            syn::parse_quote! {
                #[geekorm(skip)]
                cached_label: String
            },
        ];
        let columns = fields
            .iter()
            .map(|field| {
                let mut column = ColumnDerive::try_from(field).unwrap();
                column.table_name = Some("Posts".to_string());
                column
            })
            .collect::<Vec<_>>();
        let table = TableDerive {
            name: "Posts".to_string(),
            columns: ColumnsDerive::from(columns),
            database: Some("Blog".to_string()),
        };
        // Construct state directly so this test never touches the shared state file.
        let state = TableState {
            created_at: chrono::DateTime::<chrono::Utc>::UNIX_EPOCH,
            updated_at: chrono::DateTime::<chrono::Utc>::UNIX_EPOCH,
            tables: vec![table.into()],
        };
        let json = serde_json::to_value(state).unwrap();
        assert_eq!(
            json["tables"][0],
            serde_json::json!({
                "name": "Posts",
                "database": "Blog",
                "columns": {
                    "columns": [
                        {
                            "name": "id",
                            "column_type": "Integer",
                            "column_options": {
                                "primary_key": true,
                                "unique": false,
                                "not_null": false,
                                "auto_increment": true
                            },
                            "alias": null,
                            "foreign_key": null,
                            "table_name": "Posts"
                        },
                        {
                            "name": "author",
                            "column_type": "ForeignKey",
                            "column_options": {
                                "primary_key": false,
                                "unique": false,
                                "not_null": true,
                                "auto_increment": false
                            },
                            "alias": "author_id",
                            "foreign_key": "Users.id",
                            "table_name": "Posts"
                        }
                    ]
                }
            })
        );
    }
}
