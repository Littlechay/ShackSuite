//! Field-level validation and normalisation shared by the API and the ADIF importer.
//!
//! Each validator takes raw text and returns the normalised value or a short message
//! describing what is wrong. [`Checker`] applies validators to whole records and collects
//! the messages, either as hard errors (API input) or as warnings that drop the offending
//! optional field (ADIF import, where one bad field shouldn't lose a whole QSO).

/// How strictly a record is checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strictness {
    /// Any invalid field is an error. Used for API input.
    Strict,
    /// Invalid optional fields are dropped with a warning. Used for ADIF import.
    Lenient,
}

/// Normalises a callsign: trimmed, upper case, letters, digits and `/` only.
pub fn callsign(s: &str) -> Result<String, String> {
    let s = s.trim().to_ascii_uppercase();
    if s.is_empty() || s.len() > 20 {
        return Err("must be 1 to 20 characters".into());
    }
    if !s.chars().all(|c| c.is_ascii_alphanumeric() || c == '/') {
        return Err("may contain only letters, digits and '/'".into());
    }
    if s.starts_with('/') || s.ends_with('/') || s.contains("//") {
        return Err("has a misplaced '/'".into());
    }
    Ok(s)
}

/// Normalises a 4, 6 or 8 character Maidenhead locator to the usual `AB12cd34` casing.
pub fn grid(s: &str) -> Result<String, String> {
    let s = s.trim();
    let bytes = s.as_bytes();
    if !s.is_ascii() || !matches!(bytes.len(), 4 | 6 | 8) {
        return Err("must be a 4, 6 or 8 character Maidenhead locator".into());
    }
    let ok = |i: usize| -> bool {
        let b = bytes[i].to_ascii_uppercase();
        match i {
            0 | 1 => (b'A'..=b'R').contains(&b),
            2 | 3 | 6 | 7 => b.is_ascii_digit(),
            _ => (b'A'..=b'X').contains(&b),
        }
    };
    if !(0..bytes.len()).all(ok) {
        return Err("is not a valid Maidenhead locator".into());
    }
    Ok(s.chars()
        .enumerate()
        .map(|(i, c)| match i {
            0 | 1 => c.to_ascii_uppercase(),
            4 | 5 => c.to_ascii_lowercase(),
            _ => c,
        })
        .collect())
}

fn is_leap(year: u32) -> bool {
    (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400)
}

/// Checks a `YYYY-MM-DD` calendar date (year 1900 or later).
pub fn date(s: &str) -> Result<String, String> {
    let s = s.trim();
    let shape = s.len() == 10
        && s.char_indices().all(|(i, c)| match i {
            4 | 7 => c == '-',
            _ => c.is_ascii_digit(),
        });
    if !shape {
        return Err("must be a date in the form YYYY-MM-DD".into());
    }
    let year: u32 = s[0..4].parse().map_err(|_| "invalid year")?;
    let month: u32 = s[5..7].parse().map_err(|_| "invalid month")?;
    let day: u32 = s[8..10].parse().map_err(|_| "invalid day")?;
    let days_in_month = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(year) => 29,
        2 => 28,
        _ => return Err("month must be 01 to 12".into()),
    };
    if year < 1900 || day == 0 || day > days_in_month {
        return Err("is not a valid calendar date".into());
    }
    Ok(s.to_owned())
}

/// Checks a `HH:MM` or `HH:MM:SS` time and normalises it to `HH:MM:SS`.
pub fn time(s: &str) -> Result<String, String> {
    let s = s.trim();
    let parts: Vec<&str> = s.split(':').collect();
    if !matches!(parts.len(), 2 | 3)
        || parts
            .iter()
            .any(|p| p.len() != 2 || !p.chars().all(|c| c.is_ascii_digit()))
    {
        return Err("must be a time in the form HH:MM or HH:MM:SS".into());
    }
    let n = |i: usize| -> u32 { parts.get(i).map_or(0, |p| p.parse().unwrap_or(99)) };
    if n(0) > 23 || n(1) > 59 || n(2) > 59 {
        return Err("is not a valid time of day".into());
    }
    Ok(format!("{:02}:{:02}:{:02}", n(0), n(1), n(2)))
}

/// Every ADIF band, from long wavelength to short.
pub const ADIF_BANDS: &[&str] = &[
    "2190m", "630m", "560m", "160m", "80m", "60m", "40m", "30m", "20m", "17m", "15m", "12m", "10m",
    "8m", "6m", "5m", "4m", "2m", "1.25m", "70cm", "33cm", "23cm", "13cm", "9cm", "6cm", "3cm",
    "1.25cm", "6mm", "4mm", "2.5mm", "2mm", "1mm",
];

