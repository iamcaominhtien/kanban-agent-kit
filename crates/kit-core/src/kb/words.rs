//! The closed sets of words the board knows: ticket statuses, types, priorities and the kinds of
//! link between tickets. Each is an enum, so a word is typed once and a misspelling cannot compile.

/// A closed set of words with a fixed order.
pub trait Word: Sized + Copy + 'static {
    /// Every word, in the order the user is shown them.
    const ALL: &'static [Self];

    /// The word as the board spells it.
    fn as_str(self) -> &'static str;

    /// Every word as text, in order.
    fn names() -> Vec<&'static str> {
        Self::ALL.iter().map(|w| w.as_str()).collect()
    }

    /// The word a user typed, ignoring case and surrounding spaces.
    fn parse(v: &str) -> Option<Self> {
        let w = v.trim().to_ascii_lowercase();
        Self::ALL.iter().copied().find(|x| x.as_str() == w)
    }
}

macro_rules! words {
    ($(#[$meta:meta])* $name:ident { $($(#[$vmeta:meta])* $variant:ident => $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name {
            $($(#[$vmeta])* $variant),+
        }

        impl Word for $name {
            const ALL: &'static [Self] = &[$(Self::$variant),+];

            fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $text),+
                }
            }
        }
    };
}

words! {
    /// Where a ticket is in its life.
    Status {
        /// Not planned yet.
        Backlog => "backlog",
        /// Planned.
        Todo => "todo",
        /// Being worked on.
        InProgress => "in-progress",
        /// Work and its tests are done; waiting for the user.
        Review => "review",
        /// Being tested.
        Testing => "testing",
        /// Closed by the user.
        Done => "done",
        /// Will not be done.
        WontDo => "wont_do",
    }
}

words! {
    /// What kind of ticket it is.
    TicketType {
        /// Something is broken.
        Bug => "bug",
        /// A new capability.
        Feature => "feature",
        /// A piece of work.
        Task => "task",
        /// Upkeep.
        Chore => "chore",
        /// A ticket made of child tickets.
        Story => "story",
    }
}

words! {
    /// How soon a ticket matters.
    Priority {
        /// Can wait.
        Low => "low",
        /// The usual.
        Medium => "medium",
        /// Soon.
        High => "high",
        /// Now.
        Critical => "critical",
    }
}

words! {
    /// How two tickets are linked (not the same as blocking).
    Relation {
        /// Related.
        RelatesTo => "relates_to",
        /// The first causes the second.
        Causes => "causes",
        /// The first is caused by the second.
        CausedBy => "caused_by",
        /// The first duplicates the second.
        Duplicates => "duplicates",
        /// The first is duplicated by the second.
        DuplicatedBy => "duplicated_by",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip<W: Word + std::fmt::Debug + PartialEq>() {
        for w in W::ALL {
            assert_eq!(W::parse(w.as_str()), Some(*w));
            assert_eq!(
                W::parse(&format!("  {} ", w.as_str().to_ascii_uppercase())),
                Some(*w)
            );
        }
        assert_eq!(W::parse("nonsense"), None);
        assert_eq!(W::parse(""), None);
    }

    #[test]
    fn every_word_round_trips_and_a_stranger_is_refused() {
        round_trip::<Status>();
        round_trip::<TicketType>();
        round_trip::<Priority>();
        round_trip::<Relation>();
    }

    #[test]
    fn the_words_and_their_order_are_the_boards() {
        assert_eq!(
            Status::names(),
            [
                "backlog",
                "todo",
                "in-progress",
                "review",
                "testing",
                "done",
                "wont_do"
            ]
        );
        assert_eq!(
            TicketType::names(),
            ["bug", "feature", "task", "chore", "story"]
        );
        assert_eq!(Priority::names(), ["low", "medium", "high", "critical"]);
        assert_eq!(
            Relation::names(),
            [
                "relates_to",
                "causes",
                "caused_by",
                "duplicates",
                "duplicated_by"
            ]
        );
    }

    #[test]
    fn a_near_miss_is_not_a_word() {
        assert_eq!(Status::parse("in_progress"), None);
        assert_eq!(Status::parse("wont-do"), None);
        assert_eq!(Relation::parse("relates-to"), None);
    }
}
