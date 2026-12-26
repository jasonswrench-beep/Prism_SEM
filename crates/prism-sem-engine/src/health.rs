//! What a column of numbers looks like when a file is opened: an identifier, two codes, or a few codes.

/// An identifier: nearly every case a different whole number, either running as a sequence (such as 1 to n) or under
/// a name such as id or participant. Opening a text file or a workbook measures one as nominal, and Data Health flags
/// one measured as scale.
pub(crate) fn looks_like_identifier(name: &str, vals: &[f64]) -> bool {
    if vals.is_empty() || !vals.iter().all(|x| x.fract() == 0.0) {
        return false;
    }
    let mut uniq: Vec<u64> = vals.iter().map(|x| x.to_bits()).collect();
    uniq.sort_unstable();
    uniq.dedup();
    let nearly_all = uniq.len() * 10 >= vals.len() * 9;
    let (lo, hi) = (vals.iter().copied().fold(f64::INFINITY, f64::min), vals.iter().copied().fold(f64::NEG_INFINITY, f64::max));
    let sequence = vals.len() >= 10 && nearly_all && hi - lo + 1.0 <= 1.2 * uniq.len() as f64;
    sequence || id_like_name(name) && nearly_all
}

/// Two different whole numbers and no others, in ten cases or more: codes for two categories (0 and 1, 1 and 2).
pub(crate) fn two_codes(vals: &[f64]) -> bool {
    vals.len() >= 10 && vals.iter().all(|x| x.fract() == 0.0) && distinct(vals) == 2
}

/// Three to ten different whole numbers from 0 to 10, each used several times over, in 20 cases or more: perhaps a
/// rating or categories, perhaps a count.
pub(crate) fn few_codes(vals: &[f64]) -> bool {
    let k = distinct(vals);
    vals.len() >= 20 && (3..=10).contains(&k) && vals.len() >= 4 * k && vals.iter().all(|x| x.fract() == 0.0 && (0.0..=10.0).contains(x))
}

fn distinct(vals: &[f64]) -> usize {
    let mut u: Vec<u64> = vals.iter().map(|x| (x + 0.0).to_bits()).collect();
    u.sort_unstable();
    u.dedup();
    u.len()
}

fn id_like_name(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    // A name in camel case ending in Id or ID (ResponseId, StudentID): a lowercase letter, then the suffix.
    let camel = [name.strip_suffix("Id"), name.strip_suffix("ID")].into_iter().flatten().any(|stem| stem.chars().last().is_some_and(|c| c.is_ascii_lowercase()));
    n == "id" || n.ends_with("_id") || n.ends_with(".id") || n.ends_with("id") && n.len() <= 6 || camel || n.starts_with("id_") || ["key", "case", "caseid", "respondent", "responseid", "participant", "subject", "pid", "sid", "record"].contains(&n.as_str())
}
