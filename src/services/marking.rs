//! Clearing a student to graduate.
//!
//! Scoring is automatic; **graduation is a judgement the teacher makes** — and
//! one the program checks. Four conditions must all hold, and the fourth is the
//! one that matters most: a teacher who tries to graduate a student below the
//! pass mark is refused, and told the two numbers rather than "not allowed".

use crate::domain::ids::{CourseCode, SchoolCode, StudentId, TeacherId};
use crate::errors::AppError;
use crate::registry::Registry;

use super::ensure_course_owner;

/// Checks the student side of marking: at this school, enrolled, and sat.
fn ensure_examinable(
    reg: &Registry,
    school: SchoolCode,
    student: StudentId,
    course: &CourseCode,
) -> Result<u8, AppError> {
    reg.assert_student_at(student, school)?;

    let s = reg.school(school)?;
    if !s.student(student)?.is_enrolled_in(course) {
        return Err(AppError::NotEnrolled {
            student,
            course: course.clone(),
        });
    }
    s.live_score(student, course)
        .ok_or_else(|| AppError::NoAttempt {
            student,
            course: course.clone(),
        })
}

/// Marks a student as graduated in one course. Returns the score it was granted on.
pub fn mark_graduated(
    reg: &mut Registry,
    school: SchoolCode,
    teacher: TeacherId,
    student: StudentId,
    course: &CourseCode,
) -> Result<u8, AppError> {
    ensure_course_owner(reg, school, teacher, course)?;
    let score = ensure_examinable(reg, school, student, course)?;

    let s = reg.school(school)?;
    if s.is_graduated(student, course) {
        return Err(AppError::AlreadyGraduated {
            student,
            course: course.clone(),
        });
    }

    let required = s.course(course)?.grading.pass_mark();
    if score < required {
        return Err(AppError::BelowPassMark { score, required });
    }

    reg.school_mut(school)?.set_graduated(student, course);
    Ok(score)
}

