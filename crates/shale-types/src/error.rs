use thiserror::Error;

pub type Result<T> = std::result::Result<T, ShaleError>;

#[derive(Debug, Error)]
pub enum ShaleError {
    #[error("parse error at {pos}: {msg}")]
    Syntax { pos: usize, msg: String },

    #[error("connector error: {0}")]
    Connector(String),

    #[error("synthesis error: {0}")]
    Synthesis(String),

    #[error("verification failed: {0}")]
    Verification(String),

    #[error("strict type violation at {file} [{sheet} R{row}:C{col}] raw='{raw}': expected {expected}")]
    StrictType {
        file: String,
        sheet: String,
        row: usize,
        col: usize,
        raw: String,
        expected: String,
    },

    #[error("cache error: {0}")]
    Cache(String),

    #[error("engine error: {0}")]
    Engine(String),

    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}
