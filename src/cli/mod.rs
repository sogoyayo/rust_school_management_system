//! The only layer that knows a terminal exists.
//!
//! [`Term`] bundles the reader and writer so portals take one handle instead of
//! two type parameters everywhere. It stays generic over [`BufRead`]/[`Write`],
//! which is what lets the whole interactive surface be driven from a string in
//! a test.

pub mod input;
pub mod portals;
pub mod render;

use std::fmt::Display;
use std::io::{BufRead, Write};
use std::str::FromStr;

use crate::errors::AppError;

pub struct Term<R, W> {
    reader: R,
    writer: W,
}

impl<R: BufRead, W: Write> Term<R, W> {
    pub fn new(reader: R, writer: W) -> Self {
        Self { reader, writer }
    }

    pub fn say(&mut self, args: std::fmt::Arguments<'_>) -> Result<(), AppError> {
        self.writer
            .write_fmt(args)
            .map_err(|_| AppError::InputClosed)?;
        self.writer.flush().map_err(|_| AppError::InputClosed)
    }

    pub fn ask<T>(
        &mut self,
        label: &str,
        validate: impl Fn(&T) -> Result<(), String>,
    ) -> Result<T, AppError>
    where
        T: FromStr,
        T::Err: Display,
    {
        input::prompt_parse(&mut self.reader, &mut self.writer, label, validate)
    }

    pub fn ask_text(
        &mut self,
        label: &str,
        validate: impl Fn(&str) -> Result<(), String>,
    ) -> Result<String, AppError> {
        input::prompt_text(&mut self.reader, &mut self.writer, label, validate)
    }

    pub fn ask_optional(&mut self, label: &str) -> Result<Option<String>, AppError> {
        input::prompt_optional(&mut self.reader, &mut self.writer, label)
    }

    pub fn ask_choice(&mut self, label: &str, max: usize) -> Result<usize, AppError> {
        input::prompt_choice(&mut self.reader, &mut self.writer, label, max)
    }

    pub fn ask_confirm(&mut self, label: &str) -> Result<bool, AppError> {
        input::confirm(&mut self.reader, &mut self.writer, label)
    }

    /// Prints a numbered list and returns the chosen item, or `None` for the
    /// always-present cancel option.
    ///
    /// Every list in the program goes through here, so indices are bounds
    /// checked in exactly one place and no caller ever slices a `Vec` with a
    /// number a human typed.
    pub fn pick<T: Clone>(
        &mut self,
        title: &str,
        items: &[(String, T)],
    ) -> Result<Option<T>, AppError> {
        if items.is_empty() {
            self.say(format_args!("  (nothing to choose from)\n"))?;
            return Ok(None);
        }
        self.say(format_args!("\n{title}\n"))?;
        for (i, (label, _)) in items.iter().enumerate() {
            self.say(format_args!("  {}) {}\n", i + 1, label))?;
        }
        self.say(format_args!("  0) cancel\n"))?;

        let choice = self.ask_choice("select", items.len())?;
        Ok(match choice {
            0 => None,
            n => items.get(n - 1).map(|(_, v)| v.clone()),
        })
    }

    /// Shows a service refusal and carries on.
    ///
    /// Input failures are re-raised instead: if the terminal has gone away
    /// there is no point printing to it, and a bounded-retry failure means a
    /// bug worth surfacing rather than swallowing.
    pub fn report<T>(&mut self, result: Result<T, AppError>) -> Result<Option<T>, AppError> {
        match result {
            Ok(v) => Ok(Some(v)),
            Err(e) if matches!(e, AppError::InputClosed | AppError::TooManyRetries { .. }) => {
                Err(e)
            }
            Err(e) => {
                self.say(format_args!("  x {e}\n"))?;
                Ok(None)
            }
        }
    }
}

