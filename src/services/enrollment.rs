//! Students taking courses.
//!
//! A student may hold **one or two** courses, never three, and only courses
//! that are finished being authored. Dropping a course erases its record — a
//! score and a graduation mark for a course you are no longer taking would be
//! inherited by a later re-enrolment nobody re-earned.

use crate::domain::ids::{CourseCode, SchoolCode, StudentId};
use crate::domain::people::MAX_ENROLMENTS;
use crate::errors::AppError;
use crate::registry::Registry;

pub fn enroll(
    reg: &mut Registry,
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

    let stu = s.student(student)?;
    if stu.is_enrolled_in(course) {
        return Err(AppError::AlreadyEnrolled(course.clone()));
    }
    if !stu.has_room() {
        return Err(AppError::EnrollmentLimit {
            max: MAX_ENROLMENTS,
        });
    }

    reg.school_mut(school)?
        .student_mut(student)?
        .add_enrolment(course.clone());
    Ok(())
}

pub fn drop(
    reg: &mut Registry,
    school: SchoolCode,
    student: StudentId,
    course: &CourseCode,
) -> Result<(), AppError> {
    reg.assert_student_at(student, school)?;
    reg.school(school)?.student(student)?;

    let s = reg.school_mut(school)?;
    if !s.student_mut(student)?.remove_enrolment(course) {
        return Err(AppError::NotEnrolled {
            student,
            course: course.clone(),
        });
    }
    s.forget_record(student, course);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::course::Course;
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

    fn fixture() -> (Registry, SchoolCode, StudentId) {
        let mut reg = Registry::seeded(31);
        let s = new_school(&mut reg);
        let stu = registration::add_student(&mut reg, s, contact("Chidi Eze")).expect("valid");
        (reg, s, stu)
    }

    // ---- the cap ----

    #[test]
    fn enrols_in_one_and_then_a_second_course() {
        let (mut reg, s, stu) = fixture();
        assert_eq!(enroll(&mut reg, s, stu, &code("RUST")), Ok(()));
        assert_eq!(enroll(&mut reg, s, stu, &code("SOLIDITY")), Ok(()));

        let held = reg
            .school(s)
            .unwrap()
            .student(stu)
            .unwrap()
            .enrolments()
            .to_vec();
        assert_eq!(held, vec![code("RUST"), code("SOLIDITY")]);
    }

    #[test]
    fn a_third_enrolment_is_refused() {
        let (mut reg, s, stu) = fixture();
        enroll(&mut reg, s, stu, &code("RUST")).expect("first");
        enroll(&mut reg, s, stu, &code("SOLIDITY")).expect("second");

        assert_eq!(
            enroll(&mut reg, s, stu, &code("WEB3")),
            Err(AppError::EnrollmentLimit { max: 2 })
        );
        assert_eq!(
            reg.school(s)
                .unwrap()
                .student(stu)
                .unwrap()
                .enrolments()
                .len(),
            2
        );
    }

    #[test]
    fn dropping_frees_a_slot_for_a_new_course() {
        let (mut reg, s, stu) = fixture();
        enroll(&mut reg, s, stu, &code("RUST")).expect("first");
        enroll(&mut reg, s, stu, &code("SOLIDITY")).expect("second");

        assert_eq!(drop(&mut reg, s, stu, &code("RUST")), Ok(()));
        assert_eq!(enroll(&mut reg, s, stu, &code("WEB3")), Ok(()));

        let held = reg
            .school(s)
            .unwrap()
            .student(stu)
            .unwrap()
            .enrolments()
            .to_vec();
        assert_eq!(held, vec![code("SOLIDITY"), code("WEB3")]);
    }

    #[test]
    fn the_same_course_cannot_be_taken_twice() {
        let (mut reg, s, stu) = fixture();
        enroll(&mut reg, s, stu, &code("RUST")).expect("first");
        assert_eq!(
            enroll(&mut reg, s, stu, &code("RUST")),
            Err(AppError::AlreadyEnrolled(code("RUST")))
        );
        assert_eq!(
            reg.school(s)
                .unwrap()
                .student(stu)
                .unwrap()
                .enrolments()
                .len(),
            1
        );
    }

    #[test]
    fn dropping_something_not_held_is_refused() {
        let (mut reg, s, stu) = fixture();
        assert_eq!(
            drop(&mut reg, s, stu, &code("RUST")),
            Err(AppError::NotEnrolled {
                student: stu,
                course: code("RUST")
            })
        );
    }

    // ---- draft courses ----

    #[test]
    fn a_draft_course_cannot_be_enrolled_in() {
        let (mut reg, s, stu) = fixture();
        let draft = code("DRAFT");
        reg.school_mut(s).unwrap().courses.insert(
            draft.clone(),
            Course::new(draft.clone(), "Half written", Vec::new()),
        );

        assert_eq!(
            enroll(&mut reg, s, stu, &draft),
            Err(AppError::CourseNotOpen {
                course: draft,
                has: 0,
                needs: 10
            })
        );
    }

    #[test]
    fn a_course_one_question_short_is_still_a_draft() {
        let (mut reg, s, stu) = fixture();
        let nearly = code("NEARLY");
        let full = reg
            .school(s)
            .unwrap()
            .course(&code("RUST"))
            .unwrap()
            .questions
            .clone();
        reg.school_mut(s).unwrap().courses.insert(
            nearly.clone(),
            Course::new(nearly.clone(), "Nearly there", full[..9].to_vec()),
        );

        assert_eq!(
            enroll(&mut reg, s, stu, &nearly),
            Err(AppError::CourseNotOpen {
                course: nearly,
                has: 9,
                needs: 10
            })
        );
    }

    // ---- dropping clears the record ----

    #[test]
    fn dropping_erases_attempts_and_any_graduation_mark() {
        let (mut reg, s, stu) = fixture();
        enroll(&mut reg, s, stu, &code("RUST")).expect("enrolled");

        let school = reg.school_mut(s).unwrap();
        school.attempts_mut(stu, &code("RUST")).push(vec![], 90);
        school.set_graduated(stu, &code("RUST"));

        drop(&mut reg, s, stu, &code("RUST")).expect("dropped");

        let school = reg.school(s).unwrap();
        assert!(school.attempts(stu, &code("RUST")).is_none());
        assert!(!school.is_graduated(stu, &code("RUST")));
    }

    #[test]
    fn dropping_one_course_leaves_the_other_record_alone() {
        let (mut reg, s, stu) = fixture();
        enroll(&mut reg, s, stu, &code("RUST")).expect("enrolled");
        enroll(&mut reg, s, stu, &code("SOLIDITY")).expect("enrolled");

        let school = reg.school_mut(s).unwrap();
        school.attempts_mut(stu, &code("RUST")).push(vec![], 90);
        school.attempts_mut(stu, &code("SOLIDITY")).push(vec![], 80);
        school.set_graduated(stu, &code("SOLIDITY"));

        drop(&mut reg, s, stu, &code("RUST")).expect("dropped");

        let school = reg.school(s).unwrap();
        assert_eq!(school.live_score(stu, &code("SOLIDITY")), Some(80));
        assert!(school.is_graduated(stu, &code("SOLIDITY")));
    }

    #[test]
    fn re_enrolling_after_a_drop_starts_from_nothing() {
        let (mut reg, s, stu) = fixture();
        enroll(&mut reg, s, stu, &code("RUST")).expect("enrolled");
        reg.school_mut(s)
            .unwrap()
            .attempts_mut(stu, &code("RUST"))
            .push(vec![], 90);

        drop(&mut reg, s, stu, &code("RUST")).expect("dropped");
        enroll(&mut reg, s, stu, &code("RUST")).expect("re-enrolled");

        assert_eq!(reg.school(s).unwrap().live_score(stu, &code("RUST")), None);
    }

    // ---- lookups and isolation ----

    #[test]
    fn an_unknown_course_or_student_is_refused() {
        let (mut reg, s, stu) = fixture();
        assert_eq!(
            enroll(&mut reg, s, stu, &code("NOSUCH")),
            Err(AppError::CourseNotFound(code("NOSUCH")))
        );

        let ghost = StudentId::from_number(99);
        assert_eq!(
            enroll(&mut reg, s, ghost, &code("RUST")),
            Err(AppError::StudentNotFound(ghost))
        );
        assert_eq!(
            drop(&mut reg, s, ghost, &code("RUST")),
            Err(AppError::StudentNotFound(ghost))
        );
    }

    #[test]
    fn a_student_from_another_school_cannot_enrol_here() {
        let mut reg = Registry::seeded(41);
        let a = new_school(&mut reg);
        let b = new_school(&mut reg);
        let outsider = registration::add_student(&mut reg, b, contact("Chidi Eze")).expect("valid");

        assert!(matches!(
            enroll(&mut reg, a, outsider, &code("RUST")),
            Err(AppError::WrongSchool { .. })
        ));
        assert!(matches!(
            drop(&mut reg, a, outsider, &code("RUST")),
            Err(AppError::WrongSchool { .. })
        ));
    }

    #[test]
    fn enrolments_are_independent_between_schools() {
        let mut reg = Registry::seeded(41);
        let a = new_school(&mut reg);
        let b = new_school(&mut reg);
        let sa = registration::add_student(&mut reg, a, contact("Chidi Eze")).expect("valid");
        let sb = registration::add_student(&mut reg, b, contact("Dami Ola")).expect("valid");

        enroll(&mut reg, a, sa, &code("RUST")).expect("valid");

        assert!(
            reg.school(a)
                .unwrap()
                .student(sa)
                .unwrap()
                .is_enrolled_in(&code("RUST"))
        );
        assert!(
            !reg.school(b)
                .unwrap()
                .student(sb)
                .unwrap()
                .is_enrolled_in(&code("RUST"))
        );
        assert!(reg.school(b).unwrap().roster(&code("RUST")).is_empty());
    }
}
