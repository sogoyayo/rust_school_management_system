//! Questions and answers.
//!
//! `QuestionKind` is the reason this project uses an enum rather than three
//! parallel structs with nullable fields: a question is *exactly one* of three
//! shapes, each carrying different data, and the compiler forces every scoring
//! site to handle all three.
//!
//! Text is [`Cow<'static, str>`] so the 50 seeded questions can borrow straight
//! from the binary — creating a school copies pointers, not prose — while
//! manager-authored questions own their `String`. One type, no duplication.

use std::borrow::Cow;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuestionKind {
    MultipleChoice {
        options: Vec<Cow<'static, str>>,
        correct: usize,
    },
    TrueFalse {
        correct: bool,
    },
    /// Free text, compared against any of several accepted spellings.
    FillInGap {
        accepted: Vec<Cow<'static, str>>,
    },
}

impl QuestionKind {
    /// Short label for the UI, e.g. `[multiple choice]`.
    pub fn label(&self) -> &'static str {
        match self {
            Self::MultipleChoice { .. } => "multiple choice",
            Self::TrueFalse { .. } => "true / false",
            Self::FillInGap { .. } => "fill in the gap",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub prompt: Cow<'static, str>,
    pub kind: QuestionKind,
}

/// What a student submitted for one question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// Zero-based index into the question's options.
    Choice(usize),
    Bool(bool),
    Text(String),
}

