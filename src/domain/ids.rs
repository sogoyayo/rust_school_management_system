//! Typed identifiers.
//!
//! Every ID is a distinct type, so passing a `StudentId` where a `TeacherId`
//! is expected is a compile error rather than a runtime mystery. In a system
//! whose central rule is "this teacher may not touch that course", having the
//! compiler police the difference is worth the small ceremony.
//!
//! The counter-based IDs store a number, not a `String` — `TCH-001` is rendered
//! on demand. Hashing a `u32` beats hashing a heap string, and these types are
//! `HashMap` keys on nearly every lookup in the program.

use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdParseError {
    Empty,
    MissingPrefix { expected: &'static str },
    NotANumber,
    OutOfRange { expected: &'static str },
    BadCourseCode(String),
}

impl fmt::Display for IdParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "an ID is required"),
            Self::MissingPrefix { expected } => {
                write!(f, "expected an ID starting with {expected}-")
            }
            Self::NotANumber => write!(f, "the part after the dash must be digits"),
            Self::OutOfRange { expected } => write!(f, "that {expected} number is too large"),
            Self::BadCourseCode(s) => write!(
                f,
                "\"{s}\" is not a valid course code (2-12 letters or digits)"
            ),
        }
    }
}

impl std::error::Error for IdParseError {}

/// Split `PREFIX-1234` and return the numeric part.
fn parse_prefixed(s: &str, prefix: &'static str) -> Result<u64, IdParseError> {
    let s = s.trim();
    if s.is_empty() {
        return Err(IdParseError::Empty);
    }
    let (head, tail) = s
        .split_once('-')
        .ok_or(IdParseError::MissingPrefix { expected: prefix })?;
    if !head.eq_ignore_ascii_case(prefix) {
        return Err(IdParseError::MissingPrefix { expected: prefix });
    }
    if tail.is_empty() || !tail.bytes().all(|b| b.is_ascii_digit()) {
        return Err(IdParseError::NotANumber);
    }
    tail.parse::<u64>()
        .map_err(|_| IdParseError::OutOfRange { expected: prefix })
}

/// Declares a `PREFIX-0001` style identifier backed by an integer.
macro_rules! numeric_id {
    ($(#[$doc:meta])* $name:ident, $prefix:literal, $width:expr, $inner:ty) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name($inner);

        impl $name {
            pub const PREFIX: &'static str = $prefix;

            pub const fn from_number(n: $inner) -> Self {
                Self(n)
            }

            pub const fn number(self) -> $inner {
                self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                // Rendered first, then handed to `pad`, so that a width in the
                // caller's format string ("{:<9}") is honoured. Writing
                // straight to the formatter would silently drop it and leave
                // every table column ragged.
                f.pad(&format!("{}-{:0width$}", $prefix, self.0, width = $width))
            }
        }

        impl FromStr for $name {
            type Err = IdParseError;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                let n = parse_prefixed(s, $prefix)?;
                <$inner>::try_from(n)
                    .map(Self)
                    .map_err(|_| IdParseError::OutOfRange { expected: $prefix })
            }
        }
    };
}

numeric_id! {
    /// Identifies a tenant. Generated pseudo-randomly, shared with staff and
    /// students so they can join the right school.
    SchoolCode, "WEB3", 4, u16
}

numeric_id! {
    /// The one owner of a school.
    ManagerId, "MGR", 3, u32
}

numeric_id! {
    /// Unique across all schools, so a login resolves its tenant in one lookup.
    TeacherId, "TCH", 3, u32
}

numeric_id! {
    /// Unique across all schools, so a login resolves its tenant in one lookup.
    StudentId, "STU", 3, u32
}

/// A course's short code, e.g. `RUST`. Scoped to its school: `RUST` at one
/// school is a different course from `RUST` at another.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CourseCode(String);

impl CourseCode {
    pub const MIN_LEN: usize = 2;
    pub const MAX_LEN: usize = 12;

    /// Normalises to uppercase. Rejects anything that is not 2-12 ASCII
    /// alphanumerics, so a course code can never contain a separator that
    /// would make rendered output ambiguous.
    pub fn new(raw: &str) -> Result<Self, IdParseError> {
        let trimmed = raw.trim();
        let ok = (Self::MIN_LEN..=Self::MAX_LEN).contains(&trimmed.chars().count())
            && trimmed.chars().all(|c| c.is_ascii_alphanumeric());
        if ok {
            Ok(Self(trimmed.to_ascii_uppercase()))
        } else {
            Err(IdParseError::BadCourseCode(trimmed.to_string()))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for CourseCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(&self.0)
    }
}

impl FromStr for CourseCode {
    type Err = IdParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_with_zero_padding() {
        assert_eq!(TeacherId::from_number(1).to_string(), "TCH-001");
        assert_eq!(StudentId::from_number(42).to_string(), "STU-042");
        assert_eq!(ManagerId::from_number(7).to_string(), "MGR-007");
        assert_eq!(SchoolCode::from_number(7314).to_string(), "WEB3-7314");
    }

