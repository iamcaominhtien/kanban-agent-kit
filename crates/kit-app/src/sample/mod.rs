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
    pub overview: overview::Data,
    pub projects: projects::Data,
    pub sessions: sessions::Data,
    pub session: session::Data,
    pub usage: usage::Data,
    pub loaded: loaded::Data,
    pub context: context::Data,
    pub insights: insights::Data,
    pub live: live::Data,
    pub settings: settings::Data,
    pub states: states::Data,
    pub palette: palette::Data,
    pub turnoff: turnoff::Data,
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
