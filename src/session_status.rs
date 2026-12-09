use zellij_theme_sync::{Theme, sync::SessionState};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionStatus {
    Accepted,
    Pending,
    AdminHelper,
    NeedsAdminSetup,
    Error,
}

impl SessionStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Accepted => "Accepted",
            Self::Pending => "Pending",
            Self::AdminHelper => "Via admin helper",
            Self::NeedsAdminSetup => "Admin setup needed",
            Self::Error => "Error",
        }
    }

    pub fn needs_attention(self) -> bool {
        matches!(self, Self::NeedsAdminSetup | Self::Error)
    }
}

pub fn classify(state: &SessionState, theme: Option<Theme>, helper_ready: bool) -> SessionStatus {
    if let Some(error) = &state.error {
        let error = error.to_ascii_lowercase();
        if error.contains("access is denied") || error.contains("administrator console") {
            return if helper_ready {
                SessionStatus::AdminHelper
            } else {
                SessionStatus::NeedsAdminSetup
            };
        }
        return SessionStatus::Error;
    }
    if state.theme.is_some() && state.theme == theme {
        SessionStatus::Accepted
    } else {
        SessionStatus::Pending
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn administrator_session_is_neutral_only_with_a_ready_helper() {
        let state = SessionState {
            error: Some("Access is denied. (os error 5)".into()),
            ..SessionState::default()
        };
        assert_eq!(
            classify(&state, Some(Theme::Dark), true),
            SessionStatus::AdminHelper
        );
        assert!(!classify(&state, Some(Theme::Dark), true).needs_attention());
        assert_eq!(
            classify(&state, Some(Theme::Dark), false),
            SessionStatus::NeedsAdminSetup
        );
        assert!(classify(&state, Some(Theme::Dark), false).needs_attention());
    }

    #[test]
    fn other_errors_remain_visible() {
        let state = SessionState {
            error: Some("Zellij command timed out".into()),
            ..SessionState::default()
        };
        assert!(classify(&state, Some(Theme::Dark), true).needs_attention());
    }
}
