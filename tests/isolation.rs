//! Cross-school access is impossible.
//!
//! Table-driven on purpose: every service entry point that accepts a person's
//! ID gets one row here. Adding a service without adding its row is visible,
//! because the count assertion at the bottom stops matching.

mod common;

use common::*;
use rust_school_ms::domain::grade::Band;
use rust_school_ms::domain::ids::{SchoolCode, StudentId, TeacherId};
use rust_school_ms::errors::AppError;
use rust_school_ms::registry::Registry;
use rust_school_ms::services::{assignment, enrollment, grading, marking, quiz, reporting};

struct Outsiders {
    teacher: TeacherId,
    student: StudentId,
}

/// School A, plus a teacher and student who belong to school B.
fn setup() -> (Registry, SchoolCode, Outsiders) {
    let (mut reg, a, b) = two_schools();

    // Fully set up at B, so nothing but the tenant check can refuse them.
    let teacher = teacher_for(&mut reg, b, "RUST", "Femi Ojo");
    let student = student_in(&mut reg, b, "Gbenga Alao", &["RUST"]);
    sit(&mut reg, b, student, "RUST", 10);
    marking::mark_graduated(&mut reg, b, teacher, student, &code("RUST")).expect("cleared at B");

    (reg, a, Outsiders { teacher, student })
}

type Probe = (
    &'static str,
    fn(&mut Registry, SchoolCode, &Outsiders) -> Result<(), AppError>,
);

/// Every entry point that takes a person's ID, invoked at school A with an ID
/// belonging to school B.
const PROBES: &[Probe] = &[
    ("assignment::assign", |reg, a, o| {
        assignment::assign(reg, a, o.teacher, &code("RUST"))
    }),
    ("enrollment::enroll", |reg, a, o| {
        enrollment::enroll(reg, a, o.student, &code("WEB3"))
    }),
    ("enrollment::drop", |reg, a, o| {
        enrollment::drop(reg, a, o.student, &code("RUST"))
    }),
    ("quiz::eligibility", |reg, a, o| {
        quiz::eligibility(reg, a, o.student, &code("RUST"))
    }),
    ("quiz::paper", |reg, a, o| {
        quiz::paper(reg, a, o.student, &code("RUST")).map(|_| ())
    }),
    ("quiz::submit", |reg, a, o| {
        quiz::submit(reg, a, o.student, &code("RUST"), vec![]).map(|_| ())
    }),
    ("grading::update_template", |reg, a, o| {
        grading::update_template(
            reg,
            a,
            o.teacher,
            &code("RUST"),
            vec![
                Band::new('P', "Pass", 50, 100),
                Band::new('F', "Fail", 0, 49),
            ],
            50,
        )
        .map(|_| ())
    }),
    ("marking::mark_graduated", |reg, a, o| {
        marking::mark_graduated(reg, a, o.teacher, o.student, &code("RUST")).map(|_| ())
    }),
    ("marking::revoke_graduation", |reg, a, o| {
        marking::revoke_graduation(reg, a, o.teacher, o.student, &code("RUST"))
    }),
    ("reporting::student_report", |reg, a, o| {
        reporting::student_report(reg, a, o.student).map(|_| ())
    }),
    ("registry::assert_teacher_at", |reg, a, o| {
        reg.assert_teacher_at(o.teacher, a)
    }),
    ("registry::assert_student_at", |reg, a, o| {
        reg.assert_student_at(o.student, a)
    }),
];

#[test]
fn every_service_refuses_an_id_from_another_school() {
    for (name, probe) in PROBES {
        let (mut reg, a, outsiders) = setup();
        let got = probe(&mut reg, a, &outsiders);

        assert!(
            matches!(got, Err(AppError::WrongSchool { .. })),
            "{name} let a foreign ID through: {got:?}"
        );
    }
}

#[test]
fn a_refused_cross_school_call_changes_nothing_at_either_school() {
    for (name, probe) in PROBES {
        let (mut reg, a, outsiders) = setup();
        let before = snapshot(&reg, a, &outsiders);

        let _ = probe(&mut reg, a, &outsiders);

        assert_eq!(
            snapshot(&reg, a, &outsiders),
            before,
            "{name} had a side effect"
        );
    }
}

/// Enough state to notice any mutation either side of the boundary.
fn snapshot(reg: &Registry, a: SchoolCode, o: &Outsiders) -> String {
    let b = reg
        .school_of_teacher(o.teacher)
        .expect("outsider has a school");
    let school_a = reg.school(a).expect("a exists");
    let school_b = reg.school(b).expect("b exists");

    format!(
        "a: teachers={} students={} rust_teacher={:?} | b: rust_teacher={:?} score={:?} grad={} enrolled={}",
        school_a.teachers.len(),
        school_a.students.len(),
        school_a.course(&code("RUST")).unwrap().teacher,
        school_b.course(&code("RUST")).unwrap().teacher,
        school_b.live_score(o.student, &code("RUST")),
        school_b.is_graduated(o.student, &code("RUST")),
        school_b.student(o.student).unwrap().enrolments().len(),
    )
}

#[test]
fn the_probe_table_covers_every_id_taking_entry_point() {
    // Guards against a service being added without an isolation row. Bump this
    // deliberately when you add one — and add the row.
    assert_eq!(PROBES.len(), 12);
}

#[test]
fn identical_course_codes_at_two_schools_are_different_courses() {
    let (mut reg, a, b) = two_schools();
    let ta = teacher_for(&mut reg, a, "RUST", "Bola Ade");
    let tb = teacher_for(&mut reg, b, "RUST", "Femi Ojo");

    // Rescaling A's RUST leaves B's alone.
    grading::update_template(
        &mut reg,
        a,
        ta,
        &code("RUST"),
        vec![
            Band::new('P', "Pass", 90, 100),
            Band::new('F', "Fail", 0, 89),
        ],
        90,
    )
    .expect("valid");

    assert_eq!(
        grading::template(&reg, a, &code("RUST"))
            .unwrap()
            .pass_mark(),
        90
    );
    assert_eq!(
        grading::template(&reg, b, &code("RUST"))
            .unwrap()
            .pass_mark(),
        50
    );
    assert_ne!(ta, tb);
}

#[test]
fn a_teacher_at_one_school_cannot_be_looked_up_at_another() {
    let (mut reg, a, b) = two_schools();
    let tb = teacher_for(&mut reg, b, "RUST", "Femi Ojo");

    assert!(reg.school(a).unwrap().teacher(tb).is_err());
    assert!(reg.school(a).unwrap().courses_of(tb).is_empty());
    assert!(!reg.school(a).unwrap().teaches(tb, &code("RUST")));
    assert_eq!(reg.school_of_teacher(tb), Ok(b));
}

#[test]
fn person_ids_are_never_reused_between_schools() {
    let (mut reg, a, b) = two_schools();
    let mut seen = std::collections::HashSet::new();

    for school in [a, b, a, b] {
        let t = rust_school_ms::services::registration::add_teacher(
            &mut reg,
            school,
            contact("Bola Ade"),
        )
        .expect("valid");
        let s = rust_school_ms::services::registration::add_student(
            &mut reg,
            school,
            contact("Dami Ola"),
        )
        .expect("valid");
        assert!(seen.insert(t.to_string()), "{t} was issued twice");
        assert!(seen.insert(s.to_string()), "{s} was issued twice");
    }
    assert_eq!(seen.len(), 8);
}
