//! Every rule, refused through the front door.
//!
//! The unit tests prove each service refuses in isolation. These prove the same
//! refusals survive a fully built-up school — and, just as importantly, that a
//! refusal leaves nothing half-changed behind it.

mod common;

use common::*;
use rust_school_ms::domain::course::Course;
use rust_school_ms::domain::grade::Band;
use rust_school_ms::errors::{AppError, TemplateError};
use rust_school_ms::services::{
    assignment, enrollment, grading, marking, quiz, registration, reporting, school,
};

// ---- a course has at most one teacher ----

#[test]
fn a_taken_course_cannot_be_handed_to_a_second_teacher() {
    let (mut reg, s) = one_school();
    let first = teacher_for(&mut reg, s, "RUST", "Bola Ade");
    let second = registration::add_teacher(&mut reg, s, contact("Chidi Eze")).expect("valid");

    assert_eq!(
        assignment::assign(&mut reg, s, second, &code("RUST")),
        Err(AppError::CourseAlreadyAssigned {
            course: code("RUST"),
            teacher: first
        })
    );
    assert_eq!(
        reg.school(s)
            .unwrap()
            .course(&code("RUST"))
            .unwrap()
            .teacher,
        Some(first)
    );
    assert!(reg.school(s).unwrap().courses_of(second).is_empty());
}

#[test]
fn unassigning_first_is_the_only_way_to_hand_a_course_over() {
    let (mut reg, s) = one_school();
    let first = teacher_for(&mut reg, s, "RUST", "Bola Ade");
    let second = registration::add_teacher(&mut reg, s, contact("Chidi Eze")).expect("valid");

    assert_eq!(assignment::unassign(&mut reg, s, &code("RUST")), Ok(first));
    assert_eq!(
        assignment::assign(&mut reg, s, second, &code("RUST")),
        Ok(())
    );
    assert!(reg.school(s).unwrap().courses_of(first).is_empty());
    assert!(reg.school(s).unwrap().teaches(second, &code("RUST")));
}

// ---- a student holds at most two courses ----

#[test]
fn a_third_enrolment_is_refused_and_leaves_the_first_two_alone() {
    let (mut reg, s) = one_school();
    let student = student_in(&mut reg, s, "Dami Ola", &["RUST", "SOLIDITY"]);

    assert_eq!(
        enrollment::enroll(&mut reg, s, student, &code("WEB3")),
        Err(AppError::EnrollmentLimit { max: 2 })
    );
    assert_eq!(
        reg.school(s)
            .unwrap()
            .student(student)
            .unwrap()
            .enrolments(),
        &[code("RUST"), code("SOLIDITY")]
    );
}

#[test]
fn a_draft_course_admits_nobody_and_examines_nobody() {
    let (mut reg, s) = one_school();
    school::create_course(&mut reg, s, code("GO"), "Go Basics", Vec::new()).expect("draft created");
    let student = student_in(&mut reg, s, "Dami Ola", &[]);

    assert_eq!(
        enrollment::enroll(&mut reg, s, student, &code("GO")),
        Err(AppError::CourseNotOpen {
            course: code("GO"),
            has: 0,
            needs: 10
        })
    );
    assert!(matches!(
        quiz::eligibility(&reg, s, student, &code("GO")),
        Err(AppError::CourseNotOpen { .. })
    ));
}

#[test]
fn a_course_becomes_usable_once_it_has_a_full_question_set() {
    let (mut reg, s) = one_school();
    let questions = reg
        .school(s)
        .unwrap()
        .course(&code("RUST"))
        .unwrap()
        .questions
        .clone();
    school::create_course(&mut reg, s, code("GO"), "Go Basics", questions).expect("created");

    let student = student_in(&mut reg, s, "Dami Ola", &["GO"]);
    assert_eq!(sit(&mut reg, s, student, "GO", 10).score, 100);
}

// ---- only the assigned teacher ----

