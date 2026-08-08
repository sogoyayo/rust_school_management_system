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

const SOLIDITY: &[SeedQuestion] = &[
    SeedQuestion {
        prompt: "Which modifier marks a function that reads state but never modifies it?",
        kind: SeedKind::Mc {
            options: &["pure", "view", "payable", "external"],
            correct: 1,
        },
    },
    SeedQuestion {
        prompt: "Solidity is a statically typed language.",
        kind: SeedKind::Tf(true),
    },
    SeedQuestion {
        prompt: "The smallest denomination of ether is called a ___",
        kind: SeedKind::Gap(&["wei"]),
    },
    SeedQuestion {
        prompt: "Which type holds an Ethereum account identifier?",
        kind: SeedKind::Mc {
            options: &["bytes32", "address", "uint256", "string"],
            correct: 1,
        },
    },
    SeedQuestion {
        prompt: "A constructor runs once at deployment, not on every call.",
        kind: SeedKind::Tf(true),
    },
    SeedQuestion {
        prompt: "The keyword that defines a custom grouped data type is ___",
        kind: SeedKind::Gap(&["struct"]),
    },
    SeedQuestion {
        prompt: "Which visibility allows calls only from inside the same contract?",
        kind: SeedKind::Mc {
            options: &["public", "private", "external", "internal"],
            correct: 1,
        },
    },
    SeedQuestion {
        prompt: "A mapping can be iterated over directly in Solidity.",
        kind: SeedKind::Tf(false),
    },
    SeedQuestion {
        prompt: "The statement that reverts a transaction when a condition fails is ___",
        kind: SeedKind::Gap(&["require"]),
    },
    SeedQuestion {
        prompt: "Which global holds the address that called the current function?",
        kind: SeedKind::Mc {
            options: &["msg.sender", "tx.origin", "block.coinbase", "address(this)"],
            correct: 0,
        },
    },
];

const WEB3: &[SeedQuestion] = &[
    SeedQuestion {
        prompt: "Which field in a block links it to the one before it?",
        kind: SeedKind::Mc {
            options: &["nonce", "previous hash", "merkle root", "timestamp"],
            correct: 1,
        },
    },
    SeedQuestion {
        prompt: "Anyone can read the ledger of a public blockchain.",
        kind: SeedKind::Tf(true),
    },
    SeedQuestion {
        prompt: "A program that runs on a blockchain is called a smart ___",
        kind: SeedKind::Gap(&["contract", "smart contract"]),
    },
    SeedQuestion {
        prompt: "Which consensus mechanism requires validators to lock up tokens?",
        kind: SeedKind::Mc {
            options: &[
                "proof of work",
                "proof of stake",
                "proof of authority",
                "proof of burn",
            ],
            correct: 1,
        },
    },
    SeedQuestion {
        prompt: "You should paste your private key into a dApp to connect your wallet.",
        kind: SeedKind::Tf(false),
    },
    SeedQuestion {
        prompt: "A token whose units are each unique rather than interchangeable is an ___",
        kind: SeedKind::Gap(&["NFT", "non-fungible token"]),
    },
    SeedQuestion {
        prompt: "Which of these can be shared publicly to receive funds?",
        kind: SeedKind::Mc {
            options: &[
                "seed phrase",
                "wallet address",
                "private key",
                "keystore password",
            ],
            correct: 1,
        },
    },
    SeedQuestion {
        prompt: "A confirmed transaction can be edited later by its sender.",
        kind: SeedKind::Tf(false),
    },
    SeedQuestion {
        prompt: "A batch of transactions committed to the chain together is called a ___",
        kind: SeedKind::Gap(&["block"]),
    },
    SeedQuestion {
        prompt: "Which is a Layer 2 scaling approach?",
        kind: SeedKind::Mc {
            options: &["rollups", "mining", "hashing", "airdrops"],
            correct: 0,
        },
    },
];

