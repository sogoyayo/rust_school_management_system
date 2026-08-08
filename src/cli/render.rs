//! Turning domain values into text.
//!
//! Every function here is `-> String` with no I/O, so the layout can be checked
//! by eye in one place instead of being scattered through the portals.

use crate::domain::course::Course;
use crate::domain::grade::GradingTemplate;
use crate::domain::question::{Answer, Question, QuestionKind};
use crate::registry::School;
use crate::services::quiz::QuizOutcome;
use crate::services::reporting::{CourseResult, StudentReport};

pub const BANNER: &str = "\
+--------------------------------------------+
|      RUST SCHOOL MANAGEMENT SYSTEM         |
+--------------------------------------------+
";

pub fn rule(title: &str) -> String {
    format!(
        "\n-- {title} {}\n",
        "-".repeat(44_usize.saturating_sub(title.len()))
    )
}

/// `RUST — Rust Programming [open] teacher TCH-001`
pub fn course_line(course: &Course) -> String {
    let teacher = match course.teacher {
        Some(t) => t.to_string(),
        None => "unassigned".to_string(),
    };
    let state = if course.is_open() {
        format!("{} questions", course.questions.len())
    } else {
        format!("draft, {}/10 questions", course.questions.len())
    };
    format!(
        "{:<9} {:<28} {:<20} {}",
        course.code, course.title, state, teacher
    )
}

/// Immediate feedback for one answered question.
///
/// Correctness comes from [`Question::is_correct`] — the very same function
/// [`Course::score`](crate::domain::course::Course::score) uses when the paper
/// is submitted. There is no second opinion to drift out of step with the mark
/// the student is eventually given.
///
/// The right answer is deliberately **not** shown. Retakes are unlimited, so
/// revealing it mid-paper would turn a second attempt into transcription
/// rather than learning. Staff see the full key through [`correct_answer`].
pub fn verdict(question: &Question, answer: &Answer) -> String {
    if question.is_correct(answer) {
        "  \u{2705} Correct answer.".to_string()
    } else {
        "  \u{274C} Incorrect answer.".to_string()
    }
}

/// Closing advice after a paper is marked.
///
/// Three tiers, keyed off the course's *own* scale rather than any hardcoded
/// number, so a teacher who moves the pass mark moves this message with it.
///
/// Every tier that mentions retaking also states that the latest attempt
/// replaces the last. For someone who just scored well that is a warning, not
/// a footnote — a worse retake really does become their standing score.
pub fn retake_advice(outcome: &QuizOutcome, top_letter: Option<char>) -> String {
    let QuizOutcome {
        score,
        pass_mark,
        letter,
        ..
    } = outcome;

    if !outcome.passed {
        return format!(
            "\n  You scored {score}, below the pass mark of {pass_mark}.\n  \
             Don't stop here — you can retake this quiz as many times as you need,\n  \
             and a better attempt replaces this one. Have another go.\n"
        );
    }

    if Some(*letter) == top_letter {
        return format!(
            "\n  Outstanding — {score} is the highest grade on this course ({letter}, {}).\n  \
             You can retake it, but there is nothing left to gain, and the latest\n  \
             attempt always replaces the last.\n",
            outcome.label
        );
    }

    format!(
        "\n  You passed with {score} ({letter}, {}), above the pass mark of {pass_mark}.\n  \
         Think you can do better? You are welcome to retake it.\n  \
         Just note the latest attempt always replaces the last — even a lower one.\n",
        outcome.label
    )
}

/// The right answer, shaped for whichever kind of question it belongs to.
///
/// For staff eyes only: the manager's course inspection and nothing a student
/// can reach.
pub fn correct_answer(question: &Question) -> String {
    match &question.kind {
        // Numbered, so it matches what the student was just looking at.
        QuestionKind::MultipleChoice { options, correct } => options
            .get(*correct)
            .map(|option| format!("{}) {option}", correct + 1))
            .unwrap_or_else(|| "(none)".to_string()),

        QuestionKind::TrueFalse { correct } => correct.to_string(),

        // Gap questions often accept several spellings; showing them teaches
        // more than a single canonical answer would.
        QuestionKind::FillInGap { accepted } => match accepted.split_first() {
            Some((first, [])) => first.to_string(),
            Some((first, rest)) => {
                let others: Vec<&str> = rest.iter().map(|a| a.as_ref()).collect();
                format!("{first}   (also accepted: {})", others.join(", "))
            }
            None => "(none)".to_string(),
        },
    }
}

