use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// Words to look for, whatever their case and accents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query(Vec<String>);

impl Query {
    /// `None` if there is nothing to look for.
    pub fn new(text: &str) -> Option<Self> {
        let words: Vec<String> = fold(text).split_whitespace().map(str::to_owned).collect();
        (!words.is_empty()).then_some(Self(words))
    }

    /// Every word is in some of the texts, maybe as part of a longer one.
    pub fn matches<'a>(&self, texts: impl IntoIterator<Item = &'a str>) -> bool {
        let texts: Vec<String> = texts.into_iter().map(fold).collect();
        self.0
            .iter()
            .all(|word| texts.iter().any(|text| text.contains(word)))
    }
}

/// Lower case and without accents: "Íñigo" and "inigo" are the same.
fn fold(text: &str) -> String {
    text.nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn case_accents_and_order_do_not_matter() {
        let found =
            |query: &str, texts: &[&str]| Query::new(query).unwrap().matches(texts.iter().copied());
        assert!(found("inigo PAGAR", &["Pagar señal", "Llamar a Íñigo"]));
        // The same letter, composed and decomposed.
        assert!(found("sen\u{303}al", &["SE\u{d1}AL"]));
        assert!(found("señ", &["señal"]));
        assert!(!found("pagar ana", &["Pagar señal", "Llamar a Íñigo"]));
        // Words are not joined across fields.
        assert!(!found("ab", &["a", "b"]));
        assert_eq!(Query::new(" \n"), None);
    }
}
