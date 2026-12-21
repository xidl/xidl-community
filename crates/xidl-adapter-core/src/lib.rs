//! Language-neutral version adapter planner and wire-shape helpers for XIDL plugins.

mod classify;
mod collect;
pub mod error;
mod facts;
mod model;
mod needs;
mod planner;
mod references;
pub mod scope;
mod stored;
mod symbols;
pub mod union_wire;
mod unions;
mod update_marks;
mod updates;
pub mod wire_layout;

pub use model::*;
pub use needs::Needs;
pub use planner::AdapterPlanner;
pub use stored::{ConversionTree, StoredClosure, ValueTree, close_stored};
pub use symbols::{reader_key, stored_type};
pub use update_marks::{StoredBagPlan, UpdateMarkPlan, UpdateMarks};
pub use updates::{OperationUpdate, StepUpdates, Updates};
