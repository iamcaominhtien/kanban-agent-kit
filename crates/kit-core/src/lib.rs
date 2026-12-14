//! kit-core: read and safely edit the files that decide which Claude Code
//! context pieces (plugins, MCP servers, skills, agents, desktop tools) load.
pub mod agentcfg;
pub mod agents;
pub mod bundles;
pub mod changes;
pub mod context;
pub mod desktop;
pub mod digest;
pub mod docsjob;
pub mod doctor;
pub mod error;
pub mod estimate;
pub mod gitx;
pub mod install;
pub mod items;
pub mod jobrun;
pub mod jobs;
pub mod jsondoc;
pub mod kb;
pub mod limits;
pub mod memory;
pub mod names;
pub mod patch;
pub mod paths;
pub mod plan;
pub mod redact;
pub mod router;
pub mod runner;
pub mod setup;
pub mod timeutil;

pub use agents::{AgentEdit, SubagentModel};
pub use changes::{Change, Kind, Target};
pub use error::{KitError, Result};
pub use install::{Bundle, Install, Op, Uninstall};
pub use items::{Item, Scope};
pub use paths::Env;
pub use plan::{Engine, FilePlan, Kept, Plan, Written};
