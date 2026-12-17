use crate::ast::{
    AggExpr, AggFunc, CteDef, IntoSink, JoinClause, OrderBy, QueryAst, SinkKind, SinkMode, SortDir,
    SourceRef, SourceTarget,
};
use crate::lexer::{tokenize, Token, TokenKind};
use shale_types::{ColumnSpec, DataType, ExecutionMode, Result, Schema, ShaleError};

const CLAUSE_KEYWORDS: &[&str] = &[
    "FROM", "JOIN", "MODE", "WHERE", "EXTRACT", "AGGREGATE", "BY", "HAVING", "ORDER", "LIMIT",
    "WITH", "INTO",
];

const MAX_QUERY_BYTES: usize = 64 * 1024;
const MAX_EXPR_TOKENS: usize = 512;
const MAX_EXPR_DEPTH: usize = 32;

pub fn parse_query(input: &str) -> Result<QueryAst> {
    if input.len() > MAX_QUERY_BYTES {
        return Err(ShaleError::Syntax {
            pos: 0,
            msg: format!("query exceeds maximum size ({MAX_QUERY_BYTES} bytes)"),
        });
    }
    let tokens = tokenize(input)?;
    let mut p = Parser { tokens, idx: 0 };
    let ast = p.parse_body(true)?;
    p.eat_sym(';');
    if let Some(tok) = p.peek() {
        return Err(ShaleError::Syntax { pos: tok.pos, msg: "unexpected trailing token".into() });
    }
    Ok(ast)
}

struct Parser {
    tokens: Vec<Token>,
    idx: usize,
}

impl Parser {
    fn parse_body(&mut self, allow_ctes: bool) -> Result<QueryAst> {
        let ctes = if allow_ctes && self.eat_kw("WITH") {
            self.parse_ctes()?
        } else {
            Vec::new()
        };

        self.expect_kw("FROM")?;
        let source = self.parse_source_ref()?;

        let mut joins = Vec::new();
        while self.eat_kw("JOIN") {
            let j_src = self.parse_source_ref()?;
            self.expect_kw("ON")?;
            let on_expr = self.collect_expr_until(
                &["JOIN", "MODE", "WHERE", "EXTRACT", "AGGREGATE", "ORDER", "LIMIT", "WITH", "INTO"],
                true,
            )?;
            joins.push(JoinClause { source: j_src, on_expr });
        }

        let mode = if self.eat_kw("MODE") { self.parse_mode()? } else { ExecutionMode::Strict };
        let where_clause = if self.eat_kw("WHERE") {
            Some(self.collect_expr_until(
                &["EXTRACT", "AGGREGATE", "ORDER", "LIMIT", "WITH", "INTO"],
                true,
            )?)
        } else {
            None
        };

        let (extract, auto_extract) = if self.eat_kw("EXTRACT") {
            if self.eat_sym('*') {
                (Schema::new(Vec::new()), true)
            } else {
                (self.parse_extract_schema()?, false)
            }
        } else if matches!(source.target, SourceTarget::Cte(_)) {
            (Schema::new(Vec::new()), false)
        } else {
            return Err(self.err_here("expected 'EXTRACT'"));
        };

        let (aggregates, group_by) = if self.eat_kw("AGGREGATE") {
            self.parse_aggregate()?
        } else {
            (Vec::new(), Vec::new())
        };

        let having = if self.eat_kw("HAVING") {
            Some(self.collect_expr_until(&["ORDER", "LIMIT", "WITH", "INTO"], true)?)
        } else {
            None
        };

        let order_by = if self.eat_kw("ORDER") {
            self.expect_kw("BY")?;
            self.parse_order_by()?
        } else {
            Vec::new()
        };

        let limit = if self.eat_kw("LIMIT") { Some(self.parse_usize()?) } else { None };

        let with_provenance = if self.eat_kw("WITH") {
            self.expect_kw("PROVENANCE")?;
            true
        } else {
            false
        };

        let into_sink = if self.eat_kw("INTO") {
            Some(self.parse_into_sink()?)
        } else {
            None
        };

        Ok(QueryAst {
            ctes,
            source,
            joins,
            mode,
            where_clause,
            extract,
            auto_extract,
            aggregates,
            group_by,
            having,
            order_by,
            limit,
            with_provenance,
            into_sink,
        })
    }

