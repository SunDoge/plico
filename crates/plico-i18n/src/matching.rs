//! MyGO i18n.Match (2b2ff53d, MIT). Ranking and region pinning follow
//! golang.org/x/text/language/match.go v0.43.0 (see licenses/Go-BSD.txt).
mod cache;
mod rules;
mod tag;
use rules::RULES;
use std::cmp::Reverse;
use tag::Candidate;

/// Select the first suitable reader language, returning the app's original supported spelling.
/// Equivalent languages and regions use CLDR written-language rules. A different writing
/// system or unrelated language yields `None` unless another preferred language matches.
/// The first 256 pairs of lists, including misses, are cached by content.
pub fn match_locale<'a>(preferred: &[&str], supported: &[&'a str]) -> Option<&'a str> {
    cache::lookup(preferred, supported).map(|index| supported[index])
}

/// Canonical base language without region, script or variants. A script or region
/// can identify the language when the primary subtag is undetermined.
pub fn base(input: &str) -> Option<String> {
    Some(Candidate::parse(input)?.language().to_string())
}

// Confidence, original language and region, region-group distance, paradigm region,
// then original script, in the order used by the upstream matcher.
#[derive(PartialOrd, Ord, PartialEq, Eq)]
struct Score {
    confidence: u8,
    same_language: bool,
    same_explicit_region: bool,
    region_distance: Reverse<u8>,
    paradigm_region: bool,
    same_explicit_script: bool,
}
const EXACT: u8 = 3;
const HIGH: u8 = 2;

fn choose(preferred: &[&str], supported: &[&str]) -> Option<usize> {
    let have: Vec<_> = supported
        .iter()
        .enumerate()
        .filter_map(|(i, tag)| Some((i, Candidate::parse(tag)?)))
        .collect();
    let want: Vec<_> = preferred
        .iter()
        .filter_map(|tag| Candidate::parse(tag))
        .collect();
    let mut best: Option<(Score, usize, &Candidate)> = None;
    let mut pinned = false;
    for (pos, desired) in want.iter().enumerate() {
        let lang = desired.language();
        if pinned && best.as_ref().is_some_and(|(_, _, p)| p.language() != lang) {
            continue;
        }
        let pin_if_matched = !want[pos + 1..].iter().any(|next| next.language() == lang);
        let mut candidates: Vec<_> = have
            .iter()
            .filter_map(|(i, offered)| {
                let (rank, confidence) =
                    RULES.relation(lang.as_str(), offered.language().as_str())?;
                Some((rank, confidence, i, offered))
            })
            .collect();
        candidates.sort_by_key(|entry| entry.0);
        let mut seen: Vec<&Candidate> = Vec::new();
        for (_, mut confidence, index, offered) in candidates {
            // An earlier candidate in this same list may have pinned the incumbent.
            if pinned && best.as_ref().is_some_and(|(_, _, p)| p.language() != lang) {
                break;
            }
            if seen.iter().any(|prev| prev.same_rest(offered)) {
                continue;
            }
            seen.push(offered);
            if best
                .as_ref()
                .is_some_and(|(prev, _, _)| confidence < prev.confidence)
            {
                continue;
            }
            if (desired.exact_only() || offered.exact_only()) && desired.tag != offered.tag {
                continue;
            }
            if let Some((prev, _, first)) = &best
                && first.language() == lang
                && prev.region_distance == Reverse(4)
                && RULES.distance(
                    lang.as_str(),
                    offered.script(),
                    first.region(),
                    offered.region(),
                ) != 4
            {
                continue;
            }
            if confidence == EXACT && desired.script() == offered.script() {
                pinned = pin_if_matched;
            }
            let d = &desired.tag.id;
            let h = &offered.tag.id;
            if !desired.same_rest(offered) {
                if desired.script() != offered.script() {
                    if RULES
                        .alternate
                        .get(&(lang.as_str(), offered.script()))
                        .copied()
                        != Some(desired.script())
                    {
                        continue;
                    }
                    confidence = 1;
                } else if desired.region() != offered.region() {
                    confidence = confidence.min(HIGH);
                }
            }
            let score = Score {
                confidence,
                same_language: d.language == h.language,
                same_explicit_region: d.region.is_some() && d.region == h.region,
                region_distance: Reverse(RULES.distance(
                    lang.as_str(),
                    desired.script(),
                    desired.region(),
                    offered.region(),
                )),
                paradigm_region: RULES.paradigm(lang.as_str(), offered.region()),
                same_explicit_script: d.script.is_some() && d.script == h.script,
            };
            if best.as_ref().is_none_or(|(prev, _, _)| score > *prev) {
                best = Some((score, *index, desired));
            }
        }
        if best
            .as_ref()
            .is_some_and(|(score, _, _)| score.confidence == EXACT)
        {
            break;
        }
    }
    best.filter(|(score, _, _)| score.confidence >= HIGH)
        .map(|(_, i, _)| i)
}
