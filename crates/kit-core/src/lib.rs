//! kit-core: read and safely edit the files that decide which Claude Code
//! context pieces (plugins, MCP servers, skills, agents, desktop tools) load.
pub mod agentcfg;
pub mod agents;
pub mod bundles;
pub mod changes;
pub mod context;
/// The desktop app tools that add to Code sessions, with what each costs.
pub mod desktop;
pub mod digest;
pub mod docsjob;
pub mod doctor;
/// The error type of the library and the exit code each kind of error gives.
pub mod error;
/// Token and character estimates for the files that make up the start context.
pub mod estimate;
pub mod gitx;
pub mod inbox;
pub mod install;
pub mod items;
pub mod jobexec;
pub mod jobrun;
pub mod jobs;
/// JSON files read and written with their layout kept, and helpers to reach values.
pub mod jsondoc;
pub mod kb;
pub mod learner;
pub mod lesson;
pub mod limits;
pub mod memory;
/// Checks the names of items before they go into JSON or permission rules.
pub mod names;
pub mod patch;
/// Where kanban-kit and Claude Code keep their files, from HOME and the working folder.
pub mod paths;
pub mod plan;
pub mod redact;
pub mod router;
pub mod runner;
pub mod setup;
pub mod timeutil;
pub mod wiki;

pub use agents::{AgentEdit, SubagentModel};
pub use changes::{Change, Kind, Target};
pub use error::{KitError, Result};
pub use install::{Bundle, Install, Op, Uninstall};
pub use items::{Item, Scope};
pub use paths::Env;
pub use plan::{Engine, FilePlan, Kept, Plan, Written};
