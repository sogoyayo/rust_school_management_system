//! The preset course catalogue.
//!
//! Held as `const` data made only of `&'static str` and `&'static [_]`, so the
//! entire question bank lives in the binary's read-only data. Building a school
//! copies pointers into `Cow::Borrowed` — the prose below is never allocated,
//! never duplicated, no matter how many schools exist.

use crate::domain::course::Course;
use crate::domain::ids::CourseCode;
use crate::domain::question::{Question, QuestionKind};

enum SeedKind {
    /// `correct` is a zero-based index into `options`.
    Mc {
        options: &'static [&'static str],
        correct: usize,
    },
    Tf(bool),
    /// First entry is the canonical answer shown on a results screen.
    Gap(&'static [&'static str]),
}

struct SeedQuestion {
    prompt: &'static str,
    kind: SeedKind,
}

struct SeedCourse {
    code: &'static str,
    title: &'static str,
    questions: &'static [SeedQuestion],
}

const RUST: &[SeedQuestion] = &[
    SeedQuestion {
        prompt: "Which keyword makes a binding mutable?",
        kind: SeedKind::Mc {
            options: &["let", "mut", "var", "const"],
            correct: 1,
        },
    },
    SeedQuestion {
        prompt: "A value may have two mutable references alive at the same time.",
        kind: SeedKind::Tf(false),
    },
    SeedQuestion {
        prompt: "Which type owns its heap-allocated text?",
        kind: SeedKind::Mc {
            options: &["&str", "String", "char", "str"],
            correct: 1,
        },
    },
    SeedQuestion {
        prompt: "Rust manages memory with a garbage collector.",
        kind: SeedKind::Tf(false),
    },
    SeedQuestion {
        prompt: "The keyword that attaches methods to a type is ___",
        kind: SeedKind::Gap(&["impl"]),
    },
    SeedQuestion {
        prompt: "Which macro prints a line to standard output?",
        kind: SeedKind::Mc {
            options: &["print!", "println!", "format!", "write!"],
            correct: 1,
        },
    },
    SeedQuestion {
        prompt: "The Option type has exactly two variants, Some and None.",
        kind: SeedKind::Tf(true),
    },
    SeedQuestion {
        prompt: "The Cargo subcommand that runs a project's tests is `cargo ___`",
        kind: SeedKind::Gap(&["test"]),
    },
    SeedQuestion {
        prompt: "What is the default integer type for an unannotated whole number?",
        kind: SeedKind::Mc {
            options: &["i32", "u32", "i64", "usize"],
            correct: 0,
        },
    },
    SeedQuestion {
        prompt: "The enum used for recoverable errors, holding Ok and Err, is ___",
        kind: SeedKind::Gap(&["Result"]),
    },
];

const CATALOGUE: &[SeedCourse] = &[SeedCourse {
    code: "RUST",
    title: "Rust Programming",
    questions: RUST,
}];

fn build_question(seed: &'static SeedQuestion) -> Question {
    let kind = match &seed.kind {
        SeedKind::Mc { options, correct } => QuestionKind::MultipleChoice {
            options: options.iter().map(|o| (*o).into()).collect(),
            correct: *correct,
        },
        SeedKind::Tf(correct) => QuestionKind::TrueFalse { correct: *correct },
        SeedKind::Gap(accepted) => QuestionKind::FillInGap {
            accepted: accepted.iter().map(|a| (*a).into()).collect(),
        },
    };
    Question::new(seed.prompt, kind)
}

