use crate::mysql::def::{IndexInfo, IndexOrder, IndexType};
use sea_query::{Alias, Iden, Index, IndexCreateStatement, SeaRc};

impl IndexInfo {
    #[allow(clippy::unnecessary_unwrap)]
    pub fn write(&self) -> IndexCreateStatement {
        let mut index = Index::create();
        if self.name == "PRIMARY" {
            index.primary();
        } else {
            index.name(&self.name);
            if self.unique {
                index.unique();
            }
        }
        for part in self.parts.iter() {
            let pre = part.sub_part;
            // Ascending is default in MySQL
            let ord = match part.order {
                IndexOrder::Descending => Some(sea_query::IndexOrder::Desc),
                IndexOrder::Ascending | IndexOrder::Unordered => None,
            };
            if pre.is_none() && ord.is_none() {
                index.col(Alias::new(&part.column));
            } else if pre.is_none() && ord.is_some() {
                index.col((Alias::new(&part.column), ord.unwrap()));
            } else if pre.is_some() && ord.is_none() {
                index.col((Alias::new(&part.column), pre.unwrap()));
            } else {
                index.col((Alias::new(&part.column), pre.unwrap(), ord.unwrap()));
            }
        }
        match self.idx_type {
            IndexType::BTree => {}
            IndexType::FullText => {
                index.index_type(sea_query::IndexType::FullText);
            }
            IndexType::Hash => {
                index.index_type(sea_query::IndexType::Hash);
            }
            IndexType::RTree => {
                index.index_type(sea_query::IndexType::Custom(SeaRc::new(Alias::new(
                    self.idx_type.to_string(),
                ))));
            }
            IndexType::Spatial => {
                index.index_type(sea_query::IndexType::Custom(SeaRc::new(Alias::new(
                    self.idx_type.to_string(),
                ))));
            }
            #[cfg(feature = "planetscale")]
            IndexType::Vector => {
                index.index_type(sea_query::IndexType::Custom(SeaRc::new(Alias::new(
                    self.idx_type.to_string(),
                ))));
            }
        }
        index
    }
}

#[cfg(test)]
mod tests {
    use crate::mysql::def::*;
    use sea_query::{Alias, MysqlQueryBuilder, Table};

    fn part(column: &str, order: IndexOrder, sub_part: Option<u32>) -> IndexPart {
        IndexPart {
            column: column.to_owned(),
            order,
            sub_part,
        }
    }

    fn write(name: &str, parts: Vec<IndexPart>) -> String {
        let index = IndexInfo {
            unique: false,
            name: name.to_owned(),
            parts,
            nullable: false,
            idx_type: IndexType::BTree,
            comment: "".to_owned(),
            functional: false,
        };
        Table::create()
            .table(Alias::new("post"))
            .index(&mut index.write())
            .to_string(MysqlQueryBuilder)
    }

    #[test]
    fn order_of_every_column() {
        assert_eq!(
            write(
                "idx_feed",
                vec![
                    part("author_id", IndexOrder::Ascending, None),
                    part("created_at", IndexOrder::Descending, None),
                    part("title", IndexOrder::Descending, Some(10)),
                ],
            ),
            "CREATE TABLE `post` ( KEY `idx_feed` (`author_id`, `created_at` DESC, `title` (10) DESC) )"
        );
    }

    #[test]
    fn order_of_primary_key() {
        assert_eq!(
            write(
                "PRIMARY",
                vec![
                    part("author_id", IndexOrder::Ascending, None),
                    part("id", IndexOrder::Descending, None),
                ],
            ),
            "CREATE TABLE `post` ( PRIMARY KEY (`author_id`, `id` DESC) )"
        );
    }
}
