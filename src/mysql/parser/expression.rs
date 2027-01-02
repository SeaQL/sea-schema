use sea_query::{EscapeBuilder, MysqlQueryBuilder};

/// For expressions in `information_schema`.
///MySQL escapes them like string literal and stores each UTF-8 byte as separate character
pub(crate) fn parse_mysql_expression(expr: &str) -> String {
    let expr = MysqlQueryBuilder.unescape_string(expr);
    let bytes: Result<Vec<u8>, _> = expr.chars().map(u8::try_from).collect();
    match bytes.map(String::from_utf8) {
        Ok(Ok(decoded)) => decoded,
        // Not double encoded
        _ => expr,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mysql_expression() {
        for (expr, expected) in [
            ("lower(`s`)", "lower(`s`)"),
            (
                r#"concat(`s`,_utf8mb4\'it\\\'s\')"#,
                r#"concat(`s`,_utf8mb4'it\'s')"#,
            ),
            (
                r#"concat(`s`,_utf8mb4\'a\\\\b\')"#,
                r#"concat(`s`,_utf8mb4'a\\b')"#,
            ),
            (
                r#"concat(`s`,_utf8mb4\'\\n\')"#,
                r#"concat(`s`,_utf8mb4'\n')"#,
            ),
            ("lower(`\u{c3}\u{a9}`)", "lower(`é`)"),
            ("lower(`é`)", "lower(`é`)"),
            ("lower(`🧈🐈`)", "lower(`🧈🐈`)"),
            ("lower(`黄油猫`)", "lower(`黄油猫`)"),
        ] {
            assert_eq!(parse_mysql_expression(expr), expected);
        }
    }
}
