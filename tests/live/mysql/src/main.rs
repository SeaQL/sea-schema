use pretty_assertions::assert_eq;
use regex::Regex;
use sea_schema::mysql::{def::TableDef, discovery::SchemaDiscovery};
use sea_schema::sea_query::{
    ColumnDef, Expr, ForeignKey, ForeignKeyAction, Index, IndexOrder, MysqlQueryBuilder, Table,
    TableCreateStatement, TableName, TableRef,
};
use sqlx::{MySql, MySqlPool, Pool};
use std::collections::HashMap;

#[cfg_attr(test, async_std::test)]
#[cfg_attr(not(test), async_std::main)]
async fn main() {
    // env_logger::builder()
    //     .filter_level(log::LevelFilter::Debug)
    //     .is_test(true)
    //     .init();

    let url = std::env::var("DATABASE_URL_LIVE")
        .unwrap_or_else(|_| "mysql://root:root@localhost".to_owned());

    let connection = setup(&url, "sea-schema").await;
    let mut executor = connection.acquire().await.unwrap();

    let system = SchemaDiscovery::new(connection.clone(), "sea-schema")
        .discover()
        .await
        .expect("Error discovering system")
        .system;
    let has_functional_index = system.is_mysql() && system.version >= 80013;

    let mut tbl_create_stmts = vec![
        create_bakery_table(),
        create_baker_table(),
        create_customer_table(),
        create_order_table(),
        create_cake_table(),
        create_cakes_bakers_table(),
        create_lineitem_table(),
        create_parent_table(),
        create_child_table(),
        create_db_types_table(),
        create_recipe_table(),
    ];
    if has_functional_index {
        tbl_create_stmts.push(create_ingredient_table());
    }

    for tbl_create_stmt in tbl_create_stmts.iter() {
        let sql = tbl_create_stmt.to_string(MysqlQueryBuilder);
        println!("{sql};");
        println!();
        sqlx::query(sqlx::AssertSqlSafe(sql))
            .execute(&mut *executor)
            .await
            .unwrap();
    }

    let schema_discovery = SchemaDiscovery::new(connection, "sea-schema");

    let schema = schema_discovery
        .discover()
        .await
        .expect("Error discovering schema");

    println!("{schema:#?}");

    let map: HashMap<String, TableDef> = schema
        .tables
        .iter()
        .map(|table| (table.info.name.clone(), table.clone()))
        .collect();

    let find_index = |table: &str, name: &str| {
        let mut indexes = map[table].indexes.iter();
        indexes.find(|index| index.name == name).unwrap()
    };
    let nullable: Vec<bool> = find_index("recipe", "UNI_recipe_cake_id_name")
        .parts
        .iter()
        .map(|part| part.nullable)
        .collect();
    assert_eq!(nullable, [false, true]);
    if has_functional_index {
        let index = find_index("ingredient", "UNI_ingredient_cake_id_name");
        assert!(index.functional);
        let parts: Vec<(bool, bool)> = index
            .parts
            .iter()
            .map(|part| (part.functional, part.nullable))
            .collect();
        assert_eq!(parts, [(false, false), (true, true), (true, true)]);
    }

    for tbl_create_stmt in tbl_create_stmts.into_iter() {
        let expected_sql = tbl_create_stmt.to_string(MysqlQueryBuilder);
        let tbl_name = match tbl_create_stmt.get_table_name() {
            Some(TableRef::Table(TableName(_, tbl), _)) => tbl.to_string(),
            _ => unimplemented!(),
        };
        let table = map.get(&tbl_name).unwrap();
        let sql = table.write().to_string(MysqlQueryBuilder);
        let sql = strip_generated_sql(sql);
        println!("Expected SQL:");
        println!("{expected_sql};");
        println!("Generated SQL:");
        println!("{sql};");
        println!();
        assert_eq!(expected_sql, sql);
    }
}

fn strip_generated_sql(mut sql: String) -> String {
    for (pattern, replacement) in [
        (Regex::new(r"(?i) DEFAULT NULL").unwrap(), ""),
        (Regex::new(r"(?i)TINYINT\(\d+\)").unwrap(), "tinyint"),
        (Regex::new(r"(?i)SMALLINT\(\d+\)").unwrap(), "smallint"),
        (Regex::new(r"(?i)MEDIUMINT\(\d+\)").unwrap(), "mediumint"),
        (Regex::new(r"(?i)INT\(\d+\)").unwrap(), "int"),
        (Regex::new(r"(?i)BIGINT\(\d+\)").unwrap(), "bigint"),
        (Regex::new(r"(?i)LONGTEXT").unwrap(), "json"),
    ] {
        sql = pattern.replace_all(&sql, replacement).to_string();
    }
    sql
}

async fn setup(base_url: &str, db_name: &str) -> Pool<MySql> {
    let url = format!("{base_url}/mysql");
    let mut connection = MySqlPool::connect(&url)
        .await
        .unwrap()
        .acquire()
        .await
        .unwrap();

    let _drop_db_result = sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP DATABASE IF EXISTS `{db_name}`;"
    )))
    .execute(&mut *connection)
    .await
    .unwrap();

    let _create_db_result =
        sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE `{db_name}`;")))
            .execute(&mut *connection)
            .await
            .unwrap();

    let url = format!("{base_url}/{db_name}");
    MySqlPool::connect(&url).await.unwrap()
}

