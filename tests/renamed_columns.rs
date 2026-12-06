#![cfg(any(feature = "rusqlite", feature = "libsql"))]

use geekorm::prelude::*;

#[derive(Table, Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
struct RenamedUsers {
    #[geekorm(primary_key, auto_increment, rename = "user_id")]
    id: PrimaryKeyInteger,
    #[geekorm(rename = "full_name")]
    name: String,
    #[geekorm(rename = "nickname")]
    nick: Option<String>,
}

async fn round_trip<C: GeekConnection<Connection = C>>(connection: &C, historical: bool) {
    let create = if historical {
        // Independent fixture for a database whose physical columns already exist.
        Query::from((
            "CREATE TABLE RenamedUsers (user_id INTEGER PRIMARY KEY AUTOINCREMENT, full_name TEXT NOT NULL, nickname TEXT);".to_string(),
            QueryType::Create,
        ))
    } else {
        RenamedUsers::query_create().build().unwrap()
    };
    C::execute(connection, create).await.unwrap();

    let user = RenamedUsers {
        name: "Bob".to_string(),
        nick: Some("Bobby".to_string()),
        ..Default::default()
    };
    C::execute(connection, RenamedUsers::query_insert(&user))
        .await
        .unwrap();

    let mut user =
        C::query_first::<RenamedUsers>(connection, RenamedUsers::query_select().build().unwrap())
            .await
            .unwrap();
    assert_eq!(user.id, 1.into());
    assert_eq!(user.name, "Bob");
    assert_eq!(user.nick.as_deref(), Some("Bobby"));

    user.name = "Alice".to_string();
    user.nick = None;
    C::execute(connection, RenamedUsers::query_update(&user))
        .await
        .unwrap();
    let query = RenamedUsers::query_select()
        .where_eq("name", "Alice")
        .order_by("name", QueryOrder::Asc)
        .build()
        .unwrap();
    let users = C::query::<RenamedUsers>(connection, query).await.unwrap();
    assert_eq!(users.len(), 1);
    assert_eq!(users[0].name, "Alice");
    assert_eq!(users[0].nick, None);

    let count = QueryBuilder::count()
        .table(RenamedUsers::table())
        .where_eq("name", "Alice")
        .build()
        .unwrap();
    assert_eq!(C::row_count(connection, count).await.unwrap(), 1);

    let delete = QueryBuilder::delete()
        .table(RenamedUsers::table())
        .where_eq("name", "Alice")
        .build()
        .unwrap();
    C::execute(connection, delete).await.unwrap();
    let count = QueryBuilder::count()
        .table(RenamedUsers::table())
        .build()
        .unwrap();
    assert_eq!(C::row_count(connection, count).await.unwrap(), 0);
}

#[cfg(feature = "rusqlite")]
#[tokio::test]
async fn rusqlite_rename() {
    let connection = rusqlite::Connection::open_in_memory().unwrap();
    round_trip(&connection, false).await;
}

#[cfg(feature = "rusqlite")]
#[tokio::test]
async fn rusqlite_historical_rename() {
    let connection = rusqlite::Connection::open_in_memory().unwrap();
    round_trip(&connection, true).await;
}

#[cfg(feature = "libsql")]
#[tokio::test]
async fn libsql_rename() {
    let database = libsql::Builder::new_local(":memory:")
        .build()
        .await
        .unwrap();
    let connection = database.connect().unwrap();
    round_trip(&connection, false).await;
}

#[cfg(feature = "libsql")]
#[tokio::test]
async fn libsql_historical_rename() {
    let database = libsql::Builder::new_local(":memory:")
        .build()
        .await
        .unwrap();
    let connection = database.connect().unwrap();
    round_trip(&connection, true).await;
}
