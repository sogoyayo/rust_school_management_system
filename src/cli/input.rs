//! Validated, EOF-safe terminal input.
//!
//! Everything the user types enters the program through this module. It is
//! generic over [`BufRead`]/[`Write`] rather than hardwired to `io::stdin()`,
//! which is what lets the tests at the bottom drive it with an in-memory
//! `Cursor` and assert on the behaviour that would otherwise hang a terminal.
//!
//! Two structural guards live here:
//!
//! * `read_line` returning `Ok(0)` means EOF. Treating that as "empty input"
//!   is the classic way a prompt loop spins forever; here it becomes
//!   [`AppError::InputClosed`] and unwinds cleanly.
//! * Every loop is bounded by [`MAX_ATTEMPTS`]. If a validator is ever written
//!   so that nothing can satisfy it, the program reports that instead of
//!   hanging.

use std::fmt::Display;
use std::io::{BufRead, Write};
use std::str::FromStr;

use crate::errors::AppError;

/// Ceiling on re-prompts for a single field. Generous for a human, fatal for
/// an infinite loop.
pub const MAX_ATTEMPTS: usize = 100;

/// Reads one line into `buf`, replacing its contents.
///
/// Returns [`AppError::InputClosed`] at EOF *and* on a read error — from the
/// caller's point of view there is no meaningful difference, and both must end
/// the loop rather than continue it.
fn read_into<R: BufRead>(reader: &mut R, buf: &mut String) -> Result<(), AppError> {
    buf.clear();
    match reader.read_line(buf) {
        Ok(0) => Err(AppError::InputClosed),
        Ok(_) => Ok(()),
        Err(_) => Err(AppError::InputClosed),
    }
}

/// A failed write means the terminal is gone; there is nowhere left to report.
fn emit<W: Write>(writer: &mut W, args: std::fmt::Arguments<'_>) -> Result<(), AppError> {
    writer.write_fmt(args).map_err(|_| AppError::InputClosed)
}

fn flush<W: Write>(writer: &mut W) -> Result<(), AppError> {
    writer.flush().map_err(|_| AppError::InputClosed)
}

/// Prompts until the input parses as `T` *and* satisfies `validate`.
///
/// The scratch buffer is allocated once and reused across retries.
pub fn prompt_parse<T, R, W>(
    reader: &mut R,
    writer: &mut W,
    label: &str,
    validate: impl Fn(&T) -> Result<(), String>,
) -> Result<T, AppError>
where
    T: FromStr,
    T::Err: Display,
    R: BufRead,
    W: Write,
{
    let mut buf = String::new();

    for _ in 0..MAX_ATTEMPTS {
        emit(writer, format_args!("{label:<20}> "))?;
        flush(writer)?;
        read_into(reader, &mut buf)?;

        let raw = buf.trim();
        if raw.is_empty() {
            emit(writer, format_args!("  ! this field is required\n"))?;
            continue;
        }

        let parsed = match raw.parse::<T>() {
            Ok(v) => v,
            Err(e) => {
                emit(writer, format_args!("  ! {e}\n"))?;
                continue;
            }
        };

        match validate(&parsed) {
            Ok(()) => return Ok(parsed),
            Err(msg) => emit(writer, format_args!("  ! {msg}\n"))?,
        }
    }

    Err(AppError::TooManyRetries {
        label: label.to_string(),
        limit: MAX_ATTEMPTS,
    })
}

/// Prompts for free text subject to a validator.
pub fn prompt_text<R, W>(
    reader: &mut R,
    writer: &mut W,
    label: &str,
    validate: impl Fn(&str) -> Result<(), String>,
) -> Result<String, AppError>
where
    R: BufRead,
    W: Write,
{
    prompt_parse::<String, _, _>(reader, writer, label, |s| validate(s))
}

/// Prompts for free text, allowing an empty response (returned as `None`).
///
/// Used where blank genuinely means something — "press enter to skip".
pub fn prompt_optional<R, W>(
    reader: &mut R,
    writer: &mut W,
    label: &str,
) -> Result<Option<String>, AppError>
where
    R: BufRead,
    W: Write,
{
    let mut buf = String::new();
    emit(writer, format_args!("{label:<20}> "))?;
    flush(writer)?;
    read_into(reader, &mut buf)?;
    let raw = buf.trim();
    Ok(if raw.is_empty() {
        None
    } else {
        Some(raw.to_string())
    })
}