fn create_bakery_table() -> TableCreateStatement {
    Table::create()
        .table("bakery")
        .col(ColumnDef::new("id").integer().not_null().auto_increment())
        .col(ColumnDef::new("name").string())
        .col(
            ColumnDef::new("profit_margin")
                .double()
                .extra("UNSIGNED".to_owned()),
        )
        .primary_key(Index::create().col("id"))
        .engine("InnoDB")
        .character_set("utf8mb4")
        .collate("utf8mb4_general_ci")
        .to_owned()
}

fn create_baker_table() -> TableCreateStatement {
    Table::create()
        .table("baker")
        .col(ColumnDef::new("id").integer().not_null().auto_increment())
        .col(ColumnDef::new("name").string())
        .col(ColumnDef::new("contact_details").json())
        .col(ColumnDef::new("bakery_id").integer())
        .index(Index::create().name("FK_baker_bakery").col("bakery_id"))
        .primary_key(Index::create().col("id"))
        .foreign_key(
            ForeignKey::create()
                .name("FK_baker_bakery")
                .from("baker", "bakery_id")
                .to("bakery", "id")
                .on_delete(ForeignKeyAction::Cascade)
                .on_update(ForeignKeyAction::Cascade),
        )
        .engine("InnoDB")
        .character_set("utf8mb4")
        .collate("utf8mb4_general_ci")
        .to_owned()
}

fn create_customer_table() -> TableCreateStatement {
    Table::create()
        .table("customer")
        .col(ColumnDef::new("id").integer().not_null().auto_increment())
        .col(ColumnDef::new("name").string())
        .col(ColumnDef::new("notes").text())
        .primary_key(Index::create().col("id"))
        .engine("InnoDB")
        .character_set("utf8mb4")
        .collate("utf8mb4_general_ci")
        .to_owned()
}

fn create_order_table() -> TableCreateStatement {
    Table::create()
        .table("order")
        .col(ColumnDef::new("id").integer().not_null().auto_increment())
        .col(
            ColumnDef::new("total")
                .decimal_len(19, 4)
                .extra("UNSIGNED".to_owned()),
        )
        .col(ColumnDef::new("bakery_id").integer().not_null())
        .col(ColumnDef::new("customer_id").integer().not_null())
        .col(
            ColumnDef::new("placed_at")
                .date_time()
                .not_null()
                .default(Expr::current_timestamp()),
        )
        .col(
            ColumnDef::new("updated")
                .date_time()
                .not_null()
                .default("2023-06-07 16:24:00"),
        )
        .col(
            ColumnDef::new("net_weight")
                .double()
                .not_null()
                .default(10.05),
        )
        .col(ColumnDef::new("priority").integer().not_null().default(5))
        .index(Index::create().name("FK_order_bakery").col("bakery_id"))
        .index(Index::create().name("FK_order_customer").col("customer_id"))
        .primary_key(Index::create().col("id"))
        .foreign_key(
            ForeignKey::create()
                .name("FK_order_bakery")
                .from("order", "bakery_id")
                .to("bakery", "id")
                .on_delete(ForeignKeyAction::Cascade)
                .on_update(ForeignKeyAction::Cascade),
        )
        .foreign_key(
            ForeignKey::create()
                .name("FK_order_customer")
                .from("order", "customer_id")
                .to("customer", "id")
                .on_delete(ForeignKeyAction::Cascade)
                .on_update(ForeignKeyAction::Cascade),
        )
        .engine("InnoDB")
        .character_set("utf8mb4")
        .collate("utf8mb4_general_ci")
        .to_owned()
}

fn create_lineitem_table() -> TableCreateStatement {
    Table::create()
        .table("lineitem")
        .col(ColumnDef::new("id").integer().not_null().auto_increment())
        .col(ColumnDef::new("price").decimal_len(19, 4))
        .col(ColumnDef::new("quantity").unsigned().not_null())
        .col(ColumnDef::new("order_id").integer().not_null())
        .col(ColumnDef::new("cake_id").integer().not_null())
        .index(Index::create().name("FK_lineitem_cake").col("cake_id"))
        .index(Index::create().name("FK_lineitem_order").col("order_id"))
        .primary_key(Index::create().col("id"))
        .index(
            Index::create()
                .unique()
                .name("UNI_lineitem_cake_id")
                .col("cake_id"),
        )
        .index(
            Index::create()
                .unique()
                .name("UNI_lineitem_order_id_cake_id")
                .col("order_id")
                .col("cake_id"),
        )
        .foreign_key(
            ForeignKey::create()
                .name("FK_lineitem_cake")
                .from("lineitem", "cake_id")
                .to("cake", "id")
                .on_delete(ForeignKeyAction::Cascade)
                .on_update(ForeignKeyAction::Cascade),
        )
        .foreign_key(
            ForeignKey::create()
                .name("FK_lineitem_order")
                .from("lineitem", "order_id")
                .to("order", "id")
                .on_delete(ForeignKeyAction::Cascade)
                .on_update(ForeignKeyAction::Cascade),
        )
        .engine("InnoDB")
        .character_set("utf8mb4")
        .collate("utf8mb4_general_ci")
        .to_owned()
}