/// Takes a graduation back. Same ownership rule as granting it.
pub fn revoke_graduation(
    reg: &mut Registry,
    school: SchoolCode,
    teacher: TeacherId,
    student: StudentId,
    course: &CourseCode,
) -> Result<(), AppError> {
    ensure_course_owner(reg, school, teacher, course)?;
    reg.assert_student_at(student, school)?;
    reg.school(school)?.student(student)?;

    if reg.school_mut(school)?.clear_graduated(student, course) {
        Ok(())
    } else {
        Err(AppError::NotGraduated {
            student,
            course: course.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::grade::Band;
    use crate::domain::people::Contact;
    use crate::services::school::{self, NewSchool};
    use crate::services::{assignment, enrollment, grading, registration};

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

    /// T1 teaches RUST, T2 teaches SOLIDITY, one student enrolled in both.
    fn fixture() -> (Registry, SchoolCode, TeacherId, TeacherId, StudentId) {
        let mut reg = Registry::seeded(91);
        let s = new_school(&mut reg);
        let t1 = registration::add_teacher(&mut reg, s, contact("Bola Ade")).expect("valid");
        let t2 = registration::add_teacher(&mut reg, s, contact("Chidi Eze")).expect("valid");
        assignment::assign(&mut reg, s, t1, &code("RUST")).expect("assigned");
        assignment::assign(&mut reg, s, t2, &code("SOLIDITY")).expect("assigned");

        let stu = registration::add_student(&mut reg, s, contact("Dami Ola")).expect("valid");
        enrollment::enroll(&mut reg, s, stu, &code("RUST")).expect("enrolled");
        enrollment::enroll(&mut reg, s, stu, &code("SOLIDITY")).expect("enrolled");
        (reg, s, t1, t2, stu)
    }

    fn record(reg: &mut Registry, s: SchoolCode, stu: StudentId, course: &str, score: u8) {
        reg.school_mut(s)
            .unwrap()
            .attempts_mut(stu, &code(course))
            .push(vec![], score);
    }

    // ---- the happy path ----

    #[test]
    fn a_passing_student_is_cleared_by_their_own_teacher() {
        let (mut reg, s, t1, _, stu) = fixture();
        record(&mut reg, s, stu, "RUST", 80);

        assert_eq!(mark_graduated(&mut reg, s, t1, stu, &code("RUST")), Ok(80));
        assert!(reg.school(s).unwrap().is_graduated(stu, &code("RUST")));
    }

    #[test]
    fn a_score_exactly_on_the_pass_mark_is_enough() {
        let (mut reg, s, t1, _, stu) = fixture();
        record(&mut reg, s, stu, "RUST", 50);
        assert_eq!(mark_graduated(&mut reg, s, t1, stu, &code("RUST")), Ok(50));
    }

    // ---- the pass-mark guard ----

    #[test]
    fn a_failing_student_cannot_be_graduated_and_the_error_carries_both_numbers() {
        let (mut reg, s, t1, _, stu) = fixture();
        record(&mut reg, s, stu, "RUST", 40);

        let got = mark_graduated(&mut reg, s, t1, stu, &code("RUST"));
        assert_eq!(
            got,
            Err(AppError::BelowPassMark {
                score: 40,
                required: 50
            })
        );

        let msg = got.unwrap_err().to_string();
        assert!(msg.contains("40") && msg.contains("50"), "{msg}");
        assert!(!reg.school(s).unwrap().is_graduated(stu, &code("RUST")));
    }

    #[test]
    fn one_point_below_the_bar_is_still_below_it() {
        let (mut reg, s, t1, _, stu) = fixture();
        record(&mut reg, s, stu, "RUST", 49);
        assert_eq!(
            mark_graduated(&mut reg, s, t1, stu, &code("RUST")),
            Err(AppError::BelowPassMark {
                score: 49,
                required: 50
            })
        );
    }

    #[test]
    fn the_guard_uses_the_courses_own_pass_mark_not_a_global_one() {
        let (mut reg, s, t1, _, stu) = fixture();
        record(&mut reg, s, stu, "RUST", 60);

        grading::update_template(
            &mut reg,
            s,
            t1,
            &code("RUST"),
            vec![
                Band::new('P', "Pass", 80, 100),
                Band::new('F', "Fail", 0, 79),
            ],
            80,
        )
        .expect("valid scale");

        assert_eq!(
            mark_graduated(&mut reg, s, t1, stu, &code("RUST")),
            Err(AppError::BelowPassMark {
                score: 60,
                required: 80
            })
        );
    }

    // ---- ownership ----

    #[test]
    fn a_teacher_cannot_graduate_a_student_in_someone_elses_course() {
        let (mut reg, s, _, t2, stu) = fixture();
        record(&mut reg, s, stu, "RUST", 90);

        assert_eq!(
            mark_graduated(&mut reg, s, t2, stu, &code("RUST")),
            Err(AppError::NotYourCourse {
                teacher: t2,
                course: code("RUST")
            })
        );
        assert!(!reg.school(s).unwrap().is_graduated(stu, &code("RUST")));
    }

    #[test]
    fn ownership_is_checked_before_the_score_is_even_looked_up() {
        // The student has no attempt at all; the refusal must still name the
        // permission problem rather than leaking that fact.
        let (mut reg, s, _, t2, stu) = fixture();
        assert_eq!(
            mark_graduated(&mut reg, s, t2, stu, &code("RUST")),
            Err(AppError::NotYourCourse {
                teacher: t2,
                course: code("RUST")
            })
        );
    }

    #[test]
    fn a_teacher_from_another_school_is_refused() {
        let mut reg = Registry::seeded(101);
        let a = new_school(&mut reg);
        let b = new_school(&mut reg);
        let outsider = registration::add_teacher(&mut reg, b, contact("Bola Ade")).expect("valid");
        assignment::assign(&mut reg, b, outsider, &code("RUST")).expect("assigned at b");

        let stu = registration::add_student(&mut reg, a, contact("Dami Ola")).expect("valid");
        enrollment::enroll(&mut reg, a, stu, &code("RUST")).expect("enrolled");
        record(&mut reg, a, stu, "RUST", 90);

        assert!(matches!(
            mark_graduated(&mut reg, a, outsider, stu, &code("RUST")),
            Err(AppError::WrongSchool { .. })
        ));
    }

    #[test]
    fn a_student_from_another_school_cannot_be_graduated_here() {
        let mut reg = Registry::seeded(101);
        let a = new_school(&mut reg);
        let b = new_school(&mut reg);
        let teacher = registration::add_teacher(&mut reg, a, contact("Bola Ade")).expect("valid");
        assignment::assign(&mut reg, a, teacher, &code("RUST")).expect("assigned");
        let outsider = registration::add_student(&mut reg, b, contact("Dami Ola")).expect("valid");

        assert!(matches!(
            mark_graduated(&mut reg, a, teacher, outsider, &code("RUST")),
            Err(AppError::WrongSchool { .. })
        ));
    }

    // ---- the other preconditions ----

    #[test]
    fn a_student_who_has_not_sat_the_quiz_cannot_be_graduated() {
        let (mut reg, s, t1, _, stu) = fixture();
        assert_eq!(
            mark_graduated(&mut reg, s, t1, stu, &code("RUST")),
            Err(AppError::NoAttempt {
                student: stu,
                course: code("RUST")
            })
        );
    }

    #[test]
    fn a_student_not_enrolled_cannot_be_graduated() {
        let (mut reg, s, t1, _, _) = fixture();
        let other = registration::add_student(&mut reg, s, contact("Emeka Nwosu")).expect("valid");

        assert_eq!(
            mark_graduated(&mut reg, s, t1, other, &code("RUST")),
            Err(AppError::NotEnrolled {
                student: other,
                course: code("RUST")
            })
        );
    }

    #[test]
    fn marking_twice_is_refused() {
        let (mut reg, s, t1, _, stu) = fixture();
        record(&mut reg, s, stu, "RUST", 80);
        mark_graduated(&mut reg, s, t1, stu, &code("RUST")).expect("first");

        assert_eq!(
            mark_graduated(&mut reg, s, t1, stu, &code("RUST")),
            Err(AppError::AlreadyGraduated {
                student: stu,
                course: code("RUST")
            })
        );
    }

    #[test]
    fn the_live_score_is_what_counts_not_the_best_one() {
        let (mut reg, s, t1, _, stu) = fixture();
        record(&mut reg, s, stu, "RUST", 90);
        record(&mut reg, s, stu, "RUST", 30); // a bad retake

        assert_eq!(
            mark_graduated(&mut reg, s, t1, stu, &code("RUST")),
            Err(AppError::BelowPassMark {
                score: 30,
                required: 50
            })
        );
    }

    // ---- revoking ----

    #[test]
    fn a_teacher_can_take_back_a_graduation_they_granted() {
        let (mut reg, s, t1, _, stu) = fixture();
        record(&mut reg, s, stu, "RUST", 80);
        mark_graduated(&mut reg, s, t1, stu, &code("RUST")).expect("granted");

        assert_eq!(
            revoke_graduation(&mut reg, s, t1, stu, &code("RUST")),
            Ok(())
        );
        assert!(!reg.school(s).unwrap().is_graduated(stu, &code("RUST")));
    }

    #[test]
    fn revoking_something_never_granted_is_refused() {
        let (mut reg, s, t1, _, stu) = fixture();
        assert_eq!(
            revoke_graduation(&mut reg, s, t1, stu, &code("RUST")),
            Err(AppError::NotGraduated {
                student: stu,
                course: code("RUST")
            })
        );
    }

    #[test]
    fn another_teacher_cannot_revoke_it() {
        let (mut reg, s, t1, t2, stu) = fixture();
        record(&mut reg, s, stu, "RUST", 80);
        mark_graduated(&mut reg, s, t1, stu, &code("RUST")).expect("granted");

        assert_eq!(
            revoke_graduation(&mut reg, s, t2, stu, &code("RUST")),
            Err(AppError::NotYourCourse {
                teacher: t2,
                course: code("RUST")
            })
        );
        assert!(reg.school(s).unwrap().is_graduated(stu, &code("RUST")));
    }

    #[test]
    fn revoking_names_an_unknown_student() {
        let (mut reg, s, t1, _, _) = fixture();
        let ghost = StudentId::from_number(99);
        assert_eq!(
            revoke_graduation(&mut reg, s, t1, ghost, &code("RUST")),
            Err(AppError::StudentNotFound(ghost))
        );
    }

    // ---- independence ----

    #[test]
    fn graduating_one_course_leaves_the_other_alone() {
        let (mut reg, s, t1, t2, stu) = fixture();
        record(&mut reg, s, stu, "RUST", 80);
        record(&mut reg, s, stu, "SOLIDITY", 80);

        mark_graduated(&mut reg, s, t1, stu, &code("RUST")).expect("granted");

        assert!(reg.school(s).unwrap().is_graduated(stu, &code("RUST")));
        assert!(!reg.school(s).unwrap().is_graduated(stu, &code("SOLIDITY")));

        mark_graduated(&mut reg, s, t2, stu, &code("SOLIDITY")).expect("granted");
        assert!(reg.school(s).unwrap().is_graduated(stu, &code("SOLIDITY")));
    }
}