#[test]
fn a_teacher_cannot_grade_or_rescale_a_course_they_do_not_hold() {
    let (mut reg, s) = one_school();
    let rust = teacher_for(&mut reg, s, "RUST", "Bola Ade");
    let solidity = teacher_for(&mut reg, s, "SOLIDITY", "Chidi Eze");
    let student = student_in(&mut reg, s, "Dami Ola", &["RUST"]);
    sit(&mut reg, s, student, "RUST", 9);

    // The Solidity teacher cannot touch Rust.
    assert_eq!(
        marking::mark_graduated(&mut reg, s, solidity, student, &code("RUST")),
        Err(AppError::NotYourCourse {
            teacher: solidity,
            course: code("RUST")
        })
    );
    assert_eq!(
        grading::update_template(
            &mut reg,
            s,
            solidity,
            &code("RUST"),
            vec![
                Band::new('P', "Pass", 90, 100),
                Band::new('F', "Fail", 0, 89)
            ],
            90,
        ),
        Err(AppError::NotYourCourse {
            teacher: solidity,
            course: code("RUST")
        })
    );

    // Nothing changed, and the real owner still can.
    assert_eq!(
        grading::template(&reg, s, &code("RUST"))
            .unwrap()
            .pass_mark(),
        50
    );
    assert!(!reg.school(s).unwrap().is_graduated(student, &code("RUST")));
    assert_eq!(
        marking::mark_graduated(&mut reg, s, rust, student, &code("RUST")),
        Ok(90)
    );
}

#[test]
fn losing_a_course_immediately_ends_the_right_to_grade_it() {
    let (mut reg, s) = one_school();
    let teacher = teacher_for(&mut reg, s, "RUST", "Bola Ade");
    let student = student_in(&mut reg, s, "Dami Ola", &["RUST"]);
    sit(&mut reg, s, student, "RUST", 9);

    assignment::unassign(&mut reg, s, &code("RUST")).expect("freed");

    assert_eq!(
        marking::mark_graduated(&mut reg, s, teacher, student, &code("RUST")),
        Err(AppError::NotYourCourse {
            teacher,
            course: code("RUST")
        })
    );
}

// ---- the pass mark ----

#[test]
fn a_student_below_the_pass_mark_cannot_be_graduated() {
    let (mut reg, s) = one_school();
    let teacher = teacher_for(&mut reg, s, "RUST", "Bola Ade");
    let student = student_in(&mut reg, s, "Dami Ola", &["RUST"]);
    sit(&mut reg, s, student, "RUST", 4);

    let got = marking::mark_graduated(&mut reg, s, teacher, student, &code("RUST"));
    assert_eq!(
        got,
        Err(AppError::BelowPassMark {
            score: 40,
            required: 50
        })
    );

    let message = got.unwrap_err().to_string();
    assert!(
        message.contains("40") && message.contains("50"),
        "{message}"
    );
    assert!(
        !reporting::student_report(&reg, s, student)
            .unwrap()
            .graduated
    );
}

#[test]
fn a_student_who_never_sat_the_quiz_cannot_be_graduated() {
    let (mut reg, s) = one_school();
    let teacher = teacher_for(&mut reg, s, "RUST", "Bola Ade");
    let student = student_in(&mut reg, s, "Dami Ola", &["RUST"]);

    assert_eq!(
        marking::mark_graduated(&mut reg, s, teacher, student, &code("RUST")),
        Err(AppError::NoAttempt {
            student,
            course: code("RUST")
        })
    );
}

#[test]
fn a_student_not_enrolled_cannot_be_graduated_or_examined() {
    let (mut reg, s) = one_school();
    let teacher = teacher_for(&mut reg, s, "RUST", "Bola Ade");
    let student = student_in(&mut reg, s, "Dami Ola", &["SOLIDITY"]);

    assert_eq!(
        marking::mark_graduated(&mut reg, s, teacher, student, &code("RUST")),
        Err(AppError::NotEnrolled {
            student,
            course: code("RUST")
        })
    );
    assert!(matches!(
        try_sit(&mut reg, s, student, "RUST", 10),
        Err(AppError::NotEnrolled { .. })
    ));
}

// ---- retakes ----

#[test]
fn a_failed_retake_costs_a_graduation_already_held() {
    let (mut reg, s) = one_school();
    let teacher = teacher_for(&mut reg, s, "RUST", "Bola Ade");
    let student = student_in(&mut reg, s, "Dami Ola", &["RUST"]);

    sit(&mut reg, s, student, "RUST", 9);
    marking::mark_graduated(&mut reg, s, teacher, student, &code("RUST")).expect("cleared");
    assert!(
        reporting::student_report(&reg, s, student)
            .unwrap()
            .graduated
    );

    let out = sit(&mut reg, s, student, "RUST", 2);
    assert!(out.graduation_revoked);
    assert_eq!(out.score, 20);
    assert_eq!(out.best_score, 90);
    assert!(
        !reporting::student_report(&reg, s, student)
            .unwrap()
            .graduated
    );
}

