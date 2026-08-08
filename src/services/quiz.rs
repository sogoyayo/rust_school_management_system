//! Sitting a quiz.
//!
//! Every question type scores itself the moment the paper is submitted, so
//! there is no marking queue and no window in which a result is half-known.
//!
//! Retakes are unlimited and the **latest** sitting is the live result, even
//! when it is worse than an earlier one. That has a consequence worth stating
//! plainly: a student already cleared for graduation who re-sits and drops
//! below the pass mark has that clearance **revoked automatically**. The
//! alternative would be a graduate whose live score does not qualify — an
//! invalid state, reachable in one keystroke, that nobody would be told about.

use crate::domain::ids::{CourseCode, SchoolCode, StudentId};
use crate::domain::question::{Answer, Question};
use crate::errors::AppError;
use crate::registry::Registry;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuizOutcome {
    pub attempt_number: usize,
    pub score: u8,
    pub letter: char,
    pub label: String,
    pub pass_mark: u8,
    pub passed: bool,
    /// The score this sitting replaced, if any.
    pub previous_score: Option<u8>,
    pub best_score: u8,
    /// Set when this sitting cost the student a graduation they already held.
    pub graduation_revoked: bool,
}

/// May this student sit this quiz right now?
///
/// Called before the first question is printed, so a refusal costs the student
/// nothing.
pub fn eligibility(
    reg: &Registry,
    school: SchoolCode,
    student: StudentId,
    course: &CourseCode,
) -> Result<(), AppError> {
    reg.assert_student_at(student, school)?;

    let s = reg.school(school)?;
    let c = s.course(course)?;
    if !c.is_open() {
        return Err(AppError::CourseNotOpen {
            course: course.clone(),
            has: c.questions.len(),
            needs: crate::domain::course::QUESTIONS_PER_COURSE,
        });
    }
    if !s.student(student)?.is_enrolled_in(course) {
        return Err(AppError::NotEnrolled {
            student,
            course: course.clone(),
        });
    }
    Ok(())
}

/// The paper to put in front of the student.
pub fn paper<'a>(
    reg: &'a Registry,
    school: SchoolCode,
    student: StudentId,
    course: &CourseCode,
) -> Result<&'a [Question], AppError> {
    eligibility(reg, school, student, course)?;
    Ok(&reg.school(school)?.course(course)?.questions)
}

/// Which sitting this will be, for the "attempt 2" banner.
pub fn next_attempt_number(
    reg: &Registry,
    school: SchoolCode,
    student: StudentId,
    course: &CourseCode,
) -> usize {
    reg.school(school)
        .ok()
        .and_then(|s| s.attempts(student, course))
        .map_or(1, |log| log.count() + 1)
}

