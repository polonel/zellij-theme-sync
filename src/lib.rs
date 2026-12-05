pub mod config;
pub mod sync;
pub mod zellij;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Light,
    Dark,
}

impl Theme {
    pub fn from_registry(value: u32) -> Option<Self> {
        match value {
            0 => Some(Self::Dark),
            1 => Some(Self::Light),
            _ => None,
        }
    }

    pub fn action(self) -> &'static str {
        match self {
            Self::Light => "set-light-theme",
            Self::Dark => "set-dark-theme",
        }
    }
}
