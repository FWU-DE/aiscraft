//! OpenUI Lang (<https://www.openui.com>, spec 1.x, MIT) for interactive answers (#321): the
//! model writes a small program, the app draws it with its own components.
//!
//! - [`source`], [`parse`]: text to statements; [`eval`]: statements and state to a tree.
//! - [`library`]: what components, functions and actions there are; [`chat`]: ours, with the text
//!   the model learns them from and the plain Markdown of a tree.
//! - [`session`]: one program on screen: its state, its form fields and what a click does.
//!
//! Everything here is model output, so it is hostile input: sizes, nesting and work are bounded,
//! nothing panics, and no program reaches the network, files or tools. `Query` and `Mutation`
//! parse but never run (a query shows its defaults), and the model is not taught them.
//!
//! Checked against OpenUI's conformance cases (`tests/fixtures`), without the editing ones.

pub mod chat;
pub mod eval;
pub mod library;
pub mod parse;
pub mod rules;
pub mod session;
pub mod source;
pub mod value;

pub use session::{Event, Session};
pub use value::{Node, Step, Value};
