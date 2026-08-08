//! Every way this program can refuse to do something.
//!
//! One error type for the whole application. Each variant carries the data
//! needed to explain itself precisely — a refusal that says "score 40 is below
//! the pass mark of 50" is worth ten that say "not allowed".

use std::fmt;

use crate::domain::ids::{CourseCode, ManagerId, SchoolCode, StudentId, TeacherId};

/// Why a grading template was rejected.
///
/// Kept separate from [`AppError`] because template validation is a pure
/// function over a candidate template — it has no idea which course or school
/// it is being asked about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateError {
    TooFewBands { count: usize },
    InvertedBand { letter: char, min: u8, max: u8 },
    DuplicateLetter(char),
    Gap { after: u8, before: u8 },
    Overlap { upper: char, lower: char, at: u8 },
    MissingFloor { lowest: u8 },
    MissingCeiling { highest: u8 },
    PassMarkOutOfRange(u16),
    PassMarkOffBoundary { pass_mark: u8, band: char },
}

impl fmt::Display for TemplateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooFewBands { count } => {
                write!(f, "a grading template needs at least 2 bands, got {count}")
            }
            Self::InvertedBand { letter, min, max } => {
                write!(f, "band {letter} has min {min} above max {max}")
            }
            Self::DuplicateLetter(c) => write!(f, "grade letter {c} is used more than once"),
            Self::Gap { after, before } => write!(
                f,
                "gap in the scale: nothing covers {}..={}",
                after + 1,
                before - 1
            ),
            Self::Overlap { upper, lower, at } => {
                write!(f, "bands {upper} and {lower} both cover score {at}")
            }
            Self::MissingFloor { lowest } => {
                write!(
                    f,
                    "scale must reach 0, but the lowest band starts at {lowest}"
                )
            }
            Self::MissingCeiling { highest } => {
                write!(
                    f,
                    "scale must end at exactly 100, but the highest band ends at {highest}"
                )
            }
            Self::PassMarkOutOfRange(v) => write!(f, "pass mark {v} is outside 0..=100"),
            Self::PassMarkOffBoundary { pass_mark, band } => write!(
                f,
                "pass mark {pass_mark} falls inside band {band} instead of on its lower edge"
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppError {
    /// stdin reached EOF (Ctrl-D, or piped input ran dry).
    InputClosed,
    /// A prompt loop hit its retry ceiling. Structural guard: this should be
    /// unreachable in practice, and exists so a logic bug surfaces as an error
    /// rather than a hung terminal.
    TooManyRetries {
        label: String,
        limit: usize,
    },

    SchoolNotFound(SchoolCode),
    ManagerNotFound(ManagerId),
    TeacherNotFound(TeacherId),
    StudentNotFound(StudentId),
    CourseNotFound(CourseCode),

    /// An ID that exists, but belongs to a different school.
    WrongSchool {
        id: String,
        belongs_to: SchoolCode,
        used_at: SchoolCode,
    },

    CourseAlreadyAssigned {
        course: CourseCode,
        teacher: TeacherId,
    },
    CourseNotAssigned(CourseCode),
    NotYourCourse {
        teacher: TeacherId,
        course: CourseCode,
    },

    EnrollmentLimit {
        max: usize,
    },
    AlreadyEnrolled(CourseCode),
    NotEnrolled {
        student: StudentId,
        course: CourseCode,
    },
    CourseNotOpen {
        course: CourseCode,
        has: usize,
        needs: usize,
    },

    NoAttempt {
        student: StudentId,
        course: CourseCode,
    },
    BelowPassMark {
        score: u8,
        required: u8,
    },
    NotGraduated {
        student: StudentId,
        course: CourseCode,
    },
    AlreadyGraduated {
        student: StudentId,
        course: CourseCode,
    },

    InvalidTemplate(TemplateError),
    DuplicateCourse(CourseCode),
    CourseAlreadyOpen(CourseCode),
    WrongSchoolCode,
    Validation(String),
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InputClosed => write!(f, "input stream closed"),
            Self::TooManyRetries { label, limit } => {
                write!(f, "gave up reading \"{label}\" after {limit} attempts")
            }

            Self::SchoolNotFound(c) => write!(f, "no school with code {c}"),
            Self::ManagerNotFound(i) => write!(f, "no manager with ID {i}"),
            Self::TeacherNotFound(i) => write!(f, "no teacher with ID {i}"),
            Self::StudentNotFound(i) => write!(f, "no student with ID {i}"),
            Self::CourseNotFound(c) => write!(f, "no course with code {c}"),

            Self::WrongSchool {
                id,
                belongs_to,
                used_at,
            } => write!(
                f,
                "{id} belongs to school {belongs_to} and cannot be used at {used_at}"
            ),

            Self::CourseAlreadyAssigned { course, teacher } => write!(
                f,
                "{course} is already assigned to {teacher} — unassign them first"
            ),
            Self::CourseNotAssigned(c) => write!(f, "{c} has no teacher assigned"),
            Self::NotYourCourse { teacher, course } => {
                write!(f, "{teacher} is not the assigned teacher for {course}")
            }

            Self::EnrollmentLimit { max } => {
                write!(f, "a student may not hold more than {max} courses")
            }
            Self::AlreadyEnrolled(c) => write!(f, "already enrolled in {c}"),
            Self::NotEnrolled { student, course } => {
                write!(f, "{student} is not enrolled in {course}")
            }
            Self::CourseNotOpen { course, has, needs } => write!(
                f,
                "{course} is still a draft — it has {has} of {needs} questions"
            ),

            Self::NoAttempt { student, course } => {
                write!(f, "{student} has not sat the {course} quiz yet")
            }
            Self::BelowPassMark { score, required } => write!(
                f,
                "score {score} is below the pass mark of {required} — cannot graduate"
            ),
            Self::NotGraduated { student, course } => {
                write!(f, "{student} is not marked as graduated in {course}")
            }
            Self::AlreadyGraduated { student, course } => {
                write!(f, "{student} is already marked as graduated in {course}")
            }

            Self::InvalidTemplate(e) => write!(f, "invalid grading template: {e}"),
            Self::DuplicateCourse(c) => write!(f, "this school already has a course {c}"),
            Self::CourseAlreadyOpen(c) => write!(f, "{c} already has its full question set"),
            Self::WrongSchoolCode => write!(f, "that school code is not recognised"),
            Self::Validation(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for AppError {}

impl From<TemplateError> for AppError {
    fn from(e: TemplateError) -> Self {
        Self::InvalidTemplate(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn below_pass_mark_reports_both_numbers() {
        let e = AppError::BelowPassMark {
            score: 40,
            required: 50,
        };
        let msg = e.to_string();
        assert!(msg.contains("40"), "{msg}");
        assert!(msg.contains("50"), "{msg}");
    }

    #[test]
    fn gap_names_the_uncovered_range() {
        let e = TemplateError::Gap {
            after: 69,
            before: 80,
        };
        assert_eq!(e.to_string(), "gap in the scale: nothing covers 70..=79");
    }

    #[test]
    fn template_error_converts_into_app_error() {
        let e: AppError = TemplateError::TooFewBands { count: 1 }.into();
        assert!(matches!(e, AppError::InvalidTemplate(_)));
        assert!(e.to_string().starts_with("invalid grading template:"));
    }

    #[test]
    fn wrong_school_names_both_schools() {
        let e = AppError::WrongSchool {
            id: "TCH-001".into(),
            belongs_to: SchoolCode::from_number(1111),
            used_at: SchoolCode::from_number(2222),
        };
        let msg = e.to_string();
        assert!(msg.contains("WEB3-1111"), "{msg}");
        assert!(msg.contains("WEB3-2222"), "{msg}");
    }
}
