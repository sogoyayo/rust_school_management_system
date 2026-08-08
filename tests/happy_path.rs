//! The whole system, front to back, through the public API.

mod common;

use common::*;
use rust_school_ms::domain::grade::Band;
use rust_school_ms::services::{grading, marking, reporting};

/// Two schools taken end to end at the same time, each producing a graduate,
/// neither able to see the other.
#[test]
fn two_schools_run_side_by_side_and_both_produce_a_graduate() {
    let (mut reg, a, b) = two_schools();

    // --- staffing ---
    let a_rust = teacher_for(&mut reg, a, "RUST", "Bola Ade");
    let a_sol = teacher_for(&mut reg, a, "SOLIDITY", "Chidi Eze");
    let b_rust = teacher_for(&mut reg, b, "RUST", "Femi Ojo");

    // The same course code is held by a different teacher at each school.
    assert_ne!(a_rust, b_rust);
    assert_eq!(
        reg.school(a)
            .unwrap()
            .course(&code("RUST"))
            .unwrap()
            .teacher,
        Some(a_rust)
    );
    assert_eq!(
        reg.school(b)
            .unwrap()
            .course(&code("RUST"))
            .unwrap()
            .teacher,
        Some(b_rust)
    );

    // --- enrolment ---
    let dami = student_in(&mut reg, a, "Dami Ola", &["RUST", "SOLIDITY"]);
    let gbenga = student_in(&mut reg, b, "Gbenga Alao", &["RUST"]);

    // --- quizzes ---
    assert_eq!(sit(&mut reg, a, dami, "RUST", 8).score, 80);
    assert_eq!(sit(&mut reg, a, dami, "SOLIDITY", 7).score, 70);
    assert_eq!(sit(&mut reg, b, gbenga, "RUST", 9).score, 90);

    // --- clearance ---
    assert_eq!(
        marking::mark_graduated(&mut reg, a, a_rust, dami, &code("RUST")),
        Ok(80)
    );

    // One course cleared is not enough.
    let report = reporting::student_report(&reg, a, dami).unwrap();
    assert!(!report.graduated);
    assert_eq!(report.outstanding.len(), 1);

    assert_eq!(
        marking::mark_graduated(&mut reg, a, a_sol, dami, &code("SOLIDITY")),
        Ok(70)
    );
    assert_eq!(
        marking::mark_graduated(&mut reg, b, b_rust, gbenga, &code("RUST")),
        Ok(90)
    );

    // --- both graduated, independently ---
    for (school, student) in [(a, dami), (b, gbenga)] {
        let report = reporting::student_report(&reg, school, student).unwrap();
        assert!(report.graduated, "{student} should have graduated");
        assert!(report.outstanding.is_empty());
    }

    // --- and neither school sees the other's people ---
    assert_eq!(reporting::school_roll(&reg, a).unwrap().len(), 1);
    assert_eq!(reporting::school_roll(&reg, b).unwrap().len(), 1);
}

/// A full recovery arc: fail, retake, graduate — then a rescale takes it away
/// and a second retake earns it back.
#[test]
fn a_student_fails_retakes_graduates_is_rescaled_out_and_recovers() {
    let (mut reg, s) = one_school();
    let teacher = teacher_for(&mut reg, s, "RUST", "Bola Ade");
    let student = student_in(&mut reg, s, "Dami Ola", &["RUST"]);

    // Fails the first sitting.
    let out = sit(&mut reg, s, student, "RUST", 4);
    assert_eq!((out.score, out.letter, out.passed), (40, 'F', false));
    assert_eq!(
        marking::mark_graduated(&mut reg, s, teacher, student, &code("RUST")),
        Err(rust_school_ms::errors::AppError::BelowPassMark {
            score: 40,
            required: 50
        })
    );

    // Retakes and passes.
    let out = sit(&mut reg, s, student, "RUST", 7);
    assert_eq!(
        (out.attempt_number, out.score, out.previous_score),
        (2, 70, Some(40))
    );
    assert_eq!(
        marking::mark_graduated(&mut reg, s, teacher, student, &code("RUST")),
        Ok(70)
    );
    assert!(
        reporting::student_report(&reg, s, student)
            .unwrap()
            .graduated
    );

    // The teacher raises the bar to 80; the graduation no longer holds.
    let outcome = grading::update_template(
        &mut reg,
        s,
        teacher,
        &code("RUST"),
        vec![
            Band::new('P', "Pass", 80, 100),
            Band::new('F', "Fail", 0, 79),
        ],
        80,
    )
    .expect("valid scale");

    assert_eq!(outcome.revoked, vec![student]);
    assert!(
        !reporting::student_report(&reg, s, student)
            .unwrap()
            .graduated
    );

    // The stored score never changed — only the scale that reads it.
    let result = reporting::course_result(&reg, s, student, &code("RUST")).unwrap();
    assert_eq!(result.score, Some(70));
    assert_eq!(result.letter, Some('F'), "70 is now a fail");
    assert_eq!(result.pass_mark, 80);

    // A third sitting clears the new bar.
    assert_eq!(sit(&mut reg, s, student, "RUST", 9).score, 90);
    assert_eq!(
        marking::mark_graduated(&mut reg, s, teacher, student, &code("RUST")),
        Ok(90)
    );
    assert!(
        reporting::student_report(&reg, s, student)
            .unwrap()
            .graduated
    );
}