    fn parse_ctes(&mut self) -> Result<Vec<CteDef>> {
        let mut ctes = Vec::new();
        loop {
            let name = self.expect_ident()?;
            self.expect_kw("AS")?;
            self.expect_sym('(')?;
            let query = self.parse_body(false)?;
            self.expect_sym(')')?;
            ctes.push(CteDef { name, query });
            if !self.eat_sym(',') {
                break;
            }
        }
        Ok(ctes)
    }

    fn parse_source_ref(&mut self) -> Result<SourceRef> {
        let target = if self.eat_kw("source") {
            self.expect_sym('(')?;
            let uri = self.expect_str()?;
            self.expect_sym(')')?;
            SourceTarget::Uri(uri)
        } else {
            SourceTarget::Cte(self.expect_ident()?)
        };
        let alias = if self.eat_kw("AS") { Some(self.expect_ident()?) } else { None };
        Ok(SourceRef { target, alias })
    }

    fn parse_mode(&mut self) -> Result<ExecutionMode> {
        let ident = self.expect_ident()?;
        match ident.to_ascii_uppercase().as_str() {
            "STRICT" => Ok(ExecutionMode::Strict),
            "SEMANTIC" | "EXPLORE" => Ok(ExecutionMode::Semantic),
            "QUARANTINE" => Ok(ExecutionMode::Quarantine),
            _ => Err(self.err_here("expected STRICT, SEMANTIC (or EXPLORE), or QUARANTINE")),
        }
    }

    fn parse_extract_schema(&mut self) -> Result<Schema> {
        self.expect_sym('{')?;
        let mut columns = Vec::new();
        while !self.peek_sym('}') {
            let name = self.expect_ident()?;
            self.expect_sym(':')?;
            let dtype = self.parse_dtype()?;
            let nullable = self.eat_sym('?');
            let source_hint = if self.eat_kw("FROM") {
                Some(self.expect_str()?)
            } else {
                None
            };
            columns.push(ColumnSpec { name, dtype, nullable, source_hint });
            if !self.eat_sym(',') {
                break;
            }
        }
        self.expect_sym('}')?;
        if columns.is_empty() {
            return Err(self.err_here("EXTRACT block cannot be empty"));
        }
        Ok(Schema::new(columns))
    }

    fn parse_dtype(&mut self) -> Result<DataType> {
        let raw = self.expect_ident()?;
        match raw.to_ascii_uppercase().as_str() {
            "STRING" | "TEXT" => Ok(DataType::String),
            "INT" | "INTEGER" => Ok(DataType::Int),
            "FLOAT" | "NUMBER" => Ok(DataType::Float),
            "CURRENCY" | "MONEY" => Ok(DataType::Currency),
            "DATE" => Ok(DataType::Date),
            "BOOL" | "BOOLEAN" => Ok(DataType::Bool),
            _ => Err(self.err_here(&format!("unknown type '{raw}'"))),
        }
    }

    fn parse_aggregate(&mut self) -> Result<(Vec<AggExpr>, Vec<String>)> {
        let mut aggs = Vec::new();
        loop {
            let fn_name = self.expect_ident()?;
            let func = match fn_name.to_ascii_uppercase().as_str() {
                "SUM" => AggFunc::Sum,
                "COUNT" => AggFunc::Count,
                "AVG" => AggFunc::Avg,
                "MIN" => AggFunc::Min,
                "MAX" => AggFunc::Max,
                _ => return Err(self.err_here(&format!("unknown aggregate '{fn_name}'"))),
            };
            self.expect_sym('(')?;
            let arg = if self.eat_sym('*') { "*".into() } else { self.expect_qualified_ident()? };
            self.expect_sym(')')?;
            let alias = if self.eat_kw("AS") {
                self.expect_ident()?
            } else {
                format!("{}_{}", fn_name.to_ascii_lowercase(), arg.replace(['.', '*'], "_"))
            };
            aggs.push(AggExpr { func, arg, alias });
            if !self.eat_sym(',') {
                break;
            }
        }

        let mut group_by = Vec::new();
        if self.eat_kw("BY") {
            loop {
                group_by.push(self.expect_qualified_ident()?);
                if !self.eat_sym(',') {
                    break;
                }
            }
        }
        Ok((aggs, group_by))
    }