#[test]
fn dropping_a_course_erases_its_score_and_graduation() {
    let (mut reg, s) = one_school();
    let teacher = teacher_for(&mut reg, s, "RUST", "Bola Ade");
    let student = student_in(&mut reg, s, "Dami Ola", &["RUST", "SOLIDITY"]);
    sit(&mut reg, s, student, "RUST", 9);
    marking::mark_graduated(&mut reg, s, teacher, student, &code("RUST")).expect("cleared");

    enrollment::drop(&mut reg, s, student, &code("RUST")).expect("dropped");

    assert!(
        reg.school(s)
            .unwrap()
            .attempts(student, &code("RUST"))
            .is_none()
    );
    assert!(!reg.school(s).unwrap().is_graduated(student, &code("RUST")));

    // Re-enrolling starts from nothing.
    enrollment::enroll(&mut reg, s, student, &code("RUST")).expect("re-enrolled");
    assert_eq!(
        marking::mark_graduated(&mut reg, s, teacher, student, &code("RUST")),
        Err(AppError::NoAttempt {
            student,
            course: code("RUST")
        })
    );
}

// ---- grading scales ----

#[test]
fn a_malformed_scale_is_refused_and_the_old_one_survives() {
    let (mut reg, s) = one_school();
    let teacher = teacher_for(&mut reg, s, "RUST", "Bola Ade");

    let cases: Vec<(&str, Vec<Band>, u16, TemplateError)> = vec![
        (
            "a gap",
            vec![
                Band::new('A', "Top", 80, 100),
                Band::new('F', "Fail", 0, 69),
            ],
            80,
            TemplateError::Gap {
                after: 69,
                before: 80,
            },
        ),
        (
            "an overlap",
            vec![
                Band::new('A', "Top", 50, 100),
                Band::new('F', "Fail", 0, 60),
            ],
            50,
            TemplateError::Overlap {
                upper: 'A',
                lower: 'F',
                at: 50,
            },
        ),
        (
            "no floor",
            vec![
                Band::new('A', "Top", 50, 100),
                Band::new('F', "Fail", 10, 49),
            ],
            50,
            TemplateError::MissingFloor { lowest: 10 },
        ),
        (
            "no ceiling",
            vec![Band::new('A', "Top", 50, 90), Band::new('F', "Fail", 0, 49)],
            50,
            TemplateError::MissingCeiling { highest: 90 },
        ),
        (
            "a pass mark off the boundary",
            vec![
                Band::new('A', "Top", 50, 100),
                Band::new('F', "Fail", 0, 49),
            ],
            75,
            TemplateError::PassMarkOffBoundary {
                pass_mark: 75,
                band: 'A',
            },
        ),
        (
            "a pass mark past 100",
            vec![
                Band::new('A', "Top", 50, 100),
                Band::new('F', "Fail", 0, 49),
            ],
            101,
            TemplateError::PassMarkOutOfRange(101),
        ),
    ];

    for (name, bands, pass_mark, expected) in cases {
        let got = grading::update_template(&mut reg, s, teacher, &code("RUST"), bands, pass_mark);
        assert_eq!(
            got,
            Err(AppError::InvalidTemplate(expected)),
            "{name} was accepted"
        );
        assert_eq!(
            grading::template(&reg, s, &code("RUST"))
                .unwrap()
                .pass_mark(),
            50,
            "{name} disturbed the existing scale"
        );
    }
}

#[test]
fn rescaling_revokes_only_the_students_who_no_longer_qualify() {
    let (mut reg, s) = one_school();
    let teacher = teacher_for(&mut reg, s, "RUST", "Bola Ade");

    let weak = student_in(&mut reg, s, "Dami Ola", &["RUST"]);
    let strong = student_in(&mut reg, s, "Emeka Nwosu", &["RUST"]);
    sit(&mut reg, s, weak, "RUST", 6);
    sit(&mut reg, s, strong, "RUST", 10);
    for id in [weak, strong] {
        marking::mark_graduated(&mut reg, s, teacher, id, &code("RUST")).expect("cleared");
    }

    let outcome = grading::update_template(
        &mut reg,
        s,
        teacher,
        &code("RUST"),
        vec![
            Band::new('P', "Pass", 90, 100),
            Band::new('F', "Fail", 0, 89),
        ],
        90,
    )
    .expect("valid scale");

    assert_eq!(outcome.revoked, vec![weak]);
    assert!(!reporting::student_report(&reg, s, weak).unwrap().graduated);
    assert!(
        reporting::student_report(&reg, s, strong)
            .unwrap()
            .graduated
    );
}

