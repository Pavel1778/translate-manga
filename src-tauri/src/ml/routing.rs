//! A.2 language→engine routing.
//!
//! Only the A.1 detector is wired. The specialised recognisers (manga-ocr for
//! Japanese, PaddleOCR for Chinese/Korean) are not integrated or verified, so
//! `available_engine` keeps Tesseract as the only engine. `select_engine`
//! records the intended target and is unit-tested, without pretending an
//! unverified model runs.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    Tesseract,
    MangaOcr,
    PaddleOcr,
}

/// Intended engine for a Tesseract-style language string (`chi_sim+eng`, …).
pub fn select_engine(language: &str) -> Engine {
    let primary = language.split('+').next().unwrap_or(language).trim();
    if primary.starts_with("jpn") {
        Engine::MangaOcr
    } else if primary.starts_with("chi") || primary.starts_with("kor") {
        Engine::PaddleOcr
    } else {
        Engine::Tesseract
    }
}

/// Engine that is actually compiled and verified today. A.2 models are not
/// wired, so this is always Tesseract.
pub fn available_engine(language: &str) -> Engine {
    let _ = select_engine(language);
    Engine::Tesseract
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_by_primary_language() {
        assert_eq!(select_engine("jpn"), Engine::MangaOcr);
        assert_eq!(select_engine("jpn+eng"), Engine::MangaOcr);
        assert_eq!(select_engine("chi_sim"), Engine::PaddleOcr);
        assert_eq!(select_engine("chi_tra+eng"), Engine::PaddleOcr);
        assert_eq!(select_engine("kor"), Engine::PaddleOcr);
        assert_eq!(select_engine("eng"), Engine::Tesseract);
        assert_eq!(select_engine(""), Engine::Tesseract);
    }

    #[test]
    fn only_tesseract_is_available_until_a2_lands() {
        assert_eq!(available_engine("jpn"), Engine::Tesseract);
        assert_eq!(available_engine("chi_sim"), Engine::Tesseract);
    }
}
