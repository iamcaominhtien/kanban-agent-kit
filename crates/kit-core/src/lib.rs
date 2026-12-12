//! kit-core: read and safely edit the files that decide which Claude Code
//! context pieces (plugins, MCP servers, skills, agents, desktop tools) load.
pub mod changes;
pub mod context;
pub mod desktop;
pub mod error;
pub mod estimate;
pub mod items;
pub mod jsondoc;
pub mod names;
pub mod patch;
pub mod paths;
pub mod plan;

pub use changes::{Change, Kind, Target};
pub use error::{KitError, Result};
pub use items::{Item, Scope};
pub use paths::Env;
pub use plan::{Engine, FilePlan, Plan, Written};