    #[test]
    fn numbers_wider_than_the_pad_still_render() {
        assert_eq!(TeacherId::from_number(1234).to_string(), "TCH-1234");
    }

    /// Every listing in the program lays out columns with `{:<width}`. A
    /// `Display` that writes straight to the formatter ignores that width and
    /// leaves the tables ragged, so these types must go through `pad`.
    #[test]
    fn ids_honour_a_width_in_the_caller_s_format_string() {
        assert_eq!(
            format!("[{:<10}]", TeacherId::from_number(1)),
            "[TCH-001   ]"
        );
        assert_eq!(
            format!("[{:>10}]", StudentId::from_number(1)),
            "[   STU-001]"
        );
        assert_eq!(
            format!("[{:<10}]", SchoolCode::from_number(3069)),
            "[WEB3-3069 ]"
        );
        assert_eq!(
            format!("[{:<9}]", CourseCode::new("RUST").unwrap()),
            "[RUST     ]"
        );
        assert_eq!(
            format!("[{:<9}]", CourseCode::new("SOLIDITY").unwrap()),
            "[SOLIDITY ]"
        );
        // A value wider than the field is never truncated.
        assert_eq!(
            format!("[{:<4}]", CourseCode::new("SOLIDITY").unwrap()),
            "[SOLIDITY]"
        );
    }

    #[test]
    fn round_trips_through_display_and_from_str() {
        for n in [0, 1, 9, 10, 999, 1000, 65_535] {
            let id = StudentId::from_number(n);
            assert_eq!(id.to_string().parse::<StudentId>(), Ok(id));
        }
    }

    #[test]
    fn parsing_is_case_insensitive_and_trims() {
        assert_eq!(
            "  tch-005 ".parse::<TeacherId>(),
            Ok(TeacherId::from_number(5))
        );
    }

    #[test]
    fn rejects_the_wrong_prefix() {
        // The whole point of the newtypes: a student ID is not a teacher ID.
        assert_eq!(
            "STU-001".parse::<TeacherId>(),
            Err(IdParseError::MissingPrefix { expected: "TCH" })
        );
    }

    #[test]
    fn rejects_malformed_ids() {
        assert_eq!("".parse::<TeacherId>(), Err(IdParseError::Empty));
        assert_eq!("   ".parse::<TeacherId>(), Err(IdParseError::Empty));
        assert_eq!(
            "TCH001".parse::<TeacherId>(),
            Err(IdParseError::MissingPrefix { expected: "TCH" })
        );
        assert_eq!("TCH-".parse::<TeacherId>(), Err(IdParseError::NotANumber));
        assert_eq!(
            "TCH-abc".parse::<TeacherId>(),
            Err(IdParseError::NotANumber)
        );
        assert_eq!("TCH-1a".parse::<TeacherId>(), Err(IdParseError::NotANumber));
        assert_eq!("TCH--1".parse::<TeacherId>(), Err(IdParseError::NotANumber));
    }

    #[test]
    fn rejects_numbers_too_large_for_the_backing_type() {
        // SchoolCode is a u16; 70000 does not fit.
        assert_eq!(
            "WEB3-70000".parse::<SchoolCode>(),
            Err(IdParseError::OutOfRange { expected: "WEB3" })
        );
        // And a value too large for u64 itself.
        assert_eq!(
            "TCH-99999999999999999999999".parse::<TeacherId>(),
            Err(IdParseError::OutOfRange { expected: "TCH" })
        );
    }

    #[test]
    fn course_codes_normalise_to_uppercase() {
        assert_eq!(CourseCode::new(" rust ").unwrap().as_str(), "RUST");
        assert_eq!(
            "solidity".parse::<CourseCode>().unwrap().to_string(),
            "SOLIDITY"
        );
    }

    #[test]
    fn course_codes_enforce_length_and_charset() {
        assert!(CourseCode::new("R").is_err());
        assert!(CourseCode::new("").is_err());
        assert!(CourseCode::new("THIRTEENCHARS").is_err()); // 13
        assert!(CourseCode::new("WEB 3").is_err());
        assert!(CourseCode::new("RUST-101").is_err());
        assert!(CourseCode::new("RU").is_ok()); // exactly MIN_LEN
        assert!(CourseCode::new("TWELVECHARSX").is_ok()); // exactly MAX_LEN
        assert!(CourseCode::new("WEB2").is_ok());
    }

    #[test]
    fn id_parse_errors_are_human_readable() {
        assert!(
            IdParseError::MissingPrefix { expected: "TCH" }
                .to_string()
                .contains("TCH-")
        );
        assert!(IdParseError::Empty.to_string().contains("required"));
        assert!(IdParseError::NotANumber.to_string().contains("digits"));
        assert!(
            IdParseError::OutOfRange { expected: "TCH" }
                .to_string()
                .contains("too large")
        );
        assert!(
            IdParseError::BadCourseCode("x".into())
                .to_string()
                .contains("course code")
        );
    }
}