/// The five courses every new school starts with.
pub fn catalogue() -> Vec<Course> {
    CATALOGUE
        .iter()
        .filter_map(|c| {
            // A malformed constant would be a compile-time-authored bug, caught
            // by the tests below; skipping keeps this function total.
            let code = CourseCode::new(c.code).ok()?;
            Some(Course::new(
                code,
                c.title,
                c.questions.iter().map(build_question).collect(),
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::course::QUESTIONS_PER_COURSE;
    use crate::domain::question::Answer;
    use std::borrow::Cow;
    use std::collections::HashSet;

    #[test]
    fn seeds_the_courses_in_the_catalogue() {
        let courses = catalogue();
        assert_eq!(courses.len(), 1);
        let codes: Vec<String> = courses.iter().map(|c| c.code.to_string()).collect();
        assert_eq!(codes, vec!["RUST"]);
    }

    #[test]
    fn every_seeded_course_is_open_with_a_full_question_set() {
        for c in catalogue() {
            assert_eq!(
                c.questions.len(),
                QUESTIONS_PER_COURSE,
                "{} is short",
                c.code
            );
            assert!(c.is_open(), "{} should be open", c.code);
        }
    }

    #[test]
    fn course_codes_are_unique() {
        let codes: HashSet<String> = catalogue().iter().map(|c| c.code.to_string()).collect();
        assert_eq!(codes.len(), catalogue().len());
    }

    #[test]
    fn seeded_courses_start_unassigned_with_the_default_scale() {
        for c in catalogue() {
            assert!(c.teacher.is_none(), "{} arrived with a teacher", c.code);
            assert_eq!(c.grading.pass_mark(), 50);
        }
    }

    /// Guards the one authoring mistake the type system cannot catch: a
    /// `correct` index pointing past the end of its own options list, which
    /// would make a question impossible to answer correctly.
    #[test]
    fn every_multiple_choice_answer_index_is_in_range() {
        for c in catalogue() {
            for q in &c.questions {
                if let QuestionKind::MultipleChoice { options, correct } = &q.kind {
                    assert!(
                        *correct < options.len(),
                        "{}: \"{}\" points at option {} of {}",
                        c.code,
                        q.prompt,
                        correct,
                        options.len()
                    );
                    assert!(
                        options.len() >= 2,
                        "{}: \"{}\" needs options",
                        c.code,
                        q.prompt
                    );
                }
            }
        }
    }

    #[test]
    fn every_gap_question_has_at_least_one_accepted_answer() {
        for c in catalogue() {
            for q in &c.questions {
                if let QuestionKind::FillInGap { accepted } = &q.kind {
                    assert!(!accepted.is_empty(), "{}: \"{}\"", c.code, q.prompt);
                    for a in accepted {
                        assert!(
                            !crate::domain::question::normalise(a).is_empty(),
                            "{}: \"{}\" accepts a blank answer",
                            c.code,
                            q.prompt
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn no_duplicate_prompts_within_a_course() {
        for c in catalogue() {
            let prompts: HashSet<&str> = c.questions.iter().map(|q| q.prompt.as_ref()).collect();
            assert_eq!(
                prompts.len(),
                c.questions.len(),
                "{} repeats a prompt",
                c.code
            );
        }
    }

    #[test]
    fn every_course_mixes_all_three_question_types() {
        for c in catalogue() {
            let mut mc = 0;
            let mut tf = 0;
            let mut gap = 0;
            for q in &c.questions {
                match q.kind {
                    QuestionKind::MultipleChoice { .. } => mc += 1,
                    QuestionKind::TrueFalse { .. } => tf += 1,
                    QuestionKind::FillInGap { .. } => gap += 1,
                }
            }
            assert!(
                mc > 0 && tf > 0 && gap > 0,
                "{c} lacks a question type",
                c = c.code
            );
        }
    }

    #[test]
    fn seeded_text_is_borrowed_not_allocated() {
        for c in catalogue() {
            for q in &c.questions {
                assert!(
                    matches!(q.prompt, Cow::Borrowed(_)),
                    "{} allocated a prompt",
                    c.code
                );
            }
        }
    }

    /// Answering every question with its own expected answer must score 100 —
    /// proof that the marking path and the seed data agree.
    #[test]
    fn the_expected_answers_score_full_marks_on_every_course() {
        for c in catalogue() {
            let answers: Vec<Answer> = c
                .questions
                .iter()
                .map(|q| match &q.kind {
                    QuestionKind::MultipleChoice { correct, .. } => Answer::Choice(*correct),
                    QuestionKind::TrueFalse { correct } => Answer::Bool(*correct),
                    QuestionKind::FillInGap { accepted } => Answer::Text(accepted[0].to_string()),
                })
                .collect();
            assert_eq!(
                c.score(&answers),
                100,
                "{} did not mark its own key",
                c.code
            );
        }
    }

    /// And every alternative spelling of a gap answer is accepted too.
    #[test]
    fn every_accepted_spelling_marks_correct() {
        for c in catalogue() {
            for q in &c.questions {
                if let QuestionKind::FillInGap { accepted } = &q.kind {
                    for a in accepted {
                        assert!(
                            q.is_correct(&Answer::Text(a.to_string())),
                            "{}: \"{}\" rejects its own answer {a:?}",
                            c.code,
                            q.prompt
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn deliberately_wrong_answers_score_zero() {
        for c in catalogue() {
            let answers: Vec<Answer> = c
                .questions
                .iter()
                .map(|q| match &q.kind {
                    QuestionKind::MultipleChoice { correct, .. } => Answer::Choice(correct + 100),
                    QuestionKind::TrueFalse { correct } => Answer::Bool(!correct),
                    QuestionKind::FillInGap { .. } => Answer::Text("definitely not it".into()),
                })
                .collect();
            assert_eq!(c.score(&answers), 0, "{} gave marks for nonsense", c.code);
        }
    }
}
