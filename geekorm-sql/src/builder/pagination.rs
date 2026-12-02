//! # GeekORM Pages

use crate::ToSql;

/// Default limit for max page size
const DEFAULT_LIMIT: u32 = 100;

/// Page struct for pagination.
///
/// This is a simple struct to handle pagination for queries.
#[derive(Debug, Clone)]
pub struct Page {
    pub(super) page: Option<u32>,
    pub(super) limit: u32,
    pub(super) total: u32,

    /// This is only used in cases where the dev is setting the offset themselves
    pub(super) absolute_offset: Option<u32>,
}

impl Page {
    /// Create a new Page instance
    pub fn new() -> Self {
        Page {
            page: None,
            limit: DEFAULT_LIMIT,
            total: 0,
            absolute_offset: None,
        }
    }
    /// Update current page to the next page
    pub fn next(&mut self) {
        // Don't overflow the page number, reset to 0
        if let Some(page_num) = self.page.as_mut() {
            if *page_num != u32::MAX - 1 {
                *page_num += 1;
            }
        } else {
            self.page = Some(0);
        }
    }
    /// Update current page to the previous page
    pub fn prev(&mut self) {
        if let Some(page_num) = self.page.as_mut() {
            if *page_num != 0 {
                *page_num -= 1;
            }
        }
    }
    /// Page number (defaults to 0)
    pub fn page(&self) -> u32 {
        self.page.unwrap_or_default()
    }
    /// Limit the rows accessed
    pub fn limit(&self) -> u32 {
        self.limit
    }
    /// Offset for the query
    pub fn offset(&self) -> u32 {
        if let Some(absolute_offset) = self.absolute_offset {
            return absolute_offset;
        }

        if let Some(page_num) = self.page {
            page_num * self.limit
        } else {
            0
        }
    }
    /// Total number of pages
    pub fn pages(&self) -> u32 {
        if self.total == 0 {
            0
        } else {
            (self.total as f64 / self.limit as f64).ceil() as u32
        }
    }
    /// Get total number of rows (defaults to 0)
    pub fn total(&self) -> u32 {
        self.total
    }
    /// Set the total number of rows
    pub fn set_total(&mut self, total: u32) {
        self.total = total;
    }

    /// Get the maximum number of pages based on the total number of rows
    pub fn max(&self) -> u32 {
        if self.total == 0 {
            0
        } else {
            (self.total as f64 / self.limit as f64).ceil() as u32
        }
    }
}

impl Default for Page {
    fn default() -> Self {
        Page {
            page: None,
            limit: DEFAULT_LIMIT,
            total: 0,
            absolute_offset: None,
        }
    }
}

impl ToSql for Page {
    fn to_sql(
        &self,
        _query: &crate::prelude::QueryBuilder,
    ) -> Result<String, crate::prelude::Error> {
        let mut sql = String::new();

        // LIMIT {limit} [OFFSET {offset}]
        sql.push_str("LIMIT ");
        sql.push_str(&self.limit().to_string());

        let offset = self.offset();
        if offset != 0 {
            sql.push_str(" OFFSET ");
            sql.push_str(&offset.to_string());
        }
        Ok(sql)
    }

    fn to_sql_stream(
        &self,
        stream: &mut String,
        query: &super::QueryBuilder,
    ) -> Result<(), crate::Error> {
        if !stream.ends_with(' ') {
            stream.push(' ');
        }

        stream.push_str(&self.to_sql(query).unwrap());
        Ok(())
    }
}

impl From<&Page> for Page {
    fn from(value: &Page) -> Self {
        value.clone()
    }
}

impl From<u32> for Page {
    fn from(value: u32) -> Self {
        let page = if value == u32::MAX { 0 } else { value };
        Page {
            page: Some(page),
            limit: DEFAULT_LIMIT,
            ..Default::default()
        }
    }
}
impl From<Option<u32>> for Page {
    fn from(value: Option<u32>) -> Self {
        if let Some(page) = value {
            Page::from(page)
        } else {
            Page::new()
        }
    }
}

impl From<(u32, u32)> for Page {
    fn from(p: (u32, u32)) -> Self {
        let mut page = Page::from(p.0);

        let limit = if p.1 > DEFAULT_LIMIT {
            DEFAULT_LIMIT
        } else {
            p.1
        };
        page.limit = limit;
        page
    }
}

impl From<(Option<u32>, Option<u32>)> for Page {
    fn from(value: (Option<u32>, Option<u32>)) -> Self {
        let mut page = Page::from(value.0);
        if let Some(limit) = value.1 {
            let limit = if limit > DEFAULT_LIMIT {
                DEFAULT_LIMIT
            } else {
                limit
            };
            page.limit = limit;
        }
        page
    }
}

/// Implement From for Page (page, limit, total)
impl From<(Option<u32>, Option<u32>, u32)> for Page {
    fn from(value: (Option<u32>, Option<u32>, u32)) -> Self {
        let mut page = Page::from((value.0, value.1));
        page.set_total(value.2);
        page
    }
}

impl From<usize> for Page {
    fn from(value: usize) -> Self {
        Page::from(value as u32)
    }
}

impl From<i32> for Page {
    fn from(value: i32) -> Self {
        if value.is_negative() || value == i32::MAX {
            Page::new()
        } else {
            Page::from(value as u32)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::QueryBuilder;

    #[test]
    fn test_limit() {
        let page = Page::from(0);
        let sql = page.sql();
        assert_eq!(sql, " LIMIT 100");
    }

    #[test]
    fn test_offset() {
        let page = Page::from(1);
        let sql = page.sql();
        assert_eq!(sql, " LIMIT 100 OFFSET 100");
    }

    #[test]
    fn test_cursor() {
        let mut page = Page::new();

        page.next();
        assert_eq!(page.page(), 0);
        assert_eq!(page.offset(), 0);
        page.next();
        assert_eq!(page.page(), 1);
        assert_eq!(page.offset(), 100);
        page.next();
        assert_eq!(page.page(), 2);
        assert_eq!(page.offset(), 200);
    }

    #[test]
    fn test_sql() {
        let table = crate::builder::tests::table_roles();

        let page = Page::new();

        let mut stream = String::new();
        let mut query = QueryBuilder::select();
        query.table(&table);
        let _ = page.to_sql_stream(&mut stream, &query);

        assert_eq!(stream.as_str(), " LIMIT 100");
    }

    #[test]
    fn page_builder() {
        let table = crate::builder::tests::table_roles();

        let cases = vec![
            (0, "SELECT id FROM Roles LIMIT 100;"),
            (1, "SELECT id FROM Roles LIMIT 100 OFFSET 100;"),
            (20, "SELECT id FROM Roles LIMIT 100 OFFSET 2000;"),
            (-1, "SELECT id FROM Roles LIMIT 100;"),
            (i32::MAX, "SELECT id FROM Roles LIMIT 100;"),
        ];

        for (page, case) in cases {
            let query = QueryBuilder::select()
                .table(&table)
                .page(page)
                .build()
                .unwrap();

            assert_eq!(query.query.as_str(), case);
        }
    }

    #[test]
    fn test_offset_query() {
        let table = crate::builder::tests::table_roles();

        let query = QueryBuilder::select()
            .table(&table)
            .page(0)
            .offset(9000)
            .build()
            .unwrap();
        assert_eq!(
            query.query.as_str(),
            "SELECT id FROM Roles LIMIT 100 OFFSET 9000;"
        );
    }
}
