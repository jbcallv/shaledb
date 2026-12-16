use shale_types::{ExecutionMode, Schema};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceTarget {
    Uri(String),
    Cte(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceRef {
    pub target: SourceTarget,
    pub alias: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinClause {
    pub source: SourceRef,
    pub on_expr: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CteDef {
    pub name: String,
    pub query: QueryAst,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AggFunc {
    Sum,
    Count,
    Avg,
    Min,
    Max,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AggExpr {
    pub func: AggFunc,
    pub arg: String,
    pub alias: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortDir {
    Asc,
    Desc,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderBy {
    pub expr: String,
    pub dir: SortDir,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SinkKind {
    Postgres,
    Parquet,
    Csv,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SinkMode {
    Replace,
    Append,
    Sync,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntoSink {
    pub kind: SinkKind,
    pub target: String,
    pub table: Option<String>,
    pub mode: SinkMode,
    pub values: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryAst {
    pub ctes: Vec<CteDef>,
    pub source: SourceRef,
    pub joins: Vec<JoinClause>,
    pub mode: ExecutionMode,
    pub where_clause: Option<String>,
    pub extract: Schema,
    pub auto_extract: bool,
    pub aggregates: Vec<AggExpr>,
    pub group_by: Vec<String>,
    pub having: Option<String>,
    pub order_by: Vec<OrderBy>,
    pub limit: Option<usize>,
    pub with_provenance: bool,
    pub into_sink: Option<IntoSink>,
}