    fn parse_order_by(&mut self) -> Result<Vec<OrderBy>> {
        let mut items = Vec::new();
        loop {
            let expr = self.expect_qualified_ident()?;
            let dir = if self.eat_kw("DESC") {
                SortDir::Desc
            } else {
                let _ = self.eat_kw("ASC");
                SortDir::Asc
            };
            items.push(OrderBy { expr, dir });
            if !self.eat_sym(',') {
                break;
            }
        }
        Ok(items)
    }

    fn parse_into_sink(&mut self) -> Result<IntoSink> {
        let kind_raw = self.expect_ident()?;
        let kind = match kind_raw.to_ascii_lowercase().as_str() {
            "postgres" | "pg" => SinkKind::Postgres,
            "parquet" => SinkKind::Parquet,
            "csv" => SinkKind::Csv,
            _ => return Err(self.err_here(&format!("unknown INTO sink '{kind_raw}'"))),
        };
        self.expect_sym('(')?;
        let target = self.expect_str()?;
        let mut table = None;
        let mut mode = SinkMode::Replace;

        while self.eat_sym(',') {
            let key = self.expect_any_ident()?;
            self.expect_sym('=')?;
            let val = self.expect_str()?;
            match key.to_ascii_lowercase().as_str() {
                "table" => table = Some(val),
                "mode" => mode = parse_sink_mode(&val)?,
                _ => return Err(self.err_here(&format!("unknown INTO parameter '{key}'"))),
            }
        }
        self.expect_sym(')')?;

        if kind == SinkKind::Postgres && table.is_none() {
            return Err(self.err_here("INTO postgres(...) requires table = \"...\""));
        }

        let mut values = Vec::new();
        if self.eat_kw("VALUES") {
            self.expect_sym('(')?;
            while !self.peek_sym(')') {
                let col = self.expect_qualified_ident()?;
                let short = col.rsplit('.').next().unwrap_or(&col).to_string();
                values.push(short);
                if !self.eat_sym(',') {
                    break;
                }
            }
            self.expect_sym(')')?;
            if values.is_empty() {
                return Err(self.err_here("VALUES (...) cannot be empty"));
            }
        }

        Ok(IntoSink { kind, target, table, mode, values })
    }

    fn collect_expr_until(&mut self, stop_kws: &[&str], stop_on_rparen: bool) -> Result<String> {
        let mut parts = Vec::new();
        let mut depth = 0usize;
        while let Some(tok) = self.peek() {
            if depth == 0 {
                if let TokenKind::Ident(s) = &tok.kind
                    && stop_kws.iter().any(|k| s.eq_ignore_ascii_case(k))
                {
                    break;
                }
                if matches!(tok.kind, TokenKind::Symbol(';'))
                    || (stop_on_rparen && matches!(tok.kind, TokenKind::Symbol(')')))
                {
                    break;
                }
            }
            let tok = self.next().unwrap();
            if parts.len() >= MAX_EXPR_TOKENS {
                return Err(ShaleError::Syntax {
                    pos: tok.pos,
                    msg: format!("expression exceeds maximum complexity ({MAX_EXPR_TOKENS} tokens)"),
                });
            }
            match &tok.kind {
                TokenKind::Symbol('(') => {
                    depth += 1;
                    if depth > MAX_EXPR_DEPTH {
                        return Err(ShaleError::Syntax {
                            pos: tok.pos,
                            msg: format!("expression exceeds maximum nesting depth ({MAX_EXPR_DEPTH})"),
                        });
                    }
                    parts.push("(".into());
                }
                TokenKind::Symbol(')') => {
                    depth = depth.saturating_sub(1);
                    parts.push(")".into());
                }
                TokenKind::Str(s) => parts.push(format!("'{}'", s.replace('\'', "''"))),
                TokenKind::QuotedIdent(s) => parts.push(format!("\"{}\"", s.replace('"', "\"\""))),
                TokenKind::Ident(s) => {
                    if s.eq_ignore_ascii_case("SELECT")
                        || s.eq_ignore_ascii_case("GENERATE_SERIES")
                        || s.eq_ignore_ascii_case("RANGE")
                    {
                        return Err(ShaleError::Syntax {
                            pos: tok.pos,
                            msg: format!("'{s}' is not permitted inside filter or join expressions"),
                        });
                    }
                    parts.push(s.clone());
                }
                TokenKind::Number(s) | TokenKind::Op(s) => parts.push(s.clone()),
                TokenKind::Symbol(c) => parts.push(c.to_string()),
            }
        }
        if parts.is_empty() {
            return Err(self.err_here("expected expression"));
        }
        Ok(join_sql_tokens(&parts))
    }

