//! Courses.
//!
//! A course is the unit everything else hangs off: a teacher is assigned to
//! one, a student enrols in one, a quiz belongs to one, and a grading template
//! lives on one. `teacher: Option<TeacherId>` is the whole of the exclusivity
//! rule — an `Option` cannot hold two teachers, so the invariant is carried by
//! the type rather than by a check someone might forget to write.

use crate::domain::grade::GradingTemplate;
use crate::domain::ids::{CourseCode, TeacherId};
use crate::domain::question::{Answer, Question};

/// A full question set. Courses below this are drafts.
pub const QUESTIONS_PER_COURSE: usize = 10;

/// Score granularity, and the step used when warning about unreachable bands.
pub const POINTS_PER_QUESTION: u8 = 100 / QUESTIONS_PER_COURSE as u8;

/// Derived from the question count — never stored, so it cannot disagree with
/// the questions actually present.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CourseState {
    /// Still being authored; cannot be enrolled in or examined.
    Draft,
    Open,
}

#[derive(Debug, Clone)]
pub struct Course {
    pub code: CourseCode,
    pub title: String,
    pub questions: Vec<Question>,
    pub teacher: Option<TeacherId>,
    pub grading: GradingTemplate,
}

impl Course {
    pub fn new(code: CourseCode, title: impl Into<String>, questions: Vec<Question>) -> Self {
        Self {
            code,
            title: title.into(),
            questions,
            teacher: None,
            grading: GradingTemplate::default_scale(),
        }
    }

    pub fn state(&self) -> CourseState {
        if self.questions.len() >= QUESTIONS_PER_COURSE {
            CourseState::Open
        } else {
            CourseState::Draft
        }
    }

    pub fn is_open(&self) -> bool {
        self.state() == CourseState::Open
    }

    /// Marks a full set of answers, as a percentage.
    ///
    /// Expressed as a percentage rather than `correct * 10` so that a course
    /// with a different question count still yields a score the grading bands
    /// can interpret.
    pub fn score(&self, answers: &[Answer]) -> u8 {
        let total = self.questions.len();
        if total == 0 {
            return 0;
        }
        let correct = self
            .questions
            .iter()
            .zip(answers)
            .filter(|(q, a)| q.is_correct(a))
            .count();
        ((correct as u32 * 100) / total as u32) as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::question::QuestionKind;

    fn tf_question(correct: bool) -> Question {
        Question::new("statement", QuestionKind::TrueFalse { correct })
    }

    fn course_of(n: usize) -> Course {
        let code = CourseCode::new("TEST").expect("valid code");
        Course::new(
            code,
            "Test Course",
            (0..n).map(|_| tf_question(true)).collect(),
        )
    }

    #[test]
    fn points_per_question_matches_the_question_count() {
        assert_eq!(POINTS_PER_QUESTION, 10);
        assert_eq!(QUESTIONS_PER_COURSE as u8 * POINTS_PER_QUESTION, 100);
    }

    #[test]
    fn state_is_derived_from_the_question_count() {
        assert_eq!(course_of(0).state(), CourseState::Draft);
        assert_eq!(course_of(9).state(), CourseState::Draft);
        assert_eq!(course_of(10).state(), CourseState::Open);
        assert!(!course_of(9).is_open());
        assert!(course_of(10).is_open());
    }

    #[test]
    fn a_new_course_has_no_teacher_and_the_default_scale() {
        let c = course_of(10);
        assert!(c.teacher.is_none());
        assert_eq!(c.grading, GradingTemplate::default_scale());
    }

    #[test]
    fn scores_all_right_and_all_wrong() {
        let c = course_of(10);
        let all_right = vec![Answer::Bool(true); 10];
        let all_wrong = vec![Answer::Bool(false); 10];
        assert_eq!(c.score(&all_right), 100);
        assert_eq!(c.score(&all_wrong), 0);
    }

    #[test]
    fn scores_a_mixture_in_ten_point_steps() {
        let c = course_of(10);
        for right in 0..=10 {
            let mut answers = vec![Answer::Bool(true); right];
            answers.extend(std::iter::repeat_n(Answer::Bool(false), 10 - right));
            assert_eq!(c.score(&answers), (right as u8) * 10, "{right} correct");
        }
    }

    #[test]
    fn missing_answers_count_as_wrong_rather_than_panicking() {
        let c = course_of(10);
        // Only four answers submitted for ten questions.
        assert_eq!(c.score(&vec![Answer::Bool(true); 4]), 40);
        assert_eq!(c.score(&[]), 0);
    }

    #[test]
    fn surplus_answers_are_ignored() {
        let c = course_of(10);
        assert_eq!(c.score(&vec![Answer::Bool(true); 50]), 100);
    }

    #[test]
    fn a_course_with_no_questions_scores_zero_instead_of_dividing_by_zero() {
        assert_eq!(course_of(0).score(&[Answer::Bool(true)]), 0);
    }

    #[test]
    fn scoring_works_for_a_non_standard_question_count() {
        // Four questions, three right → 75%.
        let c = course_of(4);
        let answers = vec![
            Answer::Bool(true),
            Answer::Bool(true),
            Answer::Bool(true),
            Answer::Bool(false),
        ];
        assert_eq!(c.score(&answers), 75);
    }
}
