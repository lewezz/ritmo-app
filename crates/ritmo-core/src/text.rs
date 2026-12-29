use crate::DomainError;

/// Free text captured by the user. Never blank, otherwise kept exactly as typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapturedText(String);

impl CapturedText {
    pub fn new(raw: impl Into<String>) -> Result<Self, DomainError> {
        let raw = raw.into();
        if raw.trim().is_empty() {
            return Err(DomainError::EmptyText);
        }
        Ok(Self(raw))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Title of a task: trimmed and never empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Title(String);

impl Title {
    pub const MAX_CHARS: usize = 500;

    pub fn new(raw: &str) -> Result<Self, DomainError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(DomainError::EmptyTitle);
        }
        if trimmed.chars().count() > Self::MAX_CHARS {
            return Err(DomainError::TitleTooLong {
                max: Self::MAX_CHARS,
            });
        }
        Ok(Self(trimmed.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captured_text_is_kept_verbatim() {
        let text = CapturedText::new("  Llamar a Íñigo — ¿mañana?\n").unwrap();
        assert_eq!(text.as_str(), "  Llamar a Íñigo — ¿mañana?\n");
    }

    #[test]
    fn blank_text_is_rejected() {
        assert_eq!(CapturedText::new(" \n\t"), Err(DomainError::EmptyText));
        assert_eq!(Title::new("   "), Err(DomainError::EmptyTitle));
    }

    #[test]
    fn title_is_trimmed_and_limited_by_characters_not_bytes() {
        assert_eq!(Title::new("  Pagar  ").unwrap().as_str(), "Pagar");
        assert!(Title::new(&"ñ".repeat(Title::MAX_CHARS)).is_ok());
        assert_eq!(
            Title::new(&"ñ".repeat(Title::MAX_CHARS + 1)),
            Err(DomainError::TitleTooLong {
                max: Title::MAX_CHARS
            })
        );
    }
}