/// Prompts for a menu selection in `0..=max`, where 0 conventionally means
/// "back" or "exit". Bounds are checked here so no caller ever indexes a slice
/// with an unchecked number.
pub fn prompt_choice<R, W>(
    reader: &mut R,
    writer: &mut W,
    label: &str,
    max: usize,
) -> Result<usize, AppError>
where
    R: BufRead,
    W: Write,
{
    prompt_parse::<usize, _, _>(reader, writer, label, |n| {
        if *n <= max {
            Ok(())
        } else {
            Err(format!("choose a number between 0 and {max}"))
        }
    })
}

/// Yes/no prompt. Accepts `y`, `yes`, `n`, `no` in any case.
pub fn confirm<R, W>(reader: &mut R, writer: &mut W, label: &str) -> Result<bool, AppError>
where
    R: BufRead,
    W: Write,
{
    let answer = prompt_text(reader, writer, label, |s| {
        match s.to_ascii_lowercase().as_str() {
            "y" | "yes" | "n" | "no" => Ok(()),
            _ => Err("please answer y or n".to_string()),
        }
    })?;
    Ok(matches!(answer.to_ascii_lowercase().as_str(), "y" | "yes"))
}

/// Field-shape rules live in the domain so services enforce the same
/// definitions; re-exported here because every prompt reaches for them.
pub use crate::domain::validation as validate;

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    /// Builds a reader over canned input and a buffer to capture output.
    fn io(input: &str) -> (Cursor<Vec<u8>>, Vec<u8>) {
        (Cursor::new(input.as_bytes().to_vec()), Vec::new())
    }

    fn shown(out: &[u8]) -> String {
        String::from_utf8(out.to_vec()).expect("output is utf-8")
    }

    // ---- EOF handling: the case that would otherwise hang ----

    #[test]
    fn eof_returns_input_closed_rather_than_looping() {
        let (mut r, mut w) = io(""); // immediately at EOF
        let got = prompt_parse::<u8, _, _>(&mut r, &mut w, "n", |_| Ok(()));
        assert_eq!(got, Err(AppError::InputClosed));
    }

    #[test]
    fn eof_after_some_bad_input_still_terminates() {
        // Two rejected lines, then the stream ends. Must not spin.
        let (mut r, mut w) = io("nope\nalso nope\n");
        let got = prompt_parse::<u8, _, _>(&mut r, &mut w, "n", |_| Ok(()));
        assert_eq!(got, Err(AppError::InputClosed));
        // It really did re-prompt before giving up.
        assert_eq!(shown(&w).matches("n                   > ").count(), 3);
    }

    #[test]
    fn eof_terminates_every_prompt_helper() {
        let (mut r, mut w) = io("");
        assert_eq!(
            prompt_text(&mut r, &mut w, "x", |_| Ok(())),
            Err(AppError::InputClosed)
        );

        let (mut r, mut w) = io("");
        assert_eq!(
            prompt_optional(&mut r, &mut w, "x"),
            Err(AppError::InputClosed)
        );

        let (mut r, mut w) = io("");
        assert_eq!(
            prompt_choice(&mut r, &mut w, "x", 3),
            Err(AppError::InputClosed)
        );

        let (mut r, mut w) = io("");
        assert_eq!(confirm(&mut r, &mut w, "x"), Err(AppError::InputClosed));
    }

    /// A validator nothing can satisfy must surface as an error, not a hang.
    /// The bound is what makes this test finish at all.
    #[test]
    fn an_unsatisfiable_validator_gives_up_instead_of_hanging() {
        let endless = "1\n".repeat(MAX_ATTEMPTS + 10);
        let (mut r, mut w) = io(&endless);
        let got = prompt_parse::<u8, _, _>(&mut r, &mut w, "n", |_| Err("never".into()));
        assert_eq!(
            got,
            Err(AppError::TooManyRetries {
                label: "n".into(),
                limit: MAX_ATTEMPTS
            })
        );
    }

    // ---- re-prompting ----

    #[test]
    fn reprompts_on_unparseable_input_then_accepts() {
        let (mut r, mut w) = io("abc\n7\n");
        assert_eq!(
            prompt_parse::<u8, _, _>(&mut r, &mut w, "n", |_| Ok(())),
            Ok(7)
        );
        assert!(
            shown(&w).contains("  ! "),
            "should have shown an error line"
        );
    }

    #[test]
    fn reprompts_on_failed_validation_then_accepts() {
        let (mut r, mut w) = io("3\n9\n");
        let got = prompt_parse::<u8, _, _>(&mut r, &mut w, "n", |n| {
            if *n > 5 {
                Ok(())
            } else {
                Err("too small".into())
            }
        });
        assert_eq!(got, Ok(9));
        assert!(shown(&w).contains("too small"));
    }

    #[test]
    fn blank_line_is_rejected_and_reprompted() {
        let (mut r, mut w) = io("\n   \n\t\nAda Obi\n");
        let got = prompt_text(&mut r, &mut w, "name", validate::person_name);
        assert_eq!(got.as_deref(), Ok("Ada Obi"));
        assert_eq!(shown(&w).matches("this field is required").count(), 3);
    }

    #[test]
    fn surrounding_whitespace_is_trimmed() {
        let (mut r, mut w) = io("   Ada Obi  \r\n");
        assert_eq!(
            prompt_text(&mut r, &mut w, "name", validate::person_name).as_deref(),
            Ok("Ada Obi")
        );
    }

    // ---- menu bounds ----

    #[test]
    fn menu_choice_accepts_zero_and_max() {
        let (mut r, mut w) = io("0\n");
        assert_eq!(prompt_choice(&mut r, &mut w, "pick", 4), Ok(0));

        let (mut r, mut w) = io("4\n");
        assert_eq!(prompt_choice(&mut r, &mut w, "pick", 4), Ok(4));
    }

    #[test]
    fn menu_choice_rejects_out_of_range_and_non_numeric() {
        // over the top, negative, non-numeric, float — then a good one.
        let (mut r, mut w) = io("5\n-1\nx\n2.5\n3\n");
        assert_eq!(prompt_choice(&mut r, &mut w, "pick", 4), Ok(3));
        assert_eq!(shown(&w).matches("  ! ").count(), 4);
    }

    #[test]
    fn menu_choice_with_max_zero_only_accepts_zero() {
        let (mut r, mut w) = io("1\n0\n");
        assert_eq!(prompt_choice(&mut r, &mut w, "pick", 0), Ok(0));
    }

    // ---- optional + confirm ----

    #[test]
    fn optional_maps_blank_to_none() {
        let (mut r, mut w) = io("\n");
        assert_eq!(prompt_optional(&mut r, &mut w, "x"), Ok(None));

        let (mut r, mut w) = io("  r \n");
        assert_eq!(prompt_optional(&mut r, &mut w, "x"), Ok(Some("r".into())));
    }

    #[test]
    fn confirm_accepts_both_spellings_in_any_case() {
        for (input, expected) in [
            ("y\n", true),
            ("YES\n", true),
            ("n\n", false),
            ("No\n", false),
        ] {
            let (mut r, mut w) = io(input);
            assert_eq!(
                confirm(&mut r, &mut w, "ok?"),
                Ok(expected),
                "input {input:?}"
            );
        }
    }

    #[test]
    fn confirm_reprompts_on_anything_else() {
        let (mut r, mut w) = io("maybe\nyep\ny\n");
        assert_eq!(confirm(&mut r, &mut w, "ok?"), Ok(true));
        assert_eq!(shown(&w).matches("please answer y or n").count(), 2);
    }

    /// A reader that fails rather than reaching EOF — a closed pty, say.
    struct BrokenReader;

    impl std::io::Read for BrokenReader {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("terminal went away"))
        }
    }

    impl BufRead for BrokenReader {
        fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
            Err(std::io::Error::other("terminal went away"))
        }
        fn consume(&mut self, _: usize) {}
    }

    /// A read *error* must end the loop exactly as EOF does. Treating it as
    /// "no input this time" would be the same hang by a different route.
    #[test]
    fn a_read_error_terminates_like_eof() {
        let mut r = BrokenReader;
        let mut w = Vec::new();
        assert_eq!(
            prompt_parse::<u8, _, _>(&mut r, &mut w, "n", |_| Ok(())),
            Err(AppError::InputClosed)
        );

        let mut r = BrokenReader;
        let mut w = Vec::new();
        assert_eq!(
            prompt_optional(&mut r, &mut w, "x"),
            Err(AppError::InputClosed)
        );
    }

    #[test]
    fn prompt_label_is_rendered_before_the_caret() {
        let (mut r, mut w) = io("5\n");
        let _ = prompt_choice(&mut r, &mut w, "pick one", 9);
        assert!(shown(&w).starts_with("pick one"));
        assert!(shown(&w).contains("> "));
    }
}
