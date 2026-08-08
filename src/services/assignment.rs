//! Putting a teacher in charge of a course.
//!
//! The rule, in full: **a course has at most one teacher; a teacher may hold
//! any number of courses.** Handing a course to someone else therefore takes
//! two deliberate steps — unassign, then assign — so nobody loses a course by
//! accident.

use crate::domain::ids::{CourseCode, SchoolCode, TeacherId};
use crate::errors::AppError;
use crate::registry::Registry;

/// Puts `teacher` in charge of `course`.
pub fn assign(
    reg: &mut Registry,
    school: SchoolCode,
    teacher: TeacherId,
    course: &CourseCode,
) -> Result<(), AppError> {
    reg.assert_teacher_at(teacher, school)?;

    let s = reg.school(school)?;
    s.teacher(teacher)?;
    let existing = s.course(course)?.teacher;

    if let Some(held_by) = existing {
        return Err(AppError::CourseAlreadyAssigned {
            course: course.clone(),
            teacher: held_by,
        });
    }

    reg.school_mut(school)?.link_teacher(teacher, course);
    Ok(())
}

/// Frees a course, reporting who held it.
pub fn unassign(
    reg: &mut Registry,
    school: SchoolCode,
    course: &CourseCode,
) -> Result<TeacherId, AppError> {
    reg.school(school)?.course(course)?;
    reg.school_mut(school)?
        .unlink_teacher(course)
        .ok_or_else(|| AppError::CourseNotAssigned(course.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::people::Contact;
    use crate::services::registration;
    use crate::services::school::{self, NewSchool};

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

    /// A school with two teachers.
    fn fixture() -> (Registry, SchoolCode, TeacherId, TeacherId) {
        let mut reg = Registry::seeded(11);
        let s = new_school(&mut reg);
        let t1 = registration::add_teacher(&mut reg, s, contact("Bola Ade")).expect("valid");
        let t2 = registration::add_teacher(&mut reg, s, contact("Chidi Eze")).expect("valid");
        (reg, s, t1, t2)
    }

    // ---- the positive cases ----

    #[test]
    fn assigns_a_free_course() {
        let (mut reg, s, t1, _) = fixture();
        assert_eq!(assign(&mut reg, s, t1, &code("RUST")), Ok(()));

        let school = reg.school(s).unwrap();
        assert_eq!(school.course(&code("RUST")).unwrap().teacher, Some(t1));
        assert!(school.teaches(t1, &code("RUST")));
    }

    #[test]
    fn one_teacher_may_hold_several_courses() {
        let (mut reg, s, t1, _) = fixture();
        assert_eq!(assign(&mut reg, s, t1, &code("RUST")), Ok(()));
        assert_eq!(assign(&mut reg, s, t1, &code("SOLIDITY")), Ok(()));
        assert_eq!(assign(&mut reg, s, t1, &code("WEB3")), Ok(()));

        assert_eq!(reg.school(s).unwrap().courses_of(t1).len(), 3);
    }

    #[test]
    fn different_teachers_may_hold_different_courses() {
        let (mut reg, s, t1, t2) = fixture();
        assert_eq!(assign(&mut reg, s, t1, &code("RUST")), Ok(()));
        assert_eq!(assign(&mut reg, s, t2, &code("SOLIDITY")), Ok(()));

        let school = reg.school(s).unwrap();
        assert_eq!(school.courses_of(t1).len(), 1);
        assert_eq!(school.courses_of(t2).len(), 1);
    }

    // ---- the rule ----

    #[test]
    fn a_second_teacher_cannot_take_an_assigned_course() {
        let (mut reg, s, t1, t2) = fixture();
        assign(&mut reg, s, t1, &code("RUST")).expect("first assignment");

        assert_eq!(
            assign(&mut reg, s, t2, &code("RUST")),
            Err(AppError::CourseAlreadyAssigned {
                course: code("RUST"),
                teacher: t1
            })
        );
        assert_eq!(
            reg.school(s)
                .unwrap()
                .course(&code("RUST"))
                .unwrap()
                .teacher,
            Some(t1),
            "the refusal left the original assignment intact"
        );
    }

    #[test]
    fn reassigning_to_the_same_teacher_is_also_refused() {
        let (mut reg, s, t1, _) = fixture();
        assign(&mut reg, s, t1, &code("RUST")).expect("first assignment");
        assert!(matches!(
            assign(&mut reg, s, t1, &code("RUST")),
            Err(AppError::CourseAlreadyAssigned { .. })
        ));
    }

    #[test]
    fn unassigning_frees_the_course_for_someone_else() {
        let (mut reg, s, t1, t2) = fixture();
        assign(&mut reg, s, t1, &code("RUST")).expect("first assignment");

        assert_eq!(unassign(&mut reg, s, &code("RUST")), Ok(t1));
        assert_eq!(assign(&mut reg, s, t2, &code("RUST")), Ok(()));

        let school = reg.school(s).unwrap();
        assert_eq!(school.course(&code("RUST")).unwrap().teacher, Some(t2));
        assert!(
            school.courses_of(t1).is_empty(),
            "the index was updated too"
        );
        assert!(school.teaches(t2, &code("RUST")));
    }

    #[test]
    fn unassigning_a_free_course_is_refused() {
        let (mut reg, s, _, _) = fixture();
        assert_eq!(
            unassign(&mut reg, s, &code("RUST")),
            Err(AppError::CourseNotAssigned(code("RUST")))
        );
    }

    // ---- lookups and isolation ----

    #[test]
    fn an_unknown_course_is_refused() {
        let (mut reg, s, t1, _) = fixture();
        assert_eq!(
            assign(&mut reg, s, t1, &code("NOSUCH")),
            Err(AppError::CourseNotFound(code("NOSUCH")))
        );
        assert_eq!(
            unassign(&mut reg, s, &code("NOSUCH")),
            Err(AppError::CourseNotFound(code("NOSUCH")))
        );
    }

    #[test]
    fn an_unknown_teacher_is_refused() {
        let (mut reg, s, _, _) = fixture();
        let ghost = TeacherId::from_number(99);
        assert_eq!(
            assign(&mut reg, s, ghost, &code("RUST")),
            Err(AppError::TeacherNotFound(ghost))
        );
    }

    #[test]
    fn a_teacher_from_another_school_cannot_be_assigned() {
        let mut reg = Registry::seeded(21);
        let a = new_school(&mut reg);
        let b = new_school(&mut reg);
        let outsider = registration::add_teacher(&mut reg, b, contact("Bola Ade")).expect("valid");

        assert!(matches!(
            assign(&mut reg, a, outsider, &code("RUST")),
            Err(AppError::WrongSchool { .. })
        ));
        assert_eq!(
            reg.school(a)
                .unwrap()
                .course(&code("RUST"))
                .unwrap()
                .teacher,
            None
        );
    }

    #[test]
    fn assignments_in_one_school_do_not_affect_another() {
        let mut reg = Registry::seeded(21);
        let a = new_school(&mut reg);
        let b = new_school(&mut reg);
        let ta = registration::add_teacher(&mut reg, a, contact("Bola Ade")).expect("valid");
        let tb = registration::add_teacher(&mut reg, b, contact("Chidi Eze")).expect("valid");

        assign(&mut reg, a, ta, &code("RUST")).expect("valid");
        // The same course code is free at the other school.
        assert_eq!(assign(&mut reg, b, tb, &code("RUST")), Ok(()));

        assert_eq!(
            reg.school(a)
                .unwrap()
                .course(&code("RUST"))
                .unwrap()
                .teacher,
            Some(ta)
        );
        assert_eq!(
            reg.school(b)
                .unwrap()
                .course(&code("RUST"))
                .unwrap()
                .teacher,
            Some(tb)
        );
    }

    #[test]
    fn an_unknown_school_is_refused() {
        let (mut reg, _, t1, _) = fixture();
        let ghost = SchoolCode::from_number(4242);
        assert!(matches!(
            assign(&mut reg, ghost, t1, &code("RUST")),
            Err(AppError::WrongSchool { .. })
        ));
        assert_eq!(
            unassign(&mut reg, ghost, &code("RUST")),
            Err(AppError::SchoolNotFound(ghost))
        );
    }
}
