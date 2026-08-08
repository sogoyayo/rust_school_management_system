//! Editing a course's grading scale.
//!
//! Owned by the teacher assigned to the course — not the manager, not another
//! teacher. Two things make this the most consequential operation in the
//! program:
//!
//! 1. Grades are derived, so a saved template **re-grades the whole course
//!    instantly**, history included. There is no migration step and no window
//!    in which a stored grade disagrees with the scale that produced it.
//! 2. Raising the pass mark can strand students who were already cleared to
//!    graduate. Rather than leave a graduate sitting below the bar, the save
//!    revokes exactly those clearances and reports whose — silently invalid
//!    state is not an option, and neither is failing to mention it.

use crate::domain::course::POINTS_PER_QUESTION;
use crate::domain::grade::{Band, GradingTemplate};
use crate::domain::ids::{CourseCode, SchoolCode, StudentId, TeacherId};
use crate::errors::AppError;
use crate::registry::Registry;

use super::ensure_course_owner;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateOutcome {
    pub pass_mark: u8,
    /// Students whose graduation this edit took away.
    pub revoked: Vec<StudentId>,
    /// Advisory: bands no score can land in at this question count.
    pub unreachable: Vec<char>,
}

/// Replaces a course's grading scale.
pub fn update_template(
    reg: &mut Registry,
    school: SchoolCode,
    teacher: TeacherId,
    course: &CourseCode,
    bands: Vec<Band>,
    pass_mark: u16,
) -> Result<TemplateOutcome, AppError> {
    ensure_course_owner(reg, school, teacher, course)?;

    // Build and validate before touching anything, so a rejected scale leaves
    // the course exactly as it was.
    let template = GradingTemplate::new(bands, pass_mark)?;
    let new_pass_mark = template.pass_mark();
    let unreachable = template.unreachable_bands(POINTS_PER_QUESTION);

    let s = reg.school_mut(school)?;
    s.course_mut(course)?.grading = template;

    // Anyone already cleared who no longer meets the bar loses it.
    let revoked: Vec<StudentId> = s
        .graduates_of(course)
        .into_iter()
        .filter(|&id| {
            s.live_score(id, course)
                .is_none_or(|score| score < new_pass_mark)
        })
        .collect();
    for &id in &revoked {
        s.clear_graduated(id, course);
    }

    Ok(TemplateOutcome {
        pass_mark: new_pass_mark,
        revoked,
        unreachable,
    })
}