/// Levels the playing field between what a student typed and what was expected:
/// trims, lowercases, collapses runs of whitespace, and drops trailing
/// sentence punctuation. `" Smart  Contract. "` and `"smart contract"` are the
/// same answer, because marking someone wrong over a stray full stop is a bug,
/// not rigour.
pub fn normalise(raw: &str) -> String {
    let lowered = raw.trim().to_lowercase();
    let trimmed = lowered
        .trim_end_matches(['.', ',', '!', '?', ';', ':'])
        .trim();
    trimmed.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Question {
    pub fn new(prompt: impl Into<Cow<'static, str>>, kind: QuestionKind) -> Self {
        Self {
            prompt: prompt.into(),
            kind,
        }
    }

    /// Marks one answer.
    ///
    /// A shape mismatch — a `Bool` answer to a multiple-choice question — is
    /// simply wrong rather than an error. The CLI can only produce matching
    /// shapes, so this arm exists to keep the function total.
    pub fn is_correct(&self, answer: &Answer) -> bool {
        match (&self.kind, answer) {
            (QuestionKind::MultipleChoice { correct, .. }, Answer::Choice(picked)) => {
                picked == correct
            }
            (QuestionKind::TrueFalse { correct }, Answer::Bool(picked)) => picked == correct,
            (QuestionKind::FillInGap { accepted }, Answer::Text(typed)) => {
                let typed = normalise(typed);
                !typed.is_empty() && accepted.iter().any(|a| normalise(a) == typed)
            }
            _ => false,
        }
    }

    /// Renders the expected answer for a results screen.
    pub fn expected_answer(&self) -> String {
        match &self.kind {
            QuestionKind::MultipleChoice { options, correct } => options
                .get(*correct)
                .map(|o| o.to_string())
                .unwrap_or_else(|| "(none)".to_string()),
            QuestionKind::TrueFalse { correct } => correct.to_string(),
            QuestionKind::FillInGap { accepted } => accepted
                .first()
                .map(|a| a.to_string())
                .unwrap_or_else(|| "(none)".to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mcq() -> Question {
        Question::new(
            "Which keyword makes a binding mutable?",
            QuestionKind::MultipleChoice {
                options: vec!["let".into(), "mut".into(), "var".into(), "const".into()],
                correct: 1,
            },
        )
    }

    fn tf() -> Question {
        Question::new(
            "Rust has a garbage collector.",
            QuestionKind::TrueFalse { correct: false },
        )
    }

    fn gap() -> Question {
        Question::new(
            "A program that runs on a blockchain is a smart ___",
            QuestionKind::FillInGap {
                accepted: vec!["contract".into(), "smart contract".into()],
            },
        )
    }

    #[test]
    fn multiple_choice_marks_the_right_index() {
        assert!(mcq().is_correct(&Answer::Choice(1)));
        assert!(!mcq().is_correct(&Answer::Choice(0)));
    }

    #[test]
    fn multiple_choice_index_beyond_the_options_is_wrong_not_a_panic() {
        assert!(!mcq().is_correct(&Answer::Choice(99)));
    }

    #[test]
    fn true_false_marks_both_directions() {
        assert!(tf().is_correct(&Answer::Bool(false)));
        assert!(!tf().is_correct(&Answer::Bool(true)));

        let yes = Question::new(
            "Rust is statically typed.",
            QuestionKind::TrueFalse { correct: true },
        );
        assert!(yes.is_correct(&Answer::Bool(true)));
        assert!(!yes.is_correct(&Answer::Bool(false)));
    }

    #[test]
    fn gap_accepts_any_listed_spelling() {
        assert!(gap().is_correct(&Answer::Text("contract".into())));
        assert!(gap().is_correct(&Answer::Text("smart contract".into())));
    }

    #[test]
    fn gap_ignores_case_whitespace_and_trailing_punctuation() {
        for typed in [
            "Contract",
            "  CONTRACT  ",
            "contract.",
            "contract!",
            "Smart   Contract",
        ] {
            assert!(
                gap().is_correct(&Answer::Text(typed.into())),
                "rejected {typed:?}"
            );
        }
    }

    #[test]
    fn gap_rejects_a_genuinely_wrong_answer() {
        assert!(!gap().is_correct(&Answer::Text("token".into())));
    }

    #[test]
    fn gap_rejects_blank_and_punctuation_only_answers() {
        assert!(!gap().is_correct(&Answer::Text("".into())));
        assert!(!gap().is_correct(&Answer::Text("   ".into())));
        assert!(!gap().is_correct(&Answer::Text("...".into())));
    }

    #[test]
    fn mismatched_answer_shape_is_wrong_rather_than_an_error() {
        assert!(!mcq().is_correct(&Answer::Bool(true)));
        assert!(!mcq().is_correct(&Answer::Text("mut".into())));
        assert!(!tf().is_correct(&Answer::Choice(0)));
        assert!(!tf().is_correct(&Answer::Text("false".into())));
        assert!(!gap().is_correct(&Answer::Choice(0)));
        assert!(!gap().is_correct(&Answer::Bool(true)));
    }

    #[test]
    fn normalise_collapses_everything_it_promises() {
        assert_eq!(normalise("  Smart   Contract.  "), "smart contract");
        assert_eq!(normalise("REST"), "rest");
        assert_eq!(normalise("a\tb\nc"), "a b c");
        assert_eq!(normalise("..."), "");
        assert_eq!(normalise(""), "");
    }

    #[test]
    fn expected_answer_renders_per_kind() {
        assert_eq!(mcq().expected_answer(), "mut");
        assert_eq!(tf().expected_answer(), "false");
        assert_eq!(gap().expected_answer(), "contract");
    }

    #[test]
    fn expected_answer_survives_a_malformed_question() {
        let broken = Question::new(
            "?",
            QuestionKind::MultipleChoice {
                options: vec!["a".into()],
                correct: 9,
            },
        );
        assert_eq!(broken.expected_answer(), "(none)");

        let empty_gap = Question::new("?", QuestionKind::FillInGap { accepted: vec![] });
        assert_eq!(empty_gap.expected_answer(), "(none)");
        assert!(!empty_gap.is_correct(&Answer::Text("anything".into())));
    }

    #[test]
    fn kind_labels_are_stable() {
        assert_eq!(mcq().kind.label(), "multiple choice");
        assert_eq!(tf().kind.label(), "true / false");
        assert_eq!(gap().kind.label(), "fill in the gap");
    }

    #[test]
    fn seeded_text_borrows_instead_of_allocating() {
        let q = Question::new("static prompt", QuestionKind::TrueFalse { correct: true });
        assert!(matches!(q.prompt, Cow::Borrowed(_)));

        let owned = Question::new(
            String::from("typed by a manager"),
            QuestionKind::TrueFalse { correct: true },
        );
        assert!(matches!(owned.prompt, Cow::Owned(_)));
    }
}