/// Marks a submitted paper, records it, and reports what changed.
pub fn submit(
    reg: &mut Registry,
    school: SchoolCode,
    student: StudentId,
    course: &CourseCode,
    answers: Vec<Answer>,
) -> Result<QuizOutcome, AppError> {
    eligibility(reg, school, student, course)?;

    let s = reg.school(school)?;
    let score = s.course(course)?.score(&answers);
    let previous_score = s.live_score(student, course);
    let held_graduation = s.is_graduated(student, course);

    let school_mut = reg.school_mut(school)?;
    let attempt_number = school_mut
        .attempts_mut(student, course)
        .push(answers, score)
        .number;

    let s = reg.school(school)?;
    let template = &s.course(course)?.grading;
    let band = template.grade_for(score);
    let (letter, label, pass_mark) = (band.letter, band.label.to_string(), template.pass_mark());
    let passed = template.passed(score);
    let best_score = s
        .attempts(student, course)
        .and_then(|log| log.best_score())
        .unwrap_or(score);

    // A retake that drops below the bar takes the clearance with it.
    let graduation_revoked = held_graduation && !passed;
    if graduation_revoked {
        reg.school_mut(school)?.clear_graduated(student, course);
    }

    Ok(QuizOutcome {
        attempt_number,
        score,
        letter,
        label,
        pass_mark,
        passed,
        previous_score,
        best_score,
        graduation_revoked,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::course::Course;
    use crate::domain::people::Contact;
    use crate::domain::question::QuestionKind;
    use crate::services::school::{self, NewSchool};
    use crate::services::{enrollment, registration};

    fn contact(name: &str) -> Contact {
        Contact::new(name, "person@example.com", "08031234567")
    }

    fn code(s: &str) -> CourseCode {
        CourseCode::new(s).expect("valid code")
    }

    fn new_school(reg: &mut Registry) -> SchoolCode {
        school::create(
            reg,
            NewSchool {
                name: "Web3 Academy".into(),
                address: "12 Admiralty Way, Lekki".into(),
                owner: contact("Ada Obi"),
            },
        )
        .expect("valid")
        .code
    }

    /// A student enrolled in RUST.
    fn fixture() -> (Registry, SchoolCode, StudentId) {
        let mut reg = Registry::seeded(51);
        let s = new_school(&mut reg);
        let stu = registration::add_student(&mut reg, s, contact("Chidi Eze")).expect("valid");
        enrollment::enroll(&mut reg, s, stu, &code("RUST")).expect("enrolled");
        (reg, s, stu)
    }

    /// A paper with `right` of the ten RUST answers correct.
    fn answers_with(reg: &Registry, school: SchoolCode, right: usize) -> Vec<Answer> {
        reg.school(school)
            .unwrap()
            .course(&code("RUST"))
            .unwrap()
            .questions
            .iter()
            .enumerate()
            .map(|(i, q)| match (&q.kind, i < right) {
                (QuestionKind::MultipleChoice { correct, .. }, true) => Answer::Choice(*correct),
                (QuestionKind::MultipleChoice { correct, .. }, false) => {
                    Answer::Choice(correct + 50)
                }
                (QuestionKind::TrueFalse { correct }, true) => Answer::Bool(*correct),
                (QuestionKind::TrueFalse { correct }, false) => Answer::Bool(!correct),
                (QuestionKind::FillInGap { accepted }, true) => {
                    Answer::Text(accepted[0].to_string())
                }
                (QuestionKind::FillInGap { .. }, false) => Answer::Text("wrong".into()),
            })
            .collect()
    }

    // ---- scoring ----

    #[test]
    fn a_perfect_paper_scores_one_hundred_and_grades_a() {
        let (mut reg, s, stu) = fixture();
        let paper = answers_with(&reg, s, 10);
        let out = submit(&mut reg, s, stu, &code("RUST"), paper).expect("submitted");

        assert_eq!(out.score, 100);
        assert_eq!(out.letter, 'A');
        assert_eq!(out.label, "Distinction");
        assert_eq!(out.attempt_number, 1);
        assert!(out.passed);
        assert_eq!(out.previous_score, None);
    }

    #[test]
    fn scores_land_in_ten_point_steps_with_the_matching_letter() {
        for (right, score, letter) in [
            (0, 0, 'F'),
            (4, 40, 'F'),
            (5, 50, 'E'),
            (7, 70, 'C'),
            (9, 90, 'A'),
        ] {
            let (mut reg, s, stu) = fixture();
            let paper = answers_with(&reg, s, right);
            let out = submit(&mut reg, s, stu, &code("RUST"), paper).expect("submitted");
            assert_eq!(out.score, score, "{right} correct");
            assert_eq!(out.letter, letter, "{right} correct");
        }
    }

    #[test]
    fn the_pass_boundary_is_exact() {
        let (mut reg, s, stu) = fixture();
        let paper = answers_with(&reg, s, 4);
        let out = submit(&mut reg, s, stu, &code("RUST"), paper).expect("submitted");
        assert_eq!((out.score, out.pass_mark, out.passed), (40, 50, false));

        let paper = answers_with(&reg, s, 5);
        let out = submit(&mut reg, s, stu, &code("RUST"), paper).expect("submitted");
        assert_eq!((out.score, out.passed), (50, true));
    }

    // ---- retakes ----

    #[test]
    fn a_retake_supersedes_and_is_numbered() {
        let (mut reg, s, stu) = fixture();
        let paper = answers_with(&reg, s, 3);
        submit(&mut reg, s, stu, &code("RUST"), paper).expect("first");

        let paper = answers_with(&reg, s, 8);
        let out = submit(&mut reg, s, stu, &code("RUST"), paper).expect("retake");

        assert_eq!(out.attempt_number, 2);
        assert_eq!(out.score, 80);
        assert_eq!(out.previous_score, Some(30));
        assert_eq!(
            reg.school(s).unwrap().live_score(stu, &code("RUST")),
            Some(80)
        );
    }

    /// The counter-intuitive half of the rule.
    #[test]
    fn a_worse_retake_still_becomes_the_live_score() {
        let (mut reg, s, stu) = fixture();
        let paper = answers_with(&reg, s, 9);
        submit(&mut reg, s, stu, &code("RUST"), paper).expect("first");

        let paper = answers_with(&reg, s, 2);
        let out = submit(&mut reg, s, stu, &code("RUST"), paper).expect("retake");

        assert_eq!(out.score, 20);
        assert_eq!(
            out.best_score, 90,
            "the better attempt is remembered, not counted"
        );
        assert!(!out.passed);
        assert_eq!(
            reg.school(s).unwrap().live_score(stu, &code("RUST")),
            Some(20)
        );
    }

    #[test]
    fn attempt_numbers_are_reported_before_the_quiz_starts() {
        let (mut reg, s, stu) = fixture();
        assert_eq!(next_attempt_number(&reg, s, stu, &code("RUST")), 1);

        let paper = answers_with(&reg, s, 5);
        submit(&mut reg, s, stu, &code("RUST"), paper).expect("first");
        assert_eq!(next_attempt_number(&reg, s, stu, &code("RUST")), 2);
    }

    #[test]
    fn history_is_kept_across_retakes() {
        let (mut reg, s, stu) = fixture();
        for right in [3, 8, 5] {
            let paper = answers_with(&reg, s, right);
            submit(&mut reg, s, stu, &code("RUST"), paper).expect("submitted");
        }
        let log = reg
            .school(s)
            .unwrap()
            .attempts(stu, &code("RUST"))
            .cloned()
            .expect("log");
        assert_eq!(
            log.all().iter().map(|a| a.score).collect::<Vec<_>>(),
            vec![30, 80, 50]
        );
    }

    // ---- retake vs graduation ----

    #[test]
    fn failing_a_retake_revokes_a_graduation_already_held() {
        let (mut reg, s, stu) = fixture();
        let paper = answers_with(&reg, s, 9);
        submit(&mut reg, s, stu, &code("RUST"), paper).expect("first");
        reg.school_mut(s).unwrap().set_graduated(stu, &code("RUST"));

        let paper = answers_with(&reg, s, 2);
        let out = submit(&mut reg, s, stu, &code("RUST"), paper).expect("retake");

        assert!(out.graduation_revoked);
        assert!(!reg.school(s).unwrap().is_graduated(stu, &code("RUST")));
    }

    #[test]
    fn a_passing_retake_leaves_a_graduation_alone() {
        let (mut reg, s, stu) = fixture();
        let paper = answers_with(&reg, s, 9);
        submit(&mut reg, s, stu, &code("RUST"), paper).expect("first");
        reg.school_mut(s).unwrap().set_graduated(stu, &code("RUST"));

        let paper = answers_with(&reg, s, 6);
        let out = submit(&mut reg, s, stu, &code("RUST"), paper).expect("retake");

        assert!(!out.graduation_revoked);
        assert!(reg.school(s).unwrap().is_graduated(stu, &code("RUST")));
    }

    #[test]
    fn failing_without_a_graduation_reports_no_revocation() {
        let (mut reg, s, stu) = fixture();
        let paper = answers_with(&reg, s, 1);
        let out = submit(&mut reg, s, stu, &code("RUST"), paper).expect("submitted");
        assert!(!out.graduation_revoked);
    }

    // ---- eligibility ----

    #[test]
    fn a_student_not_enrolled_cannot_sit_the_quiz() {
        let (mut reg, s, stu) = fixture();
        assert_eq!(
            eligibility(&reg, s, stu, &code("WEB3")),
            Err(AppError::NotEnrolled {
                student: stu,
                course: code("WEB3")
            })
        );
        assert!(matches!(
            submit(&mut reg, s, stu, &code("WEB3"), vec![]),
            Err(AppError::NotEnrolled { .. })
        ));
        assert!(
            reg.school(s)
                .unwrap()
                .attempts(stu, &code("WEB3"))
                .is_none()
        );
    }

    #[test]
    fn a_draft_course_cannot_be_examined() {
        let (mut reg, s, stu) = fixture();
        let draft = code("DRAFT");
        reg.school_mut(s).unwrap().courses.insert(
            draft.clone(),
            Course::new(draft.clone(), "Half written", Vec::new()),
        );
        // Enrolment is impossible too, so reach past it to prove the quiz
        // itself refuses rather than relying on enrolment to have blocked it.
        reg.school_mut(s)
            .unwrap()
            .student_mut(stu)
            .unwrap()
            .add_enrolment(draft.clone());

        assert!(matches!(
            eligibility(&reg, s, stu, &draft),
            Err(AppError::CourseNotOpen { .. })
        ));
    }

    #[test]
    fn an_unknown_course_or_student_is_refused() {
        let (reg, s, stu) = fixture();
        assert_eq!(
            eligibility(&reg, s, stu, &code("NOSUCH")),
            Err(AppError::CourseNotFound(code("NOSUCH")))
        );
        let ghost = StudentId::from_number(99);
        assert_eq!(
            eligibility(&reg, s, ghost, &code("RUST")),
            Err(AppError::StudentNotFound(ghost))
        );
    }

    #[test]
    fn a_student_from_another_school_cannot_sit_this_quiz() {
        let mut reg = Registry::seeded(61);
        let a = new_school(&mut reg);
        let b = new_school(&mut reg);
        let outsider = registration::add_student(&mut reg, b, contact("Chidi Eze")).expect("valid");
        enrollment::enroll(&mut reg, b, outsider, &code("RUST")).expect("enrolled at b");

        assert!(matches!(
            eligibility(&reg, a, outsider, &code("RUST")),
            Err(AppError::WrongSchool { .. })
        ));
        assert!(matches!(
            submit(&mut reg, a, outsider, &code("RUST"), vec![]),
            Err(AppError::WrongSchool { .. })
        ));
    }

    // ---- the paper ----

    #[test]
    fn the_paper_has_ten_questions_and_matches_the_course() {
        let (reg, s, stu) = fixture();
        let paper = paper(&reg, s, stu, &code("RUST")).expect("eligible");
        assert_eq!(paper.len(), 10);
        assert_eq!(
            paper,
            reg.school(s)
                .unwrap()
                .course(&code("RUST"))
                .unwrap()
                .questions
        );
    }

    #[test]
    fn the_paper_is_refused_when_the_student_is_not_eligible() {
        let (reg, s, stu) = fixture();
        assert!(matches!(
            paper(&reg, s, stu, &code("WEB3")),
            Err(AppError::NotEnrolled { .. })
        ));
    }

    #[test]
    fn a_short_submission_scores_the_answers_given() {
        let (mut reg, s, stu) = fixture();
        let mut paper = answers_with(&reg, s, 10);
        paper.truncate(6);
        let out = submit(&mut reg, s, stu, &code("RUST"), paper).expect("submitted");
        assert_eq!(out.score, 60, "four unanswered questions count as wrong");
    }
}
