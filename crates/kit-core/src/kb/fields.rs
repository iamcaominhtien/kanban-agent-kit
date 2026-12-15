//! The names of the keys `kb` puts into the requests it sends to the board (and reads from its
//! answers). A key is typed here once; everywhere else it is one of these constants.

/// The project a request is about.
pub const PROJECT_ID: &str = "project_id";
/// The ticket a request is about.
pub const TICKET_ID: &str = "ticket_id";
/// What a tool call does (`create`, `update`, `link`, ...).
pub const ACTION: &str = "action";
/// A ticket's or page's title.
pub const TITLE: &str = "title";
/// A ticket's description.
pub const DESCRIPTION: &str = "description";
/// A ticket's priority.
pub const PRIORITY: &str = "priority";
/// A ticket's type.
pub const TYPE: &str = "type";
/// A ticket's status.
pub const STATUS: &str = "status";
