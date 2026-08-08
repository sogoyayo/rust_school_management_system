//! Use cases, and the only place business rules are enforced.
//!
//! Every function here is pure with respect to the outside world: it takes a
//! `&mut Registry`, returns a `Result`, and never touches a terminal. That is
//! what lets each rule be proven by a unit test in three lines instead of by
//! driving a menu.
//!
//! Each service re-checks its preconditions even when the CLI has already made
//! the bad path unreachable. A menu is a convenience; the service is the rule.

pub mod assignment;
pub mod enrollment;
pub mod grading;
pub mod marking;
pub mod quiz;
pub mod registration;
pub mod reporting;
pub mod school;

use crate::domain::ids::{CourseCode, SchoolCode, TeacherId};
use crate::domain::people::Contact;
use crate::domain::validation;
use crate::errors::AppError;
use crate::registry::Registry;

/// Lifts a field-validation message into an application error.
pub(crate) fn check(result: Result<(), String>) -> Result<(), AppError> {
    result.map_err(AppError::Validation)
}

/// Applied wherever a person is created, so a name means the same thing in
/// every portal.
pub(crate) fn validate_contact(c: &Contact) -> Result<(), AppError> {
    check(validation::person_name(&c.name))?;
    check(validation::email(&c.email))?;
    check(validation::phone(&c.phone))?;
    Ok(())
}

/// The permission check behind "a Rust teacher cannot touch Solidity".
///
/// Shared by grading and marking — the two things a teacher can do — so the
/// rule is written once and cannot drift between them. Note the order: an
/// outsider's ID is refused as [`AppError::WrongSchool`] before we ever ask
/// whether they teach the course, so a cross-tenant probe learns nothing about
/// what exists here.
pub(crate) fn ensure_course_owner(
    reg: &Registry,
    school: SchoolCode,
    teacher: TeacherId,
    course: &CourseCode,
) -> Result<(), AppError> {
    reg.assert_teacher_at(teacher, school)?;
    let s = reg.school(school)?;
    s.teacher(teacher)?;
    s.course(course)?;

    if s.teaches(teacher, course) {
        Ok(())
    } else {
        Err(AppError::NotYourCourse {
            teacher,
            course: course.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_wraps_a_message_verbatim() {
        assert_eq!(
            check(Err("too short".into())),
            Err(AppError::Validation("too short".into()))
        );
        assert_eq!(check(Ok(())), Ok(()));
    }

    #[test]
    fn a_good_contact_passes() {
        let c = Contact::new("Ada Obi", "ada@example.com", "08031234567");
        assert_eq!(validate_contact(&c), Ok(()));
    }

    #[test]
    fn each_contact_field_is_checked() {
        let bad_name = Contact::new("A", "ada@example.com", "08031234567");
        let bad_email = Contact::new("Ada Obi", "nope", "08031234567");
        let bad_phone = Contact::new("Ada Obi", "ada@example.com", "12");

        for c in [bad_name, bad_email, bad_phone] {
            assert!(
                matches!(validate_contact(&c), Err(AppError::Validation(_))),
                "{c:?}"
            );
        }
    }
}
