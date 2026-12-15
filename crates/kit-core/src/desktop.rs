//! The desktop app tools that add to Code sessions, with what each costs.
/// Tools the Claude desktop app adds to Code sessions. No file switches them
/// off (docs/research/05-claude-code-config-map.md section 2.5); the only file
/// lever is a `permissions.deny` rule `mcp__<server>`, which is EXPERIMENTAL.
pub struct DesktopTool {
    /// The MCP server name, as used in a `mcp__<name>` permission rule.
    pub name: &'static str,
    /// false: no file can switch it off, so kanban-kit refuses.
    pub lever: bool,
    /// Estimated tokens the tool adds to the start context of a session.
    pub est_tokens: u64,
    /// Short description of the tool, sometimes naming its real switch; shown before the switch status.
    pub note: &'static str,
}

/// The desktop app tools kanban-kit knows, with their cost and any switch.
pub const TOOLS: &[DesktopTool] = &[
    DesktopTool {
        name: "Claude_Browser",
        lever: true,
        est_tokens: 7446,
        note: "Browser tools: the real switch is Claude Desktop Settings > Code",
    },
    DesktopTool {
        name: "Claude_Code_iOS_Simulator",
        lever: false,
        est_tokens: 3417,
        note: "iOS Simulator: a managed setting (disableMobileSimulatorTools) is the real switch",
    },
    DesktopTool {
        name: "claude-artifacts",
        lever: true,
        est_tokens: 5915,
        note: "app-hosted tools",
    },
    DesktopTool {
        name: "visualize",
        lever: true,
        est_tokens: 1000,
        note: "app-hosted tools",
    },
    DesktopTool {
        name: "terminal",
        lever: true,
        est_tokens: 500,
        note: "app-hosted tools",
    },
    DesktopTool {
        name: "scheduled-tasks",
        lever: true,
        est_tokens: 500,
        note: "app-hosted tools",
    },
    DesktopTool {
        name: "ccd_session",
        lever: true,
        est_tokens: 500,
        note: "app-hosted tools",
    },
    DesktopTool {
        name: "ccd_view",
        lever: true,
        est_tokens: 500,
        note: "app-hosted tools",
    },
    DesktopTool {
        name: "ccd_window",
        lever: true,
        est_tokens: 500,
        note: "app-hosted tools",
    },
    DesktopTool {
        name: "ccd_settings",
        lever: true,
        est_tokens: 500,
        note: "app-hosted tools",
    },
    DesktopTool {
        name: "ccd_connectors",
        lever: true,
        est_tokens: 500,
        note: "app-hosted tools",
    },
];

/// The desktop tool with this name, or None when kanban-kit does not know it.
pub fn find(name: &str) -> Option<&'static DesktopTool> {
    TOOLS.iter().find(|t| t.name == name)
}

/// Warning shown with the permissions.deny lever: not yet confirmed to work.
pub const EXPERIMENTAL: &str =
    "experimental: only a permissions.deny rule can switch this off from a file, and it is not yet confirmed to remove the tools in the desktop app";
