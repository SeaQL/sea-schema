//! To query & parse MySQL's INFORMATION_SCHEMA and construct a [`Schema`]

use crate::debug_print;
use crate::postgres::def::*;
use crate::postgres::parser::{
    parse_table_constraint_query_results, parse_unique_index_query_results,
};
use crate::postgres::query::{
    ColumnQueryResult, EnumQueryResult, SchemaQueryBuilder, TableConstraintsQueryResult,
    TableQueryResult, UniqueIndexQueryResult,
};
use crate::{
    Connection,
    sqlx_types::{PgPool, SqlxError, SqlxRow},
};
use sea_query::{Alias, DynIden, IntoIden};
use std::{collections::HashMap, fmt::Debug};

mod executor;
pub use executor::*;

pub(crate) type EnumVariantMap = HashMap<String, Vec<String>>;

pub struct SchemaDiscovery {
    pub query: SchemaQueryBuilder,
    pub schema: DynIden,
    exec: Option<Executor>,
}

impl SchemaDiscovery {
    /// Discover schema from a SQLx pool
    pub fn new(pool: PgPool, schema: &str) -> Self {
        SchemaDiscovery {
            query: SchemaQueryBuilder::default(),
            schema: Alias::new(schema).into_iden(),
            exec: Some(pool.into_executor()),
        }
    }

    #[doc(hidden)]
    pub fn new_no_exec(schema: &str) -> Self {
        Self {
            query: SchemaQueryBuilder::default(),
            schema: Alias::new(schema).into_iden(),
            exec: None,
        }
    }

    fn conn(&self) -> Result<&Executor, SqlxError> {
        match &self.exec {
            Some(exec) => Ok(exec),
            None => Err(SqlxError::PoolClosed),
        }
    }

    pub async fn discover(&self) -> Result<Schema, SqlxError> {
        self.discover_with(self.conn()?).await
    }

    #[doc(hidden)]
    pub async fn discover_with<C: Connection>(&self, conn: &C) -> Result<Schema, SqlxError> {
        let enums = self.discover_enums_with(conn).await?;
        let enum_map: EnumVariantMap = enums
            .iter()
            .map(|enum_def| (enum_def.typename.clone(), enum_def.values.clone()))
            .collect();

        // Not queried table by table, the `information_schema` views scan the whole database each time
        let table_infos = self.discover_tables_with(conn).await?;
        let mut columns = group_by_table(
            conn.query_all(self.query.query_columns(self.schema.clone()))
                .await?,
            |column: &ColumnQueryResult| &column.table_name,
        );
        let mut constraints = group_by_table(
            conn.query_all(self.query.query_constraints(self.schema.clone()))
                .await?,
            |constraint: &TableConstraintsQueryResult| &constraint.table_name,
        );
        let mut unique_indexes = group_by_table(
            conn.query_all(self.query.query_unique_indexes(self.schema.clone()))
                .await?,
            |index: &UniqueIndexQueryResult| &index.table_name,
        );

        let tables = table_infos
            .into_iter()
            .map(|info| {
                let columns = columns.remove(&info.name).unwrap_or_default();
                let constraints = constraints.remove(&info.name).unwrap_or_default();
                let unique_indexes = unique_indexes.remove(&info.name).unwrap_or_default();
                parse_table(info, columns, constraints, unique_indexes, &enum_map)
            })
            .collect();

        Ok(Schema {
            schema: self.schema.to_string(),
            tables,
            enums,
        })
    }

    async fn discover_tables_with<C: Connection>(
        &self,
        conn: &C,
    ) -> Result<Vec<TableInfo>, SqlxError> {
        let rows = conn
            .query_all(self.query.query_tables(self.schema.clone()))
            .await?;

        let tables: Vec<TableInfo> = rows
            .into_iter()
            .map(|row| {
                let result: TableQueryResult = row.into();
                debug_print!("{:?}", result);
                let table = result.parse();
                debug_print!("{:?}", table);
                table
            })
            .collect();

        Ok(tables)
    }

    pub async fn discover_enums(&self) -> Result<Vec<EnumDef>, SqlxError> {
        self.discover_enums_with(self.conn()?).await
    }

    #[doc(hidden)]
    pub async fn discover_enums_with<C: Connection>(
        &self,
        conn: &C,
    ) -> Result<Vec<EnumDef>, SqlxError> {
        let rows = conn
            .query_all(self.query.query_enums(self.schema.clone()))
            .await?;

        let enum_rows = rows.into_iter().map(|row| {
            let result: EnumQueryResult = row.into();
            debug_print!("{:?}", result);
            result
        });

        let map = enum_rows.fold(
            HashMap::new(),
            |mut map: HashMap<String, Vec<String>>,
             EnumQueryResult {
                 typename,
                 enumlabel,
             }| {
                if let Some(entry_exists) = map.get_mut(&typename) {
                    entry_exists.push(enumlabel);
                } else {
                    map.insert(typename, vec![enumlabel]);
                }
                map
            },
        );

        Ok(map
            .into_iter()
            .map(|(typename, values)| EnumDef { values, typename })
            .collect())
    }
}

/// Groups the rows by table name, the rows of each table stay in order
fn group_by_table<T: From<SqlxRow> + Debug>(
    rows: Vec<SqlxRow>,
    table_name: fn(&T) -> &str,
) -> HashMap<String, Vec<T>> {
    let mut tables: HashMap<String, Vec<T>> = HashMap::new();
    for row in rows {
        let result: T = row.into();
        debug_print!("{:?}", result);
        let table = table_name(&result);
        if let Some(results) = tables.get_mut(table) {
            results.push(result);
        } else {
            tables.insert(table.to_owned(), vec![result]);
        }
    }
    tables
}

fn parse_table(
    info: TableInfo,
    columns: Vec<ColumnQueryResult>,
    constraints: Vec<TableConstraintsQueryResult>,
    unique_indexes: Vec<UniqueIndexQueryResult>,
    enums: &EnumVariantMap,
) -> TableDef {
    let mut table = TableDef {
        info,
        columns: columns
            .into_iter()
            .map(|column| column.parse(enums))
            .collect(),
        check_constraints: Vec::new(),
        not_null_constraints: Vec::new(),
        unique_constraints: parse_unique_index_query_results(unique_indexes).collect(),
        primary_key_constraints: Vec::new(),
        reference_constraints: Vec::new(),
        exclusion_constraints: Vec::new(),
    };

    for constraint in parse_table_constraint_query_results(constraints) {
        match constraint {
            Constraint::Check(check) => table.check_constraints.push(check),
            Constraint::NotNull(not_null) => table.not_null_constraints.push(not_null),
            Constraint::PrimaryKey(primary_key) => table.primary_key_constraints.push(primary_key),
            Constraint::References(references) => table.reference_constraints.push(references),
            Constraint::Exclusion(exclusion) => table.exclusion_constraints.push(exclusion),
        }
    }

    debug_print!("{:?}", table);
    table
}