/// Where a band comes in [`ADIF_BANDS`]; bands it doesn't know come last.
pub fn band_order(band: &str) -> usize {
    ADIF_BANDS
        .iter()
        .position(|b| *b == band)
        .unwrap_or(ADIF_BANDS.len())
}

/// Normalises a band name such as `20m` or `70cm` (lower case, letters, digits and `.`).
pub fn band(s: &str) -> Result<String, String> {
    let s = s.trim().to_ascii_lowercase();
    if s.is_empty() || s.len() > 10 || !s.chars().all(|c| c.is_ascii_alphanumeric() || c == '.') {
        return Err("must be a band name such as 20m or 70cm".into());
    }
    Ok(s)
}

/// Normalises a mode or submode: upper case, letters, digits and `-`.
pub fn mode(s: &str) -> Result<String, String> {
    let s = s.trim().to_ascii_uppercase();
    if s.is_empty() || s.len() > 20 || !s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err("must be 1 to 20 letters, digits or '-'".into());
    }
    Ok(s)
}

/// Normalises a single-letter status code such as `Y`, `N`, `R` or `Q`.
pub fn status(s: &str) -> Result<String, String> {
    let s = s.trim().to_ascii_uppercase();
    if s.len() != 1 || !s.chars().all(|c| c.is_ascii_uppercase()) {
        return Err("must be a single letter".into());
    }
    Ok(s)
}

/// Checks how a QSL travels: ADIF's `B` (bureau), `D` (direct), `E` (electronic) or `M`
/// (manager).
pub fn qsl_route(s: &str) -> Result<String, String> {
    let s = s.trim().to_ascii_uppercase();
    if ["B", "D", "E", "M"].contains(&s.as_str()) {
        Ok(s)
    } else {
        Err("must be B (bureau), D (direct), E (electronic) or M (manager)".into())
    }
}

/// Checks a continent code.
pub fn continent(s: &str) -> Result<String, String> {
    let s = s.trim().to_ascii_uppercase();
    if ["AF", "AN", "AS", "EU", "NA", "OC", "SA"].contains(&s.as_str()) {
        Ok(s)
    } else {
        Err("must be one of AF, AN, AS, EU, NA, OC, SA".into())
    }
}

/// Checks free text: trimmed, at most 255 characters, no control characters.
pub fn text(s: &str) -> Result<String, String> {
    let s = s.trim();
    if s.chars().count() > 255 {
        return Err("is longer than 255 characters".into());
    }
    if s.chars().any(|c| c.is_ascii_control()) {
        return Err("contains control characters".into());
    }
    Ok(s.to_owned())
}

/// Checks longer free text such as comments: at most 4000 characters; line breaks and tabs
/// are allowed, other control characters are not.
pub fn long_text(s: &str) -> Result<String, String> {
    let s = s.trim();
    if s.chars().count() > 4000 {
        return Err("is longer than 4000 characters".into());
    }
    if s.chars()
        .any(|c| c.is_ascii_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err("contains control characters".into());
    }
    Ok(s.to_owned())
}

/// Checks the name of a preserved ADIF field: upper-case letters, digits and `_`.
pub fn adif_field_name(s: &str) -> Result<String, String> {
    if !s.is_empty()
        && s.len() <= 64
        && s.chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
    {
        Ok(s.to_owned())
    } else {
        Err("is not a valid ADIF field name".into())
    }
}

/// Like [`text`] but upper-cased (states, IOTA and SOTA references and the like).
pub fn upper_text(s: &str) -> Result<String, String> {
    text(s).map(|t| t.to_uppercase())
}

/// Checks a short lower-case token such as a record source (`manual`, `adif_import`).
pub fn token(s: &str) -> Result<String, String> {
    let s = s.trim().to_ascii_lowercase();
    if s.is_empty()
        || s.len() > 32
        || !s
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
    {
        return Err("must be 1 to 32 lower-case letters, digits, '_' or '-'".into());
    }
    Ok(s)
}