pub fn school_profile(school: &School) -> String {
    let mut s = String::new();
    s.push_str(&format!("  code      {}\n", school.code));
    s.push_str(&format!("  name      {}\n", school.name));
    s.push_str(&format!("  address   {}\n", school.address));
    s.push_str(&format!(
        "  manager   {} ({})\n",
        school.manager.contact.name, school.manager.id
    ));
    s.push_str(&format!(
        "  courses   {}   teachers {}   students {}\n",
        school.courses.len(),
        school.teachers.len(),
        school.students.len()
    ));
    s
}

pub fn grading_table(template: &GradingTemplate) -> String {
    let mut s = String::new();
    for band in template.bands() {
        s.push_str(&format!(
            "  {}  {:>3}-{:<3}  {}\n",
            band.letter, band.min, band.max, band.label
        ));
    }
    s.push_str(&format!("  pass mark: {}\n", template.pass_mark()));
    s
}

/// One line of a results table.
pub fn result_line(r: &CourseResult) -> String {
    let score = match (r.score, r.letter) {
        (Some(v), Some(l)) => format!("{v:>3} ({l})"),
        _ => "  - (-)".to_string(),
    };
    let standing = if r.graduated {
        "GRADUATED"
    } else if r.score.is_none() {
        "not sat"
    } else if r.passed {
        "passed, awaiting clearance"
    } else {
        "failed"
    };
    format!(
        "  {:<9} {:<10} attempts {:<3} pass {:<4} {}",
        r.course, score, r.attempts, r.pass_mark, standing
    )
}

