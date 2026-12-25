//! Chapter selection: `70-80,85,90-92`, `70..80:2`, `latest:5`, `all`.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterRange {
    pub start: u32,
    pub end: u32,
    pub step: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChapterSelector {
    Ranges(Vec<ChapterRange>),
    Latest(usize),
    All,
}

/// Parse a chapter selector expression.
pub fn parse_selector(input: &str) -> Result<ChapterSelector, String> {
    let input = input.trim();
    if input.is_empty() {
        return Err("пустой список глав".into());
    }
    if input.eq_ignore_ascii_case("all") {
        return Ok(ChapterSelector::All);
    }
    if let Some(rest) = input.strip_prefix("latest:") {
        let count: usize = rest.parse().map_err(|_| format!("не число: {rest}"))?;
        return Ok(ChapterSelector::Latest(count));
    }
    if input.eq_ignore_ascii_case("latest") {
        return Ok(ChapterSelector::Latest(5));
    }

    let mut ranges = Vec::new();
    for part in input.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let (bounds, step) = match part.rsplit_once(':') {
            Some((bounds, step)) => {
                let step: u32 = step.parse().map_err(|_| format!("не число: {step}"))?;
                if step == 0 {
                    return Err("нулевой шаг".into());
                }
                (bounds, step)
            }
            None => (part, 1),
        };
        match parse_bounds(bounds)? {
            Some((start, end)) => {
                if start > end {
                    return Err(format!("неверный диапазон: {start}>{end}"));
                }
                ranges.push(ChapterRange { start, end, step });
            }
            None => {
                let number: u32 = bounds.parse().map_err(|_| format!("не число: {bounds}"))?;
                ranges.push(ChapterRange {
                    start: number,
                    end: number,
                    step: 1,
                });
            }
        }
    }
    if ranges.is_empty() {
        return Err("пустой список глав".into());
    }
    Ok(ChapterSelector::Ranges(ranges))
}

fn parse_bounds(value: &str) -> Result<Option<(u32, u32)>, String> {
    for separator in ["..", "-"] {
        if let Some((left, right)) = value.split_once(separator) {
            let start: u32 = left.parse().map_err(|_| format!("не число: {left}"))?;
            let end: u32 = right.parse().map_err(|_| format!("не число: {right}"))?;
            return Ok(Some((start, end)));
        }
    }
    Ok(None)
}

/// Explicit chapter numbers for a `Ranges` selector. `None` means the selector
/// needs the site's chapter list (`all` / `latest:N`).
pub fn selector_numbers(selector: &ChapterSelector) -> Option<Vec<u32>> {
    match selector {
        ChapterSelector::Ranges(ranges) => {
            let mut numbers = Vec::new();
            for range in ranges {
                let mut number = range.start;
                while number <= range.end {
                    numbers.push(number);
                    match number.checked_add(range.step) {
                        Some(next) => number = next,
                        None => break,
                    }
                }
            }
            numbers.sort_unstable();
            numbers.dedup();
            Some(numbers)
        }
        _ => None,
    }
}

/// Apply a selector to the chapter numbers found on the site.
pub fn select_chapters(selector: &ChapterSelector, available: &[u32]) -> Vec<u32> {
    match selector {
        ChapterSelector::All => available.to_vec(),
        ChapterSelector::Latest(count) => {
            available.iter().rev().take(*count).rev().copied().collect()
        }
        ChapterSelector::Ranges(ranges) => {
            let mut selected = Vec::new();
            for range in ranges {
                let mut number = range.start;
                loop {
                    if number > range.end {
                        break;
                    }
                    if available.contains(&number) {
                        selected.push(number);
                    }
                    match number.checked_add(range.step) {
                        Some(next) => number = next,
                        None => break,
                    }
                }
            }
            selected.sort_unstable();
            selected.dedup();
            selected
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ranges(value: &str) -> Vec<ChapterRange> {
        match parse_selector(value).unwrap() {
            ChapterSelector::Ranges(ranges) => ranges,
            other => panic!("unexpected selector: {other:?}"),
        }
    }

    #[test]
    fn parses_ranges_lists_and_steps() {
        assert_eq!(
            ranges("70-80"),
            vec![ChapterRange {
                start: 70,
                end: 80,
                step: 1
            }]
        );
        assert_eq!(
            ranges("70-80,85,90-92"),
            vec![
                ChapterRange {
                    start: 70,
                    end: 80,
                    step: 1
                },
                ChapterRange {
                    start: 85,
                    end: 85,
                    step: 1
                },
                ChapterRange {
                    start: 90,
                    end: 92,
                    step: 1
                }
            ]
        );
        assert_eq!(
            ranges("70..80:2"),
            vec![ChapterRange {
                start: 70,
                end: 80,
                step: 2
            }]
        );
    }

    #[test]
    fn parses_latest_and_all() {
        assert_eq!(parse_selector("all").unwrap(), ChapterSelector::All);
        assert_eq!(
            parse_selector("latest:3").unwrap(),
            ChapterSelector::Latest(3)
        );
        assert_eq!(
            parse_selector("latest").unwrap(),
            ChapterSelector::Latest(5)
        );
    }

    #[test]
    fn rejects_bad_selectors() {
        assert!(parse_selector("").is_err());
        assert!(parse_selector("abc").is_err());
        assert!(parse_selector("70-").is_err());
        assert!(parse_selector("80-70").is_err());
        assert!(parse_selector("70-80:0").is_err());
        assert!(parse_selector(",").is_err());
    }

    #[test]
    fn selects_existing_chapters_only() {
        let available = [69, 70, 71, 72, 73, 85, 90, 91, 92];
        assert_eq!(
            select_chapters(&parse_selector("70-80,85").unwrap(), &available),
            vec![70, 71, 72, 73, 85]
        );
        assert_eq!(
            select_chapters(&parse_selector("70..80:2").unwrap(), &available),
            vec![70, 72]
        );
        assert_eq!(
            select_chapters(&parse_selector("latest:3").unwrap(), &available),
            vec![90, 91, 92]
        );
        assert_eq!(
            select_chapters(&parse_selector("all").unwrap(), &available),
            available.to_vec()
        );
        assert_eq!(
            select_chapters(&parse_selector("999").unwrap(), &available),
            Vec::<u32>::new()
        );
    }

    #[test]
    fn selector_numbers_expands_explicit_ranges_only() {
        assert_eq!(
            selector_numbers(&parse_selector("70-72,75").unwrap()),
            Some(vec![70, 71, 72, 75])
        );
        assert_eq!(selector_numbers(&parse_selector("all").unwrap()), None);
        assert_eq!(selector_numbers(&parse_selector("latest:3").unwrap()), None);
    }
}
