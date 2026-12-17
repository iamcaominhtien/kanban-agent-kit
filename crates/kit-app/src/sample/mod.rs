//! The `--sample` data: the union of what each screen's module adds. A screen ticket fills its own
//! file (`sample/overview.rs`, ...) and edits nothing here.

pub mod airun;
pub mod context;
pub mod insights;
pub mod live;
pub mod loaded;
pub mod overview;
pub mod palette;
pub mod projects;
pub mod sess2;
pub mod session;
pub mod sessions;
pub mod settings;
pub mod states;
pub mod turnoff;
pub mod usage;

/// Fixture data for every screen: one field per screen, of the type its module declares. A screen
/// ticket adds fields to its own module's `Data` and fills it in its own `fill`; nothing here changes.
#[derive(Clone, Debug, Default)]
pub struct Sample {
    /// Fake data for the Overview screen.
    pub overview: overview::Data,
    /// Fake data for the Projects screen.
    pub projects: projects::Data,
    /// Fake data for the Sessions screen.
    pub sessions: sessions::Data,
    /// Fake data for the Session screen.
    pub session: session::Data,
    /// Fake data for the Usage screen.
    pub usage: usage::Data,
    /// Fake data for the loaded screen.
    pub loaded: loaded::Data,
    /// Fake data for the context screen.
    pub context: context::Data,
    /// Fake data for the insights screen.
    pub insights: insights::Data,
    /// Fake data for the live screen.
    pub live: live::Data,
    /// Fake data for the settings screen.
    pub settings: settings::Data,
    /// Fake data for the states screen.
    pub states: states::Data,
    /// Fake data for the palette screen.
    pub palette: palette::Data,
    /// Fake data for the turnoff screen.
    pub turnoff: turnoff::Data,
    /// Fake data for the airun screen.
    pub airun: airun::Data,
}

/// The union of the 14 screens' fixtures.
pub fn build() -> Sample {
    let mut s = Sample::default();
    overview::fill(&mut s);
    projects::fill(&mut s);
    sessions::fill(&mut s);
    session::fill(&mut s);
    usage::fill(&mut s);
    loaded::fill(&mut s);
    context::fill(&mut s);
    insights::fill(&mut s);
    live::fill(&mut s);
    settings::fill(&mut s);
    states::fill(&mut s);
    palette::fill(&mut s);
    turnoff::fill(&mut s);
    airun::fill(&mut s);
    s
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_union_builds() {
        let _ = super::build();
    }
}