pub fn student_report(report: &StudentReport) -> String {
    let mut s = format!("\n  {} ({})\n", report.name, report.student);
    for r in &report.results {
        s.push_str(&result_line(r));
        s.push('\n');
    }
    if report.graduated {
        s.push_str("\n  ** GRADUATED from this school **\n");
    } else {
        s.push_str("\n  Not yet graduated:\n");
        for reason in &report.outstanding {
            s.push_str(&format!("    - {reason}\n"));
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ids::{CourseCode, StudentId, TeacherId};
    use crate::seed;

    fn course() -> Course {
        seed::catalogue()
            .into_iter()
            .next()
            .expect("catalogue is not empty")
    }

    const TICK: &str = "\u{2705}";
    const CROSS: &str = "\u{274C}";

    fn mcq() -> Question {
        Question::new(
            "Which keyword makes a binding mutable?",
            QuestionKind::MultipleChoice {
                options: vec!["let".into(), "mut".into(), "var".into(), "const".into()],
                correct: 1,
            },
        )
    }

    fn tf(correct: bool) -> Question {
        Question::new("statement", QuestionKind::TrueFalse { correct })
    }

    fn gap(accepted: &[&'static str]) -> Question {
        Question::new(
            "a program on a blockchain is a smart ___",
            QuestionKind::FillInGap {
                accepted: accepted.iter().map(|a| (*a).into()).collect(),
            },
        )
    }

    // ---- per-question feedback ----

    #[test]
    fn a_right_answer_gets_a_tick() {
        let shown = verdict(&mcq(), &Answer::Choice(1));
        assert!(shown.contains(TICK), "{shown}");
        assert!(shown.contains("Correct answer"), "{shown}");
    }

    #[test]
    fn a_wrong_answer_gets_a_cross() {
        let shown = verdict(&mcq(), &Answer::Choice(0));
        assert!(shown.contains(CROSS), "{shown}");
        assert!(shown.contains("Incorrect answer"), "{shown}");
    }

    /// The load-bearing one. Retakes are unlimited, so leaking the answer here
    /// would make a second attempt a copying exercise.
    #[test]
    fn feedback_never_leaks_the_answer_for_any_question_type() {
        assert!(!verdict(&mcq(), &Answer::Choice(0)).contains("mut"));
        assert!(!verdict(&tf(false), &Answer::Bool(true)).contains("false"));
        assert!(!verdict(&tf(true), &Answer::Bool(false)).contains("true"));

        let question = gap(&["NFT", "non-fungible token"]);
        let shown = verdict(&question, &Answer::Text("coin".into()));
        assert!(!shown.contains("NFT"), "{shown}");
        assert!(!shown.contains("non-fungible"), "{shown}");
        assert!(!shown.contains("also accepted"), "{shown}");
    }

    /// Nothing a student sees may vary with the answer key — otherwise the
    /// shape of the message itself becomes a hint.
    #[test]
    fn every_wrong_answer_reads_identically_whatever_the_question() {
        let wrong = [
            verdict(&mcq(), &Answer::Choice(0)),
            verdict(&tf(true), &Answer::Bool(false)),
            verdict(&gap(&["contract"]), &Answer::Text("token".into())),
        ];
        assert!(wrong.iter().all(|line| *line == wrong[0]), "{wrong:?}");
    }

    // ---- the staff-only answer key ----

    #[test]
    fn the_key_numbers_a_multiple_choice_answer() {
        assert_eq!(correct_answer(&mcq()), "2) mut");
    }

    #[test]
    fn the_key_states_the_truth_of_a_true_false() {
        assert_eq!(correct_answer(&tf(false)), "false");
        assert_eq!(correct_answer(&tf(true)), "true");
    }

    #[test]
    fn the_key_lists_alternate_gap_spellings() {
        assert_eq!(correct_answer(&gap(&["contract"])), "contract");
        let many = correct_answer(&gap(&["NFT", "non-fungible token", "nft token"]));
        assert!(many.starts_with("NFT"), "{many}");
        assert!(
            many.contains("also accepted: non-fungible token, nft token"),
            "{many}"
        );
    }

    // ---- closing advice ----

    fn outcome(score: u8, letter: char, label: &str, passed: bool) -> QuizOutcome {
        QuizOutcome {
            attempt_number: 1,
            score,
            letter,
            label: label.to_string(),
            pass_mark: 50,
            passed,
            previous_score: None,
            best_score: score,
            graduation_revoked: false,
        }
    }

    #[test]
    fn failing_gets_encouragement_and_the_numbers() {
        let shown = retake_advice(&outcome(30, 'F', "Fail", false), Some('A'));
        assert!(shown.contains("30") && shown.contains("50"), "{shown}");
        assert!(shown.contains("below the pass mark"), "{shown}");
        assert!(shown.contains("retake"), "{shown}");
        assert!(shown.contains("Have another go"), "{shown}");
    }

    #[test]
    fn passing_short_of_the_top_is_invited_to_try_again_with_the_caveat() {
        let shown = retake_advice(&outcome(70, 'C', "Good", true), Some('A'));
        assert!(shown.contains("You passed with 70"), "{shown}");
        assert!(shown.contains("do better"), "{shown}");
        // The trap: a worse retake still becomes their standing score.
        assert!(shown.contains("replaces the last"), "{shown}");
        assert!(shown.contains("even a lower one"), "{shown}");
    }

    #[test]
    fn the_top_grade_is_congratulated_and_warned_off_retaking() {
        let shown = retake_advice(&outcome(100, 'A', "Distinction", true), Some('A'));
        assert!(shown.contains("Outstanding"), "{shown}");
        assert!(shown.contains("highest grade"), "{shown}");
        assert!(shown.contains("nothing left to gain"), "{shown}");
    }

    #[test]
    fn the_tiers_are_distinct_messages() {
        let fail = retake_advice(&outcome(30, 'F', "Fail", false), Some('A'));
        let pass = retake_advice(&outcome(70, 'C', "Good", true), Some('A'));
        let top = retake_advice(&outcome(100, 'A', "Distinction", true), Some('A'));
        assert_ne!(fail, pass);
        assert_ne!(pass, top);
        assert_ne!(fail, top);
        for shown in [&fail, &pass, &top] {
            assert!(
                shown.contains("retake"),
                "every tier mentions retaking: {shown}"
            );
        }
    }

    /// The advice follows the course's scale, not a hardcoded 50.
    #[test]
    fn advice_uses_the_courses_own_pass_mark() {
        let mut rescaled = outcome(70, 'F', "Fail", false);
        rescaled.pass_mark = 80;
        let shown = retake_advice(&rescaled, Some('P'));
        assert!(shown.contains("below the pass mark of 80"), "{shown}");
    }

    #[test]
    fn a_scale_with_no_bands_still_gives_advice() {
        let shown = retake_advice(&outcome(70, 'C', "Good", true), None);
        assert!(shown.contains("You passed with 70"), "{shown}");
    }

    #[test]
    fn a_gap_answered_loosely_still_counts_as_correct() {
        // Same normalisation the marker uses: case, spacing, trailing stops.
        let question = gap(&["contract"]);
        for typed in ["Contract", "  CONTRACT ", "contract."] {
            assert!(
                verdict(&question, &Answer::Text(typed.into())).contains(TICK),
                "rejected {typed:?}"
            );
        }
    }

    /// The feedback must never disagree with the mark the student is given.
    #[test]
    fn feedback_agrees_with_the_marker_on_every_seeded_question() {
        for course in seed::catalogue() {
            for question in &course.questions {
                let right = match &question.kind {
                    QuestionKind::MultipleChoice { correct, .. } => Answer::Choice(*correct),
                    QuestionKind::TrueFalse { correct } => Answer::Bool(*correct),
                    QuestionKind::FillInGap { accepted } => Answer::Text(accepted[0].to_string()),
                };
                let wrong = match &question.kind {
                    QuestionKind::MultipleChoice { correct, .. } => Answer::Choice(correct + 50),
                    QuestionKind::TrueFalse { correct } => Answer::Bool(!correct),
                    QuestionKind::FillInGap { .. } => Answer::Text("definitely not".into()),
                };

                assert!(
                    verdict(question, &right).contains(TICK),
                    "{}: {} marked wrong when right",
                    course.code,
                    question.prompt
                );
                assert!(
                    verdict(question, &wrong).contains(CROSS),
                    "{}: {} marked right when wrong",
                    course.code,
                    question.prompt
                );
            }
        }
    }

    #[test]
    fn a_malformed_question_still_renders_a_key_instead_of_panicking() {
        let broken = Question::new(
            "?",
            QuestionKind::MultipleChoice {
                options: vec!["a".into()],
                correct: 9,
            },
        );
        assert_eq!(correct_answer(&broken), "(none)");
        assert!(verdict(&broken, &Answer::Choice(0)).contains(CROSS));

        let empty = Question::new("?", QuestionKind::FillInGap { accepted: vec![] });
        assert_eq!(correct_answer(&empty), "(none)");
    }

    fn result(score: Option<u8>, graduated: bool) -> CourseResult {
        CourseResult {
            course: CourseCode::new("RUST").unwrap(),
            title: "Rust Programming".into(),
            teacher: Some(TeacherId::from_number(1)),
            attempts: if score.is_some() { 1 } else { 0 },
            score,
            best: score,
            letter: score.map(|v| if v >= 50 { 'E' } else { 'F' }),
            label: score.map(|_| "Pass".to_string()),
            pass_mark: 50,
            passed: score.is_some_and(|v| v >= 50),
            graduated,
        }
    }

    #[test]
    fn a_course_line_shows_code_title_and_assignment() {
        let mut c = course();
        assert!(course_line(&c).contains("unassigned"));

        c.teacher = Some(TeacherId::from_number(3));
        let line = course_line(&c);
        assert!(line.contains("RUST"), "{line}");
        assert!(line.contains("TCH-003"), "{line}");
        assert!(line.contains("10 questions"), "{line}");
    }

    #[test]
    fn a_draft_course_says_how_many_questions_are_missing() {
        let mut c = course();
        c.questions.truncate(4);
        assert!(course_line(&c).contains("draft, 4/10"));
    }

    #[test]
    fn the_grading_table_lists_every_band_and_the_pass_mark() {
        let table = grading_table(&GradingTemplate::default_scale());
        for letter in ['A', 'B', 'C', 'D', 'E', 'F'] {
            assert!(table.contains(letter), "{table}");
        }
        assert!(table.contains("90-100"), "{table}");
        assert!(table.contains("pass mark: 50"), "{table}");
    }

    #[test]
    fn a_result_line_distinguishes_the_four_standings() {
        assert!(result_line(&result(None, false)).contains("not sat"));
        assert!(result_line(&result(Some(40), false)).contains("failed"));
        assert!(result_line(&result(Some(60), false)).contains("awaiting clearance"));
        assert!(result_line(&result(Some(60), true)).contains("GRADUATED"));
    }

    #[test]
    fn a_graduated_report_says_so_and_lists_nothing_outstanding() {
        let report = StudentReport {
            student: StudentId::from_number(1),
            name: "Dami Ola".into(),
            results: vec![result(Some(80), true)],
            graduated: true,
            outstanding: vec![],
        };
        let text = student_report(&report);
        assert!(text.contains("Dami Ola (STU-001)"), "{text}");
        assert!(text.contains("GRADUATED from this school"), "{text}");
    }

    #[test]
    fn an_ungraduated_report_lists_every_reason() {
        let report = StudentReport {
            student: StudentId::from_number(1),
            name: "Dami Ola".into(),
            results: vec![result(Some(40), false)],
            graduated: false,
            outstanding: vec!["RUST — scored 40".into(), "WEB3 — quiz not sat yet".into()],
        };
        let text = student_report(&report);
        assert!(text.contains("Not yet graduated"), "{text}");
        assert!(text.contains("- RUST — scored 40"), "{text}");
        assert!(text.contains("- WEB3 — quiz not sat yet"), "{text}");
    }

    #[test]
    fn a_rule_is_padded_to_a_fixed_width_and_never_panics_on_a_long_title() {
        assert!(rule("Courses").contains("-- Courses ----"));
        let long = "x".repeat(80);
        assert!(rule(&long).contains(&long), "saturating_sub kept it safe");
    }
}