// ---- graduation is all-or-nothing ----

#[test]
fn graduating_needs_every_enrolled_course_cleared() {
    let (mut reg, s) = one_school();
    let rust = teacher_for(&mut reg, s, "RUST", "Bola Ade");
    let solidity = teacher_for(&mut reg, s, "SOLIDITY", "Chidi Eze");
    let student = student_in(&mut reg, s, "Dami Ola", &["RUST", "SOLIDITY"]);

    sit(&mut reg, s, student, "RUST", 8);
    sit(&mut reg, s, student, "SOLIDITY", 8);
    marking::mark_graduated(&mut reg, s, rust, student, &code("RUST")).expect("cleared");

    let report = reporting::student_report(&reg, s, student).unwrap();
    assert!(!report.graduated);
    assert_eq!(report.outstanding.len(), 1);
    assert!(
        report.outstanding[0].contains("SOLIDITY"),
        "{:?}",
        report.outstanding
    );

    marking::mark_graduated(&mut reg, s, solidity, student, &code("SOLIDITY")).expect("cleared");
    assert!(
        reporting::student_report(&reg, s, student)
            .unwrap()
            .graduated
    );
}

#[test]
fn enrolling_in_nothing_is_not_a_shortcut_to_graduating() {
    let (mut reg, s) = one_school();
    let student = student_in(&mut reg, s, "Dami Ola", &[]);

    let report = reporting::student_report(&reg, s, student).unwrap();
    assert!(!report.graduated);
    assert_eq!(
        report.outstanding,
        vec!["not enrolled in any course".to_string()]
    );
}

// ---- authoring ----

#[test]
fn a_duplicate_course_code_is_refused_within_a_school() {
    let (mut reg, s) = one_school();
    let questions = reg
        .school(s)
        .unwrap()
        .course(&code("RUST"))
        .unwrap()
        .questions
        .clone();

    assert_eq!(
        school::create_course(&mut reg, s, code("RUST"), "Impostor", questions),
        Err(AppError::DuplicateCourse(code("RUST")))
    );
    assert_eq!(
        reg.school(s).unwrap().course(&code("RUST")).unwrap().title,
        "Rust Programming"
    );
    assert_eq!(reg.school(s).unwrap().courses.len(), 5);
}

#[test]
fn bad_details_are_refused_wherever_a_person_or_school_is_created() {
    let (mut reg, s) = one_school();

    for bad in [
        Contact2("A", "ada@example.com", "08031234567"),
        Contact2("Ada Obi", "not-an-email", "08031234567"),
        Contact2("Ada Obi", "ada@example.com", "123"),
    ] {
        let c = rust_school_ms::domain::people::Contact::new(bad.0, bad.1, bad.2);
        assert!(matches!(
            registration::add_teacher(&mut reg, s, c.clone()),
            Err(AppError::Validation(_))
        ));
        assert!(matches!(
            registration::add_student(&mut reg, s, c),
            Err(AppError::Validation(_))
        ));
    }
    assert!(reg.school(s).unwrap().teachers.is_empty());
    assert!(reg.school(s).unwrap().students.is_empty());
}

struct Contact2(&'static str, &'static str, &'static str);

#[test]
fn an_unknown_school_code_is_refused_at_registration() {
    let (reg, _) = one_school();
    let ghost = rust_school_ms::domain::ids::SchoolCode::from_number(1);

    assert_eq!(
        registration::verify_school_code(&reg, ghost),
        Err(AppError::WrongSchoolCode)
    );
}

#[test]
fn a_course_kept_as_a_draft_stays_out_of_every_listing_that_matters() {
    let (mut reg, s) = one_school();
    school::create_course(&mut reg, s, code("GO"), "Go Basics", Vec::new()).expect("draft");

    let school = reg.school(s).unwrap();
    assert_eq!(school.courses.len(), 6);
    assert!(!school.course(&code("GO")).unwrap().is_open());

    // It exists as a Course, but cannot be examined.
    let draft: &Course = school.course(&code("GO")).unwrap();
    assert_eq!(draft.questions.len(), 0);
    assert_eq!(draft.score(&[]), 0);
}