const PROMPT: &[SeedQuestion] = &[
    SeedQuestion {
        prompt: "What is it called when a prompt includes worked examples?",
        kind: SeedKind::Mc {
            options: &["zero-shot", "few-shot", "fine-tuning", "pre-training"],
            correct: 1,
        },
    },
    SeedQuestion {
        prompt: "Asking a model to reason step by step is called chain-of-thought prompting.",
        kind: SeedKind::Tf(true),
    },
    SeedQuestion {
        prompt: "A prompt that supplies no examples at all is called ___-shot",
        kind: SeedKind::Gap(&["zero"]),
    },
    SeedQuestion {
        prompt: "Which part of a prompt sets the model's persona and standing rules?",
        kind: SeedKind::Mc {
            options: &[
                "system prompt",
                "temperature",
                "token limit",
                "stop sequence",
            ],
            correct: 0,
        },
    },
    SeedQuestion {
        prompt: "Raising the temperature generally makes output more deterministic.",
        kind: SeedKind::Tf(false),
    },
    SeedQuestion {
        prompt: "The unit a language model measures text in is the ___",
        kind: SeedKind::Gap(&["token"]),
    },
    SeedQuestion {
        prompt: "What limits how much text a model can consider at once?",
        kind: SeedKind::Mc {
            options: &[
                "context window",
                "vocabulary",
                "batch size",
                "learning rate",
            ],
            correct: 0,
        },
    },
    SeedQuestion {
        prompt: "Specifying an output format in the prompt makes parsing the reply easier.",
        kind: SeedKind::Tf(true),
    },
    SeedQuestion {
        prompt: "When a model states something false with confidence, it is called a ___",
        kind: SeedKind::Gap(&["hallucination"]),
    },
    SeedQuestion {
        prompt: "Which setting change makes output more reproducible?",
        kind: SeedKind::Mc {
            options: &[
                "higher temperature",
                "lower temperature",
                "a longer prompt",
                "more examples",
            ],
            correct: 1,
        },
    },
];

const WEB2: &[SeedQuestion] = &[
    SeedQuestion {
        prompt: "Which HTTP method conventionally creates a new resource?",
        kind: SeedKind::Mc {
            options: &["GET", "POST", "HEAD", "OPTIONS"],
            correct: 1,
        },
    },
    SeedQuestion {
        prompt: "HTTP 404 means the server refuses to authorise the request.",
        kind: SeedKind::Tf(false),
    },
    SeedQuestion {
        prompt: "The scheme that carries HTTP over an encrypted connection is ___",
        kind: SeedKind::Gap(&["https"]),
    },
    SeedQuestion {
        prompt: "Which status code family indicates a client error?",
        kind: SeedKind::Mc {
            options: &["2xx", "3xx", "4xx", "5xx"],
            correct: 2,
        },
    },
    SeedQuestion {
        prompt: "Cookies are stored by the browser and sent back on later requests.",
        kind: SeedKind::Tf(true),
    },
    SeedQuestion {
        prompt: "The API style built around resources and HTTP verbs is called ___",
        kind: SeedKind::Gap(&["REST", "RESTful"]),
    },
    SeedQuestion {
        prompt: "What does DNS resolve a domain name into?",
        kind: SeedKind::Mc {
            options: &[
                "an IP address",
                "a MAC address",
                "a port number",
                "a certificate",
            ],
            correct: 0,
        },
    },
    SeedQuestion {
        prompt: "JSON is a language-independent data interchange format.",
        kind: SeedKind::Tf(true),
    },
    SeedQuestion {
        prompt: "The part of a URL after the question mark is called the query ___",
        kind: SeedKind::Gap(&["string", "parameters"]),
    },
    SeedQuestion {
        prompt: "Which browser storage is discarded when the tab is closed?",
        kind: SeedKind::Mc {
            options: &["sessionStorage", "localStorage", "IndexedDB", "cookies"],
            correct: 0,
        },
    },
];

const CATALOGUE: &[SeedCourse] = &[
    SeedCourse {
        code: "RUST",
        title: "Rust Programming",
        questions: RUST,
    },
    SeedCourse {
        code: "SOLIDITY",
        title: "Solidity & Smart Contracts",
        questions: SOLIDITY,
    },
    SeedCourse {
        code: "WEB3",
        title: "Web3 Fundamentals",
        questions: WEB3,
    },
    SeedCourse {
        code: "PROMPT",
        title: "Prompt Engineering",
        questions: PROMPT,
    },
    SeedCourse {
        code: "WEB2",
        title: "Web2 Foundations",
        questions: WEB2,
    },
];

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
    fn seeds_exactly_five_courses() {
        let courses = catalogue();
        assert_eq!(courses.len(), 5);
        let codes: Vec<String> = courses.iter().map(|c| c.code.to_string()).collect();
        assert_eq!(codes, vec!["RUST", "SOLIDITY", "WEB3", "PROMPT", "WEB2"]);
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
        assert_eq!(codes.len(), 5);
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
