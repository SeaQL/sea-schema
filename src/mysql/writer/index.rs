use crate::mysql::def::{IndexInfo, IndexOrder, IndexType};
use sea_query::{Alias, Expr, Iden, Index, IndexCreateStatement, SeaRc};

impl IndexInfo {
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

        for part in &self.parts {
            // Ascending is default in MySQL
            let ord = match part.order {
                IndexOrder::Descending => Some(sea_query::IndexOrder::Desc),
                IndexOrder::Ascending | IndexOrder::Unordered => None,
            };

            if part.functional {
                let expr = Expr::cust(part.column.clone());
                match ord {
                    None => index.col(expr),
                    Some(ord) => index.col((expr, ord)),
                };
                continue;
            }

            let col = Alias::new(&part.column);
            match (part.sub_part, ord) {
                (None, None) => index.col(col),
                (None, Some(ord)) => index.col((col, ord)),
                (Some(pre), None) => index.col((col, pre)),
                (Some(pre), Some(ord)) => index.col((col, pre, ord)),
            };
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
            functional: false,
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
    fn functional_parts() {
        let functional = |expr, order| IndexPart {
            functional: true,
            ..part(expr, order, None)
        };
        assert_eq!(
            write(
                "idx_title",
                vec![
                    part("author_id", IndexOrder::Ascending, None),
                    functional("lower(`title`)", IndexOrder::Ascending),
                    functional("(`a` + `b`)", IndexOrder::Descending),
                ],
            ),
            "CREATE TABLE `post` ( KEY `idx_title` (`author_id`, (lower(`title`)), ((`a` + `b`)) DESC) )"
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
