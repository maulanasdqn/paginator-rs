#![cfg(feature = "kv-mem")]

use paginator_rs::{CursorValue, PaginatorBuilder};
use paginator_surrealdb::{paginate_query, paginate_table};
use serde::{Deserialize, Serialize};
use surrealdb::engine::local::{Db, Mem};
use surrealdb::Surreal;

#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct Item {
    name: String,
    rank: i64,
}

async fn seed(count: i64) -> Surreal<Db> {
    let db = Surreal::new::<Mem>(()).await.unwrap();
    db.use_ns("test").use_db("test").await.unwrap();
    db.query("DEFINE TABLE items SCHEMALESS")
        .await
        .unwrap()
        .check()
        .unwrap();
    for rank in 1..=count {
        db.query("CREATE items CONTENT $row")
            .bind(serde_json::json!({ "row": { "name": format!("item {rank}"), "rank": rank } }))
            .await
            .unwrap()
            .check()
            .unwrap();
    }
    db
}

#[tokio::test]
async fn pages_rows_and_counts_total() {
    let db = seed(5).await;
    let params = PaginatorBuilder::new()
        .page(2)
        .per_page(2)
        .sort_by("rank")
        .sort_asc()
        .build();
    let page = paginate_query::<Item, _>(&db, "SELECT name, rank FROM items", &params)
        .await
        .unwrap();
    assert_eq!(page.data.iter().map(|i| i.rank).collect::<Vec<_>>(), [3, 4]);
    assert_eq!(page.meta.total, Some(5));
    assert_eq!(page.meta.total_pages, Some(3));
    assert!(page.meta.has_next);
    assert!(page.meta.has_prev);
}

#[tokio::test]
async fn empty_table_counts_zero() {
    let db = seed(0).await;
    let params = PaginatorBuilder::new().per_page(10).build();
    let page = paginate_table::<Item, _>(&db, "items", None, &params)
        .await
        .unwrap();
    assert!(page.data.is_empty());
    assert_eq!(page.meta.total, Some(0));
}

#[tokio::test]
async fn detects_next_page_without_count() {
    let db = seed(3).await;
    let params = PaginatorBuilder::new()
        .per_page(2)
        .sort_by("rank")
        .disable_total_count()
        .build();
    let page = paginate_query::<Item, _>(&db, "SELECT name, rank FROM items", &params)
        .await
        .unwrap();
    assert_eq!(page.data.len(), 2);
    assert_eq!(page.meta.total, None);
    assert!(page.meta.has_next);
}

#[tokio::test]
async fn follows_cursor_after_value() {
    let db = seed(5).await;
    let params = PaginatorBuilder::new()
        .per_page(2)
        .sort_by("rank")
        .cursor_after("rank", CursorValue::Int(2))
        .build();
    let page = paginate_query::<Item, _>(&db, "SELECT name, rank FROM items", &params)
        .await
        .unwrap();
    assert_eq!(page.data.iter().map(|i| i.rank).collect::<Vec<_>>(), [3, 4]);
    assert!(page.meta.has_next);
    assert!(page.meta.next_cursor.is_some());
}