fn create_cakes_bakers_table() -> TableCreateStatement {
    Table::create()
        .table("cakes_bakers")
        .col(ColumnDef::new("cake_id").integer().not_null())
        .col(ColumnDef::new("baker_id").integer().not_null())
        .primary_key(Index::create().col("cake_id").col("baker_id"))
        .engine("InnoDB")
        .character_set("utf8mb4")
        .collate("utf8mb4_general_ci")
        .to_owned()
}

fn create_cake_table() -> TableCreateStatement {
    Table::create()
        .table("cake")
        .col(ColumnDef::new("id").integer().not_null().auto_increment())
        .col(ColumnDef::new("name").string())
        .col(ColumnDef::new("price").decimal_len(19, 4))
        .col(ColumnDef::new("bakery_id").integer().not_null())
        .col(ColumnDef::new("gluten_free").tiny_unsigned().not_null())
        .col(ColumnDef::new("serial").uuid())
        .index(Index::create().name("FK_cake_bakery").col("bakery_id"))
        .primary_key(Index::create().col("id"))
        .foreign_key(
            ForeignKey::create()
                .name("FK_cake_bakery")
                .from("cake", "bakery_id")
                .to("bakery", "id")
                .on_delete(ForeignKeyAction::Cascade)
                .on_update(ForeignKeyAction::Cascade),
        )
        .engine("InnoDB")
        .character_set("utf8mb4")
        .collate("utf8mb4_general_ci")
        .to_owned()
}

fn create_parent_table() -> TableCreateStatement {
    Table::create()
        .table("parent")
        .col(ColumnDef::new("id1").integer().not_null())
        .col(ColumnDef::new("id2").integer().not_null())
        .primary_key(Index::create().primary().col("id1").col("id2"))
        .engine("InnoDB")
        .character_set("utf8mb4")
        .collate("utf8mb4_general_ci")
        .to_owned()
}

fn create_child_table() -> TableCreateStatement {
    Table::create()
        .table("child")
        .col(ColumnDef::new("id").integer().not_null().auto_increment())
        .col(ColumnDef::new("parent_id1").integer().not_null())
        .col(ColumnDef::new("parent_id2").integer().not_null())
        .index(
            Index::create()
                .name("FK_child_parent")
                .col("parent_id1")
                .col("parent_id2"),
        )
        .primary_key(Index::create().col("id"))
        .foreign_key(
            ForeignKey::create()
                .name("FK_child_parent")
                .from("child", ("parent_id1", "parent_id2"))
                .to("parent", ("id1", "id2"))
                .on_delete(ForeignKeyAction::Cascade)
                .on_update(ForeignKeyAction::Cascade),
        )
        .engine("InnoDB")
        .character_set("utf8mb4")
        .collate("utf8mb4_general_ci")
        .to_owned()
}

fn create_db_types_table() -> TableCreateStatement {
    Table::create()
        .table("db_types")
        .col(ColumnDef::new("id").integer().not_null().auto_increment())
        .col(ColumnDef::new("bit_1").bit(Some(1)))
        .col(ColumnDef::new("bit_2").bit(Some(16)))
        .col(ColumnDef::new("bit_3").bit(Some(32)))
        .col(ColumnDef::new("year").year())
        .primary_key(Index::create().col("id"))
        .engine("InnoDB")
        .character_set("utf8mb4")
        .collate("utf8mb4_general_ci")
        .to_owned()
}

/// Only second column of unique index is nullable
fn create_recipe_table() -> TableCreateStatement {
    Table::create()
        .table("recipe")
        .col(ColumnDef::new("id").integer().not_null().auto_increment())
        .col(ColumnDef::new("cake_id").integer().not_null())
        .col(ColumnDef::new("name").string())
        .primary_key(Index::create().col("id"))
        .index(
            Index::create()
                .unique()
                .name("UNI_recipe_cake_id_name")
                .col("cake_id")
                .col("name"),
        )
        .engine("InnoDB")
        .character_set("utf8mb4")
        .collate("utf8mb4_general_ci")
        .to_owned()
}

/// Expressions are spelled as MySQL prints them
fn create_ingredient_table() -> TableCreateStatement {
    Table::create()
        .table("ingredient")
        .col(ColumnDef::new("id").integer().not_null().auto_increment())
        .col(ColumnDef::new("cake_id").integer().not_null())
        .col(ColumnDef::new("name").string())
        .primary_key(Index::create().col("id"))
        .index(
            Index::create()
                .unique()
                .name("UNI_ingredient_cake_id_name")
                .col("cake_id")
                .col(Expr::cust("lower(`name`)"))
                .col((
                    Expr::cust(r"concat(`name`,_utf8mb4'crème d\'or')"),
                    IndexOrder::Desc,
                )),
        )
        .engine("InnoDB")
        .character_set("utf8mb4")
        .collate("utf8mb4_general_ci")
        .to_owned()
}