/// Checks a UTC timestamp in the form stored by the database, `YYYY-MM-DDTHH:MM:SS.sssZ`.
pub fn timestamp(s: &str) -> Result<String, String> {
    let s = s.trim();
    let shape = s.len() == 24
        && s.char_indices().all(|(i, c)| match i {
            4 | 7 => c == '-',
            10 => c == 'T',
            13 | 16 => c == ':',
            19 => c == '.',
            23 => c == 'Z',
            _ => c.is_ascii_digit(),
        });
    if !shape {
        return Err("must be a timestamp like 2026-01-31T12:34:56.789Z".into());
    }
    date(&s[0..10])?;
    time(&s[11..19])?;
    Ok(s.to_owned())
}

/// Frequency in MHz: positive and finite.
pub fn freq_mhz(v: f64) -> Result<f64, String> {
    if v.is_finite() && v > 0.0 && v < 1_000_000.0 {
        Ok(v)
    } else {
        Err("must be a positive frequency in MHz".into())
    }
}

/// Transmit power in watts: zero or more, finite.
pub fn power_watts(v: f64) -> Result<f64, String> {
    if v.is_finite() && (0.0..=1_000_000.0).contains(&v) {
        Ok(v)
    } else {
        Err("must be a power in watts, zero or more".into())
    }
}

/// DXCC entity number.
pub fn dxcc(v: i64) -> Result<i64, String> {
    if (0..=999).contains(&v) {
        Ok(v)
    } else {
        Err("must be a DXCC entity number from 0 to 999".into())
    }
}

/// A serial number, zero or more.
pub fn serial(v: i64) -> Result<i64, String> {
    if (0..=999_999_999).contains(&v) {
        Ok(v)
    } else {
        Err("must be zero or more".into())
    }
}

/// A database row id.
pub fn row_id(v: i64) -> Result<i64, String> {
    if v >= 1 {
        Ok(v)
    } else {
        Err("must be 1 or more".into())
    }
}

/// Applies validators to a record's fields and collects the problems.
#[derive(Debug)]
pub struct Checker {
    strictness: Strictness,
    warnings: Vec<String>,
    errors: Vec<String>,
}

impl Checker {
    /// Starts a new check.
    pub fn new(strictness: Strictness) -> Self {
        Self {
            strictness,
            warnings: Vec::new(),
            errors: Vec::new(),
        }
    }

    fn reject(&mut self, field: &str, msg: &str) {
        let line = format!("{field} {msg}");
        match self.strictness {
            Strictness::Strict => self.errors.push(line),
            Strictness::Lenient => self.warnings.push(format!("{line}; not used")),
        }
    }

    /// Reports a problem with a field: an error when strict, a warning when lenient.
    pub fn problem(&mut self, field: &str, message: &str) {
        self.reject(field, message);
    }

    /// Records an error regardless of strictness.
    pub fn error(&mut self, message: impl Into<String>) {
        self.errors.push(message.into());
    }

    /// Normalises an optional text field. Blank becomes `None`.
    pub fn opt_str(
        &mut self,
        field: &str,
        value: &mut Option<String>,
        check: fn(&str) -> Result<String, String>,
    ) {
        let Some(raw) = value.take() else { return };
        if raw.trim().is_empty() {
            return;
        }
        match check(&raw) {
            Ok(v) => *value = Some(v),
            Err(msg) => self.reject(field, &msg),
        }
    }

    /// Normalises an optional decimal field.
    pub fn opt_f64(
        &mut self,
        field: &str,
        value: &mut Option<f64>,
        check: fn(f64) -> Result<f64, String>,
    ) {
        let Some(raw) = value.take() else { return };
        match check(raw) {
            Ok(v) => *value = Some(v),
            Err(msg) => self.reject(field, &msg),
        }
    }

    /// Normalises an optional integer field.
    pub fn opt_i64(
        &mut self,
        field: &str,
        value: &mut Option<i64>,
        check: fn(i64) -> Result<i64, String>,
    ) {
        let Some(raw) = value.take() else { return };
        match check(raw) {
            Ok(v) => *value = Some(v),
            Err(msg) => self.reject(field, &msg),
        }
    }

    /// Normalises a required text field. Missing or invalid is always an error.
    pub fn required_str(
        &mut self,
        field: &str,
        value: &mut Option<String>,
        check: fn(&str) -> Result<String, String>,
    ) {
        let raw = value.take().unwrap_or_default();
        if raw.trim().is_empty() {
            self.errors.push(format!("{field} is required"));
            return;
        }
        match check(&raw) {
            Ok(v) => *value = Some(v),
            Err(msg) => self.errors.push(format!("{field} {msg}")),
        }
    }

