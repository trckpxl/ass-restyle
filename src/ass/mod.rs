//! ASS/SSA document parsing, editing and serialization.

pub mod color;
pub mod document;
pub mod event;
pub mod fmt;
pub mod parser;
pub mod style;
pub mod tags;
pub mod writer;

pub use document::{Document, EventLine, FieldLine, Section, SectionKind, StyleLine};
pub use event::{Event, EventKind, TimeCode};
pub use parser::parse;
pub use style::Style;
pub use writer::to_string;
