//! The names of the keys `kb` puts into the requests it sends to the board (and reads from its
//! answers). A key is typed here once; everywhere else it is one of these constants.

/// The project a request is about.
pub const PROJECT_ID: &str = "project_id";
/// The ticket a request is about.
pub const TICKET_ID: &str = "ticket_id";
/// The page a request is about.
pub const PAGE_ID: &str = "page_id";
/// The parent of a ticket or page.
pub const PARENT_ID: &str = "parent_id";
/// The ticket (or page) the other end of a link points at.
pub const TARGET_ID: &str = "target_id";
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A key typed wrong here would only show against a real board. The tool list this kit was
    /// written for names every property `manage_ticket` takes, and each key is one of them.
    #[test]
    fn every_key_is_a_property_manage_ticket_takes() {
        let base: serde_json::Value =
            serde_json::from_str(include_str!("expected_tools.json")).unwrap();
        let props = base["manage_ticket"]["props"].as_array().unwrap();
        for key in [
            PROJECT_ID,
            TICKET_ID,
            ACTION,
            TITLE,
            DESCRIPTION,
            PRIORITY,
            TYPE,
            STATUS,
            PAGE_ID,
            PARENT_ID,
            TARGET_ID,
        ] {
            assert!(
                props.iter().any(|p| p == key),
                "manage_ticket takes no property named {key:?}"
            );
        }
    }
}