    fn parse_usize(&mut self) -> Result<usize> {
        let tok = self.next().ok_or_else(|| self.err_here("expected integer"))?;
        match tok.kind {
            TokenKind::Number(n) => n.parse::<usize>().map_err(|_| self.err_here("invalid integer")),
            _ => Err(ShaleError::Syntax { pos: tok.pos, msg: "expected integer".into() }),
        }
    }

    fn expect_qualified_ident(&mut self) -> Result<String> {
        let mut out = self.expect_ident()?;
        while self.eat_sym('.') {
            out.push('.');
            out.push_str(&self.expect_ident()?);
        }
        Ok(out)
    }

    fn expect_kw(&mut self, kw: &str) -> Result<()> {
        if self.eat_kw(kw) { Ok(()) } else { Err(self.err_here(&format!("expected '{kw}'"))) }
    }

    fn eat_kw(&mut self, kw: &str) -> bool {
        let Some(Token { kind: TokenKind::Ident(s), .. }) = self.peek() else {
            return false;
        };
        if s.eq_ignore_ascii_case(kw) {
            self.idx += 1;
            true
        } else {
            false
        }
    }

    fn expect_ident(&mut self) -> Result<String> {
        let tok = self.next().ok_or_else(|| self.err_here("expected identifier"))?;
        match tok.kind {
            TokenKind::Ident(s) if !CLAUSE_KEYWORDS.iter().any(|k| s.eq_ignore_ascii_case(k)) => Ok(s),
            TokenKind::Ident(s) => Err(ShaleError::Syntax { pos: tok.pos, msg: format!("unexpected keyword '{s}'") }),
            _ => Err(ShaleError::Syntax { pos: tok.pos, msg: "expected identifier".into() }),
        }
    }

    fn expect_any_ident(&mut self) -> Result<String> {
        let tok = self.next().ok_or_else(|| self.err_here("expected identifier"))?;
        match tok.kind {
            TokenKind::Ident(s) => Ok(s),
            _ => Err(ShaleError::Syntax { pos: tok.pos, msg: "expected identifier".into() }),
        }
    }

    fn expect_str(&mut self) -> Result<String> {
        let tok = self.next().ok_or_else(|| self.err_here("expected string"))?;
        match tok.kind {
            TokenKind::Str(s) | TokenKind::QuotedIdent(s) => Ok(s),
            _ => Err(ShaleError::Syntax { pos: tok.pos, msg: "expected string literal".into() }),
        }
    }

    fn expect_sym(&mut self, ch: char) -> Result<()> {
        if self.eat_sym(ch) { Ok(()) } else { Err(self.err_here(&format!("expected '{ch}'"))) }
    }

    fn eat_sym(&mut self, ch: char) -> bool {
        if self.peek_sym(ch) {
            self.idx += 1;
            true
        } else {
            false
        }
    }

    fn peek_sym(&self, ch: char) -> bool {
        matches!(self.peek(), Some(Token { kind: TokenKind::Symbol(c), .. }) if *c == ch)
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.idx)
    }

    fn next(&mut self) -> Option<Token> {
        let t = self.tokens.get(self.idx).cloned();
        if t.is_some() {
            self.idx += 1;
        }
        t
    }

    fn err_here(&self, msg: &str) -> ShaleError {
        let pos = self.peek().map_or(0, |t| t.pos);
        ShaleError::Syntax { pos, msg: msg.into() }
    }
}

fn parse_sink_mode(val: &str) -> Result<SinkMode> {
    match val.to_ascii_lowercase().as_str() {
        "replace" => Ok(SinkMode::Replace),
        "append" => Ok(SinkMode::Append),
        "sync" => Ok(SinkMode::Sync),
        _ => Err(ShaleError::Syntax {
            pos: 0,
            msg: format!("unknown INTO mode '{val}', expected replace, append, or sync"),
        }),
    }
}

fn join_sql_tokens(parts: &[String]) -> String {
    let mut out = String::new();
    for (i, p) in parts.iter().enumerate() {
        if i > 0 && p != "." && p != "," && p != ")" && parts[i - 1] != "." && parts[i - 1] != "(" {
            out.push(' ');
        }
        out.push_str(p);
    }
    out
}