    /// Finishes the check: the warnings if there were no errors, otherwise the errors.
    pub fn finish(self) -> Result<Vec<String>, Vec<String>> {
        if self.errors.is_empty() {
            Ok(self.warnings)
        } else {
            Err(self.errors)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn callsigns_are_uppercased_and_checked() {
        assert_eq!(callsign(" g4abc/p ").unwrap(), "G4ABC/P");
        assert!(callsign("").is_err());
        assert!(callsign("G4 ABC").is_err());
        assert!(callsign("/G4ABC").is_err());
        assert!(callsign(&"A".repeat(21)).is_err());
    }

    #[test]
    fn grids_are_normalised() {
        assert_eq!(grid("io91").unwrap(), "IO91");
        assert_eq!(grid("io91WM").unwrap(), "IO91wm");
        assert_eq!(grid("IO91wm12").unwrap(), "IO91wm12");
        assert!(grid("IO9").is_err());
        assert!(grid("SS11").is_err());
        assert!(grid("IO91zz").is_err());
        assert!(grid("IO91wm1").is_err());
    }

    #[test]
    fn dates_are_calendar_checked() {
        assert!(date("2024-02-29").is_ok());
        assert!(date("2023-02-29").is_err());
        assert!(date("2026-13-01").is_err());
        assert!(date("2026-04-31").is_err());
        assert!(date("1899-12-31").is_err());
        assert!(date("20260101").is_err());
    }

    #[test]
    fn times_are_normalised_to_seconds() {
        assert_eq!(time("12:34").unwrap(), "12:34:00");
        assert_eq!(time("01:02:03").unwrap(), "01:02:03");
        assert!(time("24:00").is_err());
        assert!(time("12:60").is_err());
        assert!(time("1:30").is_err());
    }

    #[test]
    fn bands_modes_and_statuses() {
        assert_eq!(band("20M").unwrap(), "20m");
        assert_eq!(band("1.25m").unwrap(), "1.25m");
        assert!(band("20 m").is_err());
        assert_eq!(mode("ft8").unwrap(), "FT8");
        assert_eq!(status("y").unwrap(), "Y");
        assert!(status("YY").is_err());
        assert!(status("1").is_err());
    }

    #[test]
    fn continent_uses_the_adif_codes() {
        assert_eq!(continent("oc").unwrap(), "OC");
        assert!(continent("OA").is_err());
    }

    #[test]
    fn long_text_allows_line_breaks_but_not_other_controls() {
        assert!(long_text("line one\r\nline two").is_ok());
        assert!(long_text("bell\u{7}").is_err());
        assert!(long_text(&"x".repeat(4001)).is_err());
        assert!(text("line one\nline two").is_err());
    }

    #[test]
    fn adif_field_names_are_checked() {
        assert!(adif_field_name("APP_LOTW_RXQSL").is_ok());
        assert!(adif_field_name("lower").is_err());
        assert!(adif_field_name("").is_err());
    }

    #[test]
    fn timestamps_need_the_database_form() {
        assert!(timestamp("2026-01-31T12:34:56.789Z").is_ok());
        assert!(timestamp("2026-01-31 12:34:56").is_err());
        assert!(timestamp("2026-02-30T12:34:56.789Z").is_err());
    }

    #[test]
    fn numbers_are_range_checked() {
        assert!(freq_mhz(14.074).is_ok());
        assert!(freq_mhz(0.0).is_err());
        assert!(freq_mhz(f64::NAN).is_err());
        assert!(power_watts(0.0).is_ok());
        assert!(power_watts(-1.0).is_err());
        assert!(dxcc(291).is_ok());
        assert!(dxcc(1000).is_err());
    }

    #[test]
    fn strict_checker_errors_and_lenient_checker_warns() {
        let mut strict = Checker::new(Strictness::Strict);
        let mut grid_value = Some("nonsense".to_owned());
        strict.opt_str("grid", &mut grid_value, grid);
        assert!(strict.finish().is_err());

        let mut lenient = Checker::new(Strictness::Lenient);
        let mut grid_value = Some("nonsense".to_owned());
        lenient.opt_str("grid", &mut grid_value, grid);
        assert_eq!(grid_value, None);
        assert_eq!(lenient.finish().unwrap().len(), 1);
    }

    #[test]
    fn required_fields_error_even_when_lenient() {
        let mut c = Checker::new(Strictness::Lenient);
        let mut call = None;
        c.required_str("callsign", &mut call, callsign);
        assert!(c.finish().is_err());
    }
}
