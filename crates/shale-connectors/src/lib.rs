pub mod discover;
pub mod document;
pub mod fingerprint;
pub mod reader;
pub mod sheet;

pub use discover::{discover_sources, SourceFile, SourceFormat};
pub use fingerprint::template_signature;
pub use reader::read_sheets;
pub use sheet::{RawCell, RawSheet};
