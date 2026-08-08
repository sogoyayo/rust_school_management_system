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

    fn course() -> CourseCode {
        CourseCode::new("RUST").expect("valid code")
    }

    /// Every variant must render something a person can act on.
    ///
    /// An unrendered arm is the easiest thing in this file to leave broken —
    /// it only ever runs on the unhappy path, which is exactly when the user
    /// most needs to be told something useful.
    #[test]
    fn every_error_renders_a_useful_message() {
        let teacher = TeacherId::from_number(1);
        let student = StudentId::from_number(2);
        let school = SchoolCode::from_number(1111);

        let all = vec![
            AppError::InputClosed,
            AppError::TooManyRetries {
                label: "name".into(),
                limit: 100,
            },
            AppError::SchoolNotFound(school),
            AppError::ManagerNotFound(ManagerId::from_number(1)),
            AppError::TeacherNotFound(teacher),
            AppError::StudentNotFound(student),
            AppError::CourseNotFound(course()),
            AppError::WrongSchool {
                id: "TCH-001".into(),
                belongs_to: school,
                used_at: SchoolCode::from_number(2222),
            },
            AppError::CourseAlreadyAssigned {
                course: course(),
                teacher,
            },
            AppError::CourseNotAssigned(course()),
            AppError::NotYourCourse {
                teacher,
                course: course(),
            },
            AppError::EnrollmentLimit { max: 2 },
            AppError::AlreadyEnrolled(course()),
            AppError::NotEnrolled {
                student,
                course: course(),
            },
            AppError::CourseNotOpen {
                course: course(),
                has: 4,
                needs: 10,
            },
            AppError::NoAttempt {
                student,
                course: course(),
            },
            AppError::BelowPassMark {
                score: 40,
                required: 50,
            },
            AppError::NotGraduated {
                student,
                course: course(),
            },
            AppError::AlreadyGraduated {
                student,
                course: course(),
            },
            AppError::InvalidTemplate(TemplateError::TooFewBands { count: 1 }),
            AppError::DuplicateCourse(course()),
            AppError::WrongSchoolCode,
            AppError::Validation("name must be 2-50 characters".into()),
        ];

        assert_eq!(
            all.len(),
            23,
            "a variant was added without a rendering test"
        );
        for e in all {
            let msg = e.to_string();
            assert!(msg.len() > 8, "{e:?} rendered as {msg:?}");
            assert!(!msg.contains('{'), "{e:?} left a format placeholder: {msg}");
            assert_eq!(msg.trim(), msg, "{e:?} has stray whitespace");
        }
    }

    #[test]
    fn every_template_error_renders_a_useful_message() {
        let all = vec![
            TemplateError::TooFewBands { count: 1 },
            TemplateError::InvertedBand {
                letter: 'A',
                min: 100,
                max: 50,
            },
            TemplateError::DuplicateLetter('A'),
            TemplateError::Gap {
                after: 69,
                before: 80,
            },
            TemplateError::Overlap {
                upper: 'A',
                lower: 'F',
                at: 50,
            },
            TemplateError::MissingFloor { lowest: 10 },
            TemplateError::MissingCeiling { highest: 90 },
            TemplateError::PassMarkOutOfRange(101),
            TemplateError::PassMarkOffBoundary {
                pass_mark: 75,
                band: 'A',
            },
        ];

        assert_eq!(all.len(), 9, "a variant was added without a rendering test");
        for e in all {
            let msg = e.to_string();
            assert!(msg.len() > 8, "{e:?} rendered as {msg:?}");
            assert!(!msg.contains('{'), "{e:?} left a format placeholder: {msg}");
        }
    }

    #[test]
    fn app_error_is_a_standard_error() {
        // So it composes with `?` and `Box<dyn Error>` in any caller.
        let boxed: Box<dyn std::error::Error> = Box::new(AppError::InputClosed);
        assert_eq!(boxed.to_string(), "input stream closed");
    }
}
