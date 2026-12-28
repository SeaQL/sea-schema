use super::{InformationSchema, PgCatalog, PgNamespace, PgType, SchemaQueryBuilder};
use crate::rusqlite_types::RusqliteRow;
use sea_query::{
    DynIden, Expr, ExprTrait, Iden, JoinType, Query, SelectStatement, SubQueryStatement,
};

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
    pub array_element_type: Option<String>,

    pub table_schema: Option<String>,
    /// The schema of the type, for an array also the one of its element type
    pub udt_schema: Option<String>,
}

impl SchemaQueryBuilder {
    pub fn query_columns(&self, schema: DynIden, table: DynIden) -> SelectStatement {
        Query::select()
            .columns([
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
            .expr_as(
                SubQueryStatement::from(Self::query_array_element_type()),
                ArrayElementType,
            )
            .columns([ColumnsField::TableSchema, ColumnsField::UdtSchema])
            .from((InformationSchema::Schema, InformationSchema::Columns))
            .and_where(Expr::col(ColumnsField::TableSchema).eq(schema.to_string()))
            .and_where(Expr::col(ColumnsField::TableName).eq(table.to_string()))
            .take()
    }

    /// The unqualified name of the element type, if the type of the column is an array
    fn query_array_element_type() -> SelectStatement {
        Query::select()
            .column((ElementType, PgType::TypeName))
            .from((PgCatalog::Schema, PgType::Table))
            .inner_join(
                (PgCatalog::Schema, PgNamespace::Table),
                Expr::col((PgNamespace::Table, PgNamespace::Oid))
                    .equals((PgType::Table, PgType::TypeNamespace)),
            )
            .join_as(
                JoinType::InnerJoin,
                (PgCatalog::Schema, PgType::Table),
                ElementType,
                Expr::col((ElementType, PgType::Oid)).equals((PgType::Table, PgType::TypeElement)),
            )
            .and_where(
                Expr::col((PgNamespace::Table, PgNamespace::NspName))
                    .equals((InformationSchema::Columns, ColumnsField::UdtSchema)),
            )
            .and_where(
                Expr::col((PgType::Table, PgType::TypeName))
                    .equals((InformationSchema::Columns, ColumnsField::UdtName)),
            )
            .take()
    }
}

#[cfg(feature = "sqlx-postgres")]
impl From<RusqliteRow> for ColumnQueryResult {
    fn from(row: RusqliteRow) -> Self {
        use crate::rusqlite_types::Row;
        let row = row.postgres();
        Self {
            column_name: row.get(0),
            column_type: row.get(1),
            column_default: row.get(2),
            column_generated: row.get(3),
            is_nullable: row.get(4),
            is_identity: row.get(5),
            numeric_precision: row.get(6),
            numeric_precision_radix: row.get(7),
            numeric_scale: row.get(8),
            character_maximum_length: row.get(9),
            character_octet_length: row.get(10),
            datetime_precision: row.get(11),
            interval_type: row.get(12),
            interval_precision: row.get(13),
            udt_name: row.get(14),
            array_element_type: row.get(15),
            table_schema: row.get(16),
            udt_schema: row.get(17),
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
struct ArrayElementType;

#[derive(Iden)]
struct ElementType;