/// One teacher may run several courses; a course may only have one teacher.
#[test]
fn one_teacher_can_carry_a_whole_school() {
    let (mut reg, s) = one_school();
    let teacher = teacher_for(&mut reg, s, "RUST", "Bola Ade");
    for course in ["SOLIDITY", "WEB3", "PROMPT", "WEB2"] {
        rust_school_ms::services::assignment::assign(&mut reg, s, teacher, &code(course))
            .expect("each course was free");
    }
    assert_eq!(reg.school(s).unwrap().courses_of(teacher).len(), 5);

    let student = student_in(&mut reg, s, "Dami Ola", &["RUST", "WEB3"]);
    sit(&mut reg, s, student, "RUST", 6);
    sit(&mut reg, s, student, "WEB3", 6);

    for course in ["RUST", "WEB3"] {
        marking::mark_graduated(&mut reg, s, teacher, student, &code(course))
            .expect("the same teacher clears both");
    }
    assert!(
        reporting::student_report(&reg, s, student)
            .unwrap()
            .graduated
    );
}

/// Self-registration with the school code reaches the same place as the
/// manager adding someone.
#[test]
fn self_registration_and_manager_registration_are_equivalent() {
    let (mut reg, s) = one_school();

    // "Self-registration": verify the code, then join.
    let verified = rust_school_ms::services::registration::verify_school_code(&reg, s)
        .expect("the code is real");
    let joined = rust_school_ms::services::registration::add_teacher(
        &mut reg,
        verified,
        contact("Bola Ade"),
    )
    .expect("valid");

    // Manager-added.
    let added =
        rust_school_ms::services::registration::add_teacher(&mut reg, s, contact("Chidi Eze"))
            .expect("valid");

    assert_eq!(reg.school_of_teacher(joined), Ok(s));
    assert_eq!(reg.school_of_teacher(added), Ok(s));
    assert_eq!(reg.school(s).unwrap().teachers.len(), 2);
}

/// The catalogue every school starts with actually works, course by course.
#[test]
fn every_seeded_course_can_be_taught_sat_and_passed() {
    let (mut reg, s) = one_school();
    let teacher =
        rust_school_ms::services::registration::add_teacher(&mut reg, s, contact("Bola Ade"))
            .expect("valid");

    for course in ["RUST", "SOLIDITY", "WEB3", "PROMPT", "WEB2"] {
        rust_school_ms::services::assignment::assign(&mut reg, s, teacher, &code(course))
            .expect("free");
        let student = student_in(&mut reg, s, "Dami Ola", &[course]);

        let out = sit(&mut reg, s, student, course, 10);
        assert_eq!(out.score, 100, "{course} did not mark its own answer key");
        assert_eq!(
            marking::mark_graduated(&mut reg, s, teacher, student, &code(course)),
            Ok(100)
        );
        assert!(
            reporting::student_report(&reg, s, student)
                .unwrap()
                .graduated,
            "{course}"
        );
    }
}
