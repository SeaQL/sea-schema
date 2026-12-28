use crate::postgres::{def::*, query::UniqueIndexQueryResult};

pub struct UniqueIndexQueryResultParser<I> {
    curr: Option<UniqueIndexQueryResult>,
    results: I,
}

pub fn parse_unique_index_query_results(
    results: impl IntoIterator<Item = UniqueIndexQueryResult>,
) -> impl Iterator<Item = Unique> {
    UniqueIndexQueryResultParser {
        curr: None,
        results: results.into_iter(),
    }
}

impl<I: Iterator<Item = UniqueIndexQueryResult>> Iterator for UniqueIndexQueryResultParser<I> {
    type Item = Unique;

    fn next(&mut self) -> Option<Self::Item> {
        let result = if let Some(result) = self.curr.take() {
            result
        } else {
            self.results.next()?
        };

        let index_name = result.index_name;
        let mut columns = vec![result.column_name];
        let is_partial = result.is_partial;

        for result in self.results.by_ref() {
            if result.index_name != index_name {
                self.curr = Some(result);
                break;
            }

            columns.push(result.column_name);
        }

        Some(Unique {
            name: index_name,
            columns,
            is_partial,
            constraint_name: result.constraint_name,
        })
    }
}
