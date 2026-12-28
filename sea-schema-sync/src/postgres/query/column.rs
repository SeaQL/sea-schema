use super::{InformationSchema, SchemaQueryBuilder};
use crate::rusqlite_types::RusqliteRow;
use sea_query::{BinOper, DynIden, Expr, ExprTrait, Iden, Order, Query, SelectStatement};

#[derive(Debug, sea_query::Iden)]
/// Ref: https://www.postgresql.org/docs/13/infoschema-columns.html
pub enum ColumnsField {
    TableCatalog,
    TableSchema,
    TableName,
    ColumnName,
    OrdinalPosition,
    ColumnDefault,
    IsNullable,
    DataType,
    CharacterMaximumLength,
    CharacterOctetLength,
    NumericPrecision,
    NumericPrecisionRadix,
    NumericScale,
    DatetimePrecision,
    IntervalType,
    IntervalPrecision,
    CollationCatalog,
    CollationSchema,
    CollationName,
    DomainCatalog,
    DomainSchema,
    DomainName,
    UdtCatalog,
    UdtSchema,
    UdtName,
    DtdIdentifier,
    IsIdentity,
    IdentityGeneration,
    IdentityStart,
    IdentityIncrement,
    IdentityMaximum,
    IdentityMinimum,
    IdentityCycle,
    IsGenerated,
    GenerationExpression,
    IsUpdatable,
}

#[derive(Debug, Default)]
pub struct ColumnQueryResult {
    pub table_name: String,
    pub column_name: String,
    pub column_type: String,
    pub column_default: Option<String>,
    pub column_generated: Option<String>,
    pub is_nullable: String,
    pub is_identity: String,

    // Declared or implicit parameters of numeric types; null for other data types
    pub numeric_precision: Option<i32>,
    pub numeric_precision_radix: Option<i32>,
    pub numeric_scale: Option<i32>,

    pub character_maximum_length: Option<i32>,
    pub character_octet_length: Option<i32>,

    pub datetime_precision: Option<i32>,

    pub interval_type: Option<String>,
    pub interval_precision: Option<i32>,

    pub udt_name: Option<String>,
    pub udt_name_regtype: Option<String>,
}

impl SchemaQueryBuilder {
    /// Query the columns of all tables in the schema
    pub fn query_columns(&self, schema: DynIden) -> SelectStatement {
        Query::select()
            .columns([
                ColumnsField::TableName,
                ColumnsField::ColumnName,
                ColumnsField::DataType,
                ColumnsField::ColumnDefault,
                ColumnsField::GenerationExpression,
                ColumnsField::IsNullable,
                ColumnsField::IsIdentity,
                ColumnsField::NumericPrecision,
                ColumnsField::NumericPrecisionRadix,
                ColumnsField::NumericScale,
                ColumnsField::CharacterMaximumLength,
                ColumnsField::CharacterOctetLength,
                ColumnsField::DatetimePrecision,
                ColumnsField::IntervalType,
                ColumnsField::IntervalPrecision,
                ColumnsField::UdtName,
            ])
            .expr(
                // The double quotes are required to correctly handle user types containing
                // upper case letters.
                Expr::expr(Expr::cust("CONCAT('\"', udt_name, '\"')::regtype").cast_as(Text))
                    .binary(BinOper::As, Expr::col(UdtNameRegtype)),
            )
            .from((InformationSchema::Schema, InformationSchema::Columns))
            .and_where(Expr::col(ColumnsField::TableSchema).eq(schema.to_string()))
            // Other relations, like views, may have types that can't be resolved
            .and_where(
                Expr::col(ColumnsField::TableName).in_subquery(self.query_table_names(schema)),
            )
            .order_by(ColumnsField::OrdinalPosition, Order::Asc)
            .take()
    }
}

#[cfg(feature = "sqlx-postgres")]
impl From<RusqliteRow> for ColumnQueryResult {
    fn from(row: RusqliteRow) -> Self {
        use crate::rusqlite_types::Row;
        let row = row.postgres();
        Self {
            table_name: row.get(0),
            column_name: row.get(1),
            column_type: row.get(2),
            column_default: row.get(3),
            column_generated: row.get(4),
            is_nullable: row.get(5),
            is_identity: row.get(6),
            numeric_precision: row.get(7),
            numeric_precision_radix: row.get(8),
            numeric_scale: row.get(9),
            character_maximum_length: row.get(10),
            character_octet_length: row.get(11),
            datetime_precision: row.get(12),
            interval_type: row.get(13),
            interval_precision: row.get(14),
            udt_name: row.get(15),
            udt_name_regtype: row.get(16),
        }
    }
}

#[cfg(not(feature = "sqlx-postgres"))]
impl From<RusqliteRow> for ColumnQueryResult {
    fn from(_: RusqliteRow) -> Self {
        Self::default()
    }
}

#[derive(Iden)]
struct Text;
#[derive(Iden)]
struct UdtNameRegtype;