/// `say!(term, "score {score}\n")` — `write!` for a [`Term`].
macro_rules! say {
    ($term:expr, $($arg:tt)*) => {
        $term.say(format_args!($($arg)*))
    };
}
pub(crate) use say;

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn term(input: &str) -> Term<Cursor<Vec<u8>>, Vec<u8>> {
        Term::new(Cursor::new(input.as_bytes().to_vec()), Vec::new())
    }

    fn shown(t: &Term<Cursor<Vec<u8>>, Vec<u8>>) -> String {
        String::from_utf8(t.writer.clone()).expect("utf-8")
    }

    #[test]
    fn pick_returns_the_selected_item() {
        let mut t = term("2\n");
        let items = vec![("Rust".to_string(), 10), ("Solidity".to_string(), 20)];
        assert_eq!(t.pick("Courses", &items), Ok(Some(20)));

        let out = shown(&t);
        assert!(out.contains("1) Rust"), "{out}");
        assert!(out.contains("2) Solidity"), "{out}");
        assert!(out.contains("0) cancel"), "{out}");
    }

    #[test]
    fn pick_treats_zero_as_cancel() {
        let mut t = term("0\n");
        let items = vec![("Rust".to_string(), 10)];
        assert_eq!(t.pick("Courses", &items), Ok(None));
    }

    #[test]
    fn pick_reprompts_past_an_out_of_range_number() {
        let mut t = term("9\n1\n");
        let items = vec![("Rust".to_string(), 10)];
        assert_eq!(t.pick("Courses", &items), Ok(Some(10)));
        assert!(shown(&t).contains("between 0 and 1"));
    }

    #[test]
    fn pick_on_an_empty_list_says_so_without_prompting() {
        let mut t = term("");
        let items: Vec<(String, u8)> = Vec::new();
        assert_eq!(t.pick("Courses", &items), Ok(None), "must not read at EOF");
        assert!(shown(&t).contains("nothing to choose from"));
    }

    #[test]
    fn report_prints_a_refusal_and_continues() {
        let mut t = term("");
        let got: Result<Option<u8>, AppError> = t.report(Err(AppError::BelowPassMark {
            score: 40,
            required: 50,
        }));

        assert_eq!(got, Ok(None));
        let out = shown(&t);
        assert!(out.contains("40") && out.contains("50"), "{out}");
    }

    #[test]
    fn report_passes_a_value_through_untouched() {
        let mut t = term("");
        assert_eq!(t.report(Ok(7)), Ok(Some(7)));
        assert_eq!(shown(&t), "");
    }

    #[test]
    fn report_re_raises_input_failures_instead_of_printing_them() {
        let mut t = term("");
        let got: Result<Option<u8>, AppError> = t.report(Err(AppError::InputClosed));
        assert_eq!(got, Err(AppError::InputClosed));

        let got: Result<Option<u8>, AppError> = t.report(Err(AppError::TooManyRetries {
            label: "x".into(),
            limit: 100,
        }));
        assert!(matches!(got, Err(AppError::TooManyRetries { .. })));
    }

    #[test]
    fn say_writes_formatted_output() {
        let mut t = term("");
        say!(t, "score {}\n", 80).expect("wrote");
        assert_eq!(shown(&t), "score 80\n");
    }

    #[test]
    fn every_prompt_wrapper_reaches_its_input_helper() {
        let mut t = term("42\n");
        assert_eq!(t.ask::<u8>("n", |_| Ok(())), Ok(42));

        let mut t = term("Ada Obi\n");
        assert_eq!(
            t.ask_text("name", crate::domain::validation::person_name)
                .as_deref(),
            Ok("Ada Obi")
        );

        let mut t = term("r\n");
        assert_eq!(t.ask_optional("id"), Ok(Some("r".into())));

        let mut t = term("3\n");
        assert_eq!(t.ask_choice("pick", 5), Ok(3));

        let mut t = term("yes\n");
        assert_eq!(t.ask_confirm("ok?"), Ok(true));
    }

    #[test]
    fn wrappers_apply_their_validators() {
        let mut t = term("A\nAda Obi\n");
        assert_eq!(
            t.ask_text("name", crate::domain::validation::person_name)
                .as_deref(),
            Ok("Ada Obi")
        );
        assert!(shown(&t).contains("2-50 characters"));
    }

    /// A writer that fails. If the terminal has gone, `say` must surface that
    /// rather than pretending the output landed.
    struct BrokenWriter;

    impl Write for BrokenWriter {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("pipe closed"))
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Err(std::io::Error::other("pipe closed"))
        }
    }

    #[test]
    fn a_dead_writer_is_reported_as_input_closed() {
        let mut t = Term::new(Cursor::new(b"1\n".to_vec()), BrokenWriter);
        assert_eq!(say!(t, "anything"), Err(AppError::InputClosed));
        assert_eq!(t.ask_choice("pick", 3), Err(AppError::InputClosed));

        let items = vec![("Rust".to_string(), 1u8)];
        assert_eq!(t.pick("Courses", &items), Err(AppError::InputClosed));
    }

    #[test]
    fn report_on_a_dead_writer_surfaces_the_io_failure() {
        let mut t = Term::new(Cursor::new(Vec::new()), BrokenWriter);
        let got: Result<Option<u8>, AppError> = t.report(Err(AppError::WrongSchoolCode));
        assert_eq!(got, Err(AppError::InputClosed));
    }
}