/// Reads a course's scale. Open to anyone who can see the course — the manager
/// views templates, only the assigned teacher edits them.
pub fn template<'a>(
    reg: &'a Registry,
    school: SchoolCode,
    course: &CourseCode,
) -> Result<&'a GradingTemplate, AppError> {
    Ok(&reg.school(school)?.course(course)?.grading)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::people::Contact;
    use crate::errors::TemplateError;
    use crate::services::school::{self, NewSchool};
    use crate::services::{assignment, enrollment, registration};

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

    fn bands(spec: &[(char, u8, u8)]) -> Vec<Band> {
        spec.iter()
            .map(|&(l, min, max)| Band::new(l, "band", min, max))
            .collect()
    }

    /// T1 teaches RUST, T2 teaches SOLIDITY.
    fn fixture() -> (Registry, SchoolCode, TeacherId, TeacherId) {
        let mut reg = Registry::seeded(71);
        let s = new_school(&mut reg);
        let t1 = registration::add_teacher(&mut reg, s, contact("Bola Ade")).expect("valid");
        let t2 = registration::add_teacher(&mut reg, s, contact("Chidi Eze")).expect("valid");
        assignment::assign(&mut reg, s, t1, &code("RUST")).expect("assigned");
        assignment::assign(&mut reg, s, t2, &code("SOLIDITY")).expect("assigned");
        (reg, s, t1, t2)
    }

    /// Enrols a student in RUST with a recorded score.
    fn student_scoring(reg: &mut Registry, s: SchoolCode, name: &str, score: u8) -> StudentId {
        let id = registration::add_student(reg, s, contact(name)).expect("valid");
        enrollment::enroll(reg, s, id, &code("RUST")).expect("enrolled");
        reg.school_mut(s)
            .unwrap()
            .attempts_mut(id, &code("RUST"))
            .push(vec![], score);
        id
    }

    // ---- ownership ----

    #[test]
    fn the_assigned_teacher_may_edit_their_own_course() {
        let (mut reg, s, t1, _) = fixture();
        let out = update_template(
            &mut reg,
            s,
            t1,
            &code("RUST"),
            bands(&[('P', 60, 100), ('F', 0, 59)]),
            60,
        )
        .expect("valid scale");

        assert_eq!(out.pass_mark, 60);
        assert_eq!(template(&reg, s, &code("RUST")).unwrap().pass_mark(), 60);
    }

    #[test]
    fn a_teacher_cannot_edit_another_teachers_course() {
        let (mut reg, s, _, t2) = fixture();
        let got = update_template(
            &mut reg,
            s,
            t2,
            &code("RUST"),
            bands(&[('P', 60, 100), ('F', 0, 59)]),
            60,
        );

        assert_eq!(
            got,
            Err(AppError::NotYourCourse {
                teacher: t2,
                course: code("RUST")
            })
        );
        assert_eq!(
            template(&reg, s, &code("RUST")).unwrap().pass_mark(),
            50,
            "the refusal left the original scale in place"
        );
    }

    #[test]
    fn a_teacher_cannot_edit_an_unassigned_course() {
        let (mut reg, s, t1, _) = fixture();
        assert_eq!(
            update_template(
                &mut reg,
                s,
                t1,
                &code("WEB3"),
                bands(&[('P', 60, 100), ('F', 0, 59)]),
                60
            ),
            Err(AppError::NotYourCourse {
                teacher: t1,
                course: code("WEB3")
            })
        );
    }

    #[test]
    fn a_teacher_from_another_school_is_refused() {
        let mut reg = Registry::seeded(81);
        let a = new_school(&mut reg);
        let b = new_school(&mut reg);
        let outsider = registration::add_teacher(&mut reg, b, contact("Bola Ade")).expect("valid");
        assignment::assign(&mut reg, b, outsider, &code("RUST")).expect("assigned at b");

        assert!(matches!(
            update_template(
                &mut reg,
                a,
                outsider,
                &code("RUST"),
                bands(&[('P', 60, 100), ('F', 0, 59)]),
                60
            ),
            Err(AppError::WrongSchool { .. })
        ));
    }

    // ---- validation is enforced through the service, not just the type ----

    #[test]
    fn a_scale_with_a_gap_is_refused_and_names_the_gap() {
        let (mut reg, s, t1, _) = fixture();
        let got = update_template(
            &mut reg,
            s,
            t1,
            &code("RUST"),
            bands(&[('A', 80, 100), ('F', 0, 69)]),
            80,
        );

        assert_eq!(
            got,
            Err(AppError::InvalidTemplate(TemplateError::Gap {
                after: 69,
                before: 80
            }))
        );
        assert!(got.unwrap_err().to_string().contains("70..=79"));
        assert_eq!(template(&reg, s, &code("RUST")).unwrap().pass_mark(), 50);
    }

    #[test]
    fn overlapping_bands_and_bad_pass_marks_are_refused() {
        let (mut reg, s, t1, _) = fixture();
        let rust = code("RUST");

        assert!(matches!(
            update_template(
                &mut reg,
                s,
                t1,
                &rust,
                bands(&[('A', 50, 100), ('F', 0, 60)]),
                50
            ),
            Err(AppError::InvalidTemplate(TemplateError::Overlap { .. }))
        ));
        assert!(matches!(
            update_template(
                &mut reg,
                s,
                t1,
                &rust,
                bands(&[('A', 50, 100), ('F', 0, 49)]),
                101
            ),
            Err(AppError::InvalidTemplate(
                TemplateError::PassMarkOutOfRange(101)
            ))
        ));
        assert!(matches!(
            update_template(
                &mut reg,
                s,
                t1,
                &rust,
                bands(&[('A', 50, 100), ('F', 0, 49)]),
                75
            ),
            Err(AppError::InvalidTemplate(
                TemplateError::PassMarkOffBoundary { .. }
            ))
        ));
        assert!(matches!(
            update_template(&mut reg, s, t1, &rust, bands(&[('A', 0, 100)]), 0),
            Err(AppError::InvalidTemplate(TemplateError::TooFewBands {
                count: 1
            }))
        ));
    }

    // ---- derived grades re-grade history ----

    #[test]
    fn editing_the_scale_re_grades_existing_attempts() {
        let (mut reg, s, t1, _) = fixture();
        let stu = student_scoring(&mut reg, s, "Chidi Eze", 70);

        assert_eq!(
            template(&reg, s, &code("RUST"))
                .unwrap()
                .grade_for(70)
                .letter,
            'C'
        );

        update_template(
            &mut reg,
            s,
            t1,
            &code("RUST"),
            bands(&[('P', 70, 100), ('F', 0, 69)]),
            70,
        )
        .expect("valid scale");

        // Same stored score, different letter — nothing was migrated.
        assert_eq!(
            reg.school(s).unwrap().live_score(stu, &code("RUST")),
            Some(70)
        );
        assert_eq!(
            template(&reg, s, &code("RUST"))
                .unwrap()
                .grade_for(70)
                .letter,
            'P'
        );
    }

    // ---- graduation revalidation ----

    #[test]
    fn raising_the_pass_mark_revokes_exactly_the_students_who_no_longer_qualify() {
        let (mut reg, s, t1, _) = fixture();
        let low = student_scoring(&mut reg, s, "Chidi Eze", 60);
        let high = student_scoring(&mut reg, s, "Dami Ola", 90);
        for id in [low, high] {
            reg.school_mut(s).unwrap().set_graduated(id, &code("RUST"));
        }

        let out = update_template(
            &mut reg,
            s,
            t1,
            &code("RUST"),
            bands(&[('P', 80, 100), ('F', 0, 79)]),
            80,
        )
        .expect("valid scale");

        assert_eq!(out.revoked, vec![low]);
        assert!(!reg.school(s).unwrap().is_graduated(low, &code("RUST")));
        assert!(reg.school(s).unwrap().is_graduated(high, &code("RUST")));
    }

    #[test]
    fn lowering_the_pass_mark_revokes_nobody() {
        let (mut reg, s, t1, _) = fixture();
        let stu = student_scoring(&mut reg, s, "Chidi Eze", 60);
        reg.school_mut(s).unwrap().set_graduated(stu, &code("RUST"));

        let out = update_template(
            &mut reg,
            s,
            t1,
            &code("RUST"),
            bands(&[('P', 30, 100), ('F', 0, 29)]),
            30,
        )
        .expect("valid scale");

        assert!(out.revoked.is_empty());
        assert!(reg.school(s).unwrap().is_graduated(stu, &code("RUST")));
    }

    #[test]
    fn revocation_does_not_reach_into_another_course() {
        let (mut reg, s, t1, t2) = fixture();
        let stu = registration::add_student(&mut reg, s, contact("Chidi Eze")).expect("valid");
        enrollment::enroll(&mut reg, s, stu, &code("RUST")).expect("enrolled");
        enrollment::enroll(&mut reg, s, stu, &code("SOLIDITY")).expect("enrolled");

        let school = reg.school_mut(s).unwrap();
        school.attempts_mut(stu, &code("RUST")).push(vec![], 60);
        school.attempts_mut(stu, &code("SOLIDITY")).push(vec![], 60);
        school.set_graduated(stu, &code("RUST"));
        school.set_graduated(stu, &code("SOLIDITY"));

        update_template(
            &mut reg,
            s,
            t1,
            &code("RUST"),
            bands(&[('P', 90, 100), ('F', 0, 89)]),
            90,
        )
        .expect("valid scale");

        assert!(!reg.school(s).unwrap().is_graduated(stu, &code("RUST")));
        assert!(
            reg.school(s).unwrap().is_graduated(stu, &code("SOLIDITY")),
            "t2's course was untouched"
        );
        assert_eq!(
            template(&reg, s, &code("SOLIDITY")).unwrap().pass_mark(),
            50,
            "and so was its scale"
        );
        let _ = t2;
    }

    #[test]
    fn a_graduation_without_a_score_is_revoked_too() {
        // Defensive: a clearance with no attempt behind it cannot survive a
        // revalidation, whatever the new pass mark is.
        let (mut reg, s, t1, _) = fixture();
        let stu = registration::add_student(&mut reg, s, contact("Chidi Eze")).expect("valid");
        enrollment::enroll(&mut reg, s, stu, &code("RUST")).expect("enrolled");
        reg.school_mut(s).unwrap().set_graduated(stu, &code("RUST"));

        let out = update_template(
            &mut reg,
            s,
            t1,
            &code("RUST"),
            bands(&[('P', 60, 100), ('F', 0, 59)]),
            60,
        )
        .expect("valid scale");

        assert_eq!(out.revoked, vec![stu]);
    }

    // ---- advisory warning ----

    #[test]
    fn an_unreachable_band_is_reported_but_saved() {
        let (mut reg, s, t1, _) = fixture();
        let out = update_template(
            &mut reg,
            s,
            t1,
            &code("RUST"),
            bands(&[('A', 50, 100), ('D', 45, 49), ('F', 0, 44)]),
            50,
        )
        .expect("structurally valid");

        assert_eq!(out.unreachable, vec!['D']);
        assert_eq!(template(&reg, s, &code("RUST")).unwrap().bands().len(), 3);
    }

    #[test]
    fn a_ten_point_aligned_scale_warns_about_nothing() {
        let (mut reg, s, t1, _) = fixture();
        let out = update_template(
            &mut reg,
            s,
            t1,
            &code("RUST"),
            bands(&[('P', 60, 100), ('F', 0, 59)]),
            60,
        )
        .expect("valid");
        assert!(out.unreachable.is_empty());
    }

    // ---- reading ----

    #[test]
    fn the_default_scale_is_readable_before_any_edit() {
        let (reg, s, _, _) = fixture();
        let t = template(&reg, s, &code("RUST")).expect("readable");
        assert_eq!(t.pass_mark(), 50);
        assert_eq!(t.bands().len(), 6);
    }

    #[test]
    fn reading_an_unknown_course_is_refused() {
        let (reg, s, _, _) = fixture();
        assert_eq!(
            template(&reg, s, &code("NOSUCH")).err(),
            Some(AppError::CourseNotFound(code("NOSUCH")))
        );
    }
}
