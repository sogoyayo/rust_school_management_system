//! Fixture builders shared by the integration tests.
//!
//! These use only the public API — no reaching into `pub(crate)` storage — so
//! the tests exercise the same path the CLI does. A test that wants a student
//! with a score of 70 makes them sit a real quiz and answer seven questions
//! correctly.

// Each test binary uses a different subset of these.
#![allow(dead_code)]

use rust_school_ms::domain::ids::{CourseCode, SchoolCode, StudentId, TeacherId};
use rust_school_ms::domain::people::Contact;
use rust_school_ms::domain::question::{Answer, QuestionKind};
use rust_school_ms::errors::AppError;
use rust_school_ms::registry::Registry;
use rust_school_ms::services::quiz::QuizOutcome;
use rust_school_ms::services::school::NewSchool;
use rust_school_ms::services::{enrollment, quiz, registration, school};

pub fn code(s: &str) -> CourseCode {
    CourseCode::new(s).expect("valid course code")
}

pub fn contact(name: &str) -> Contact {
    Contact::new(name, "person@example.com", "08031234567")
}

pub fn new_school(reg: &mut Registry, name: &str) -> SchoolCode {
    school::create(
        reg,
        NewSchool {
            name: name.into(),
            address: "12 Admiralty Way, Lekki".into(),
            owner: contact("Ada Obi"),
        },
    )
    .expect("valid school")
    .code
}

/// A registry holding one school, with the standard catalogue seeded.
pub fn one_school() -> (Registry, SchoolCode) {
    let mut reg = Registry::seeded(2026);
    let s = new_school(&mut reg, "Web3 Academy");
    (reg, s)
}

/// Two independent schools, for proving isolation.
pub fn two_schools() -> (Registry, SchoolCode, SchoolCode) {
    let mut reg = Registry::seeded(4242);
    let a = new_school(&mut reg, "Web3 Academy");
    let b = new_school(&mut reg, "Chain Institute");
    (reg, a, b)
}

pub fn teacher_for(reg: &mut Registry, school: SchoolCode, course: &str, name: &str) -> TeacherId {
    let id = registration::add_teacher(reg, school, contact(name)).expect("valid teacher");
    rust_school_ms::services::assignment::assign(reg, school, id, &code(course))
        .expect("course was free");
    id
}

pub fn student_in(
    reg: &mut Registry,
    school: SchoolCode,
    name: &str,
    courses: &[&str],
) -> StudentId {
    let id = registration::add_student(reg, school, contact(name)).expect("valid student");
    for c in courses {
        enrollment::enroll(reg, school, id, &code(c)).expect("enrolled");
    }
    id
}

/// A paper for `course` with exactly `right` of its questions answered
/// correctly and the rest deliberately wrong.
pub fn answers_for(
    reg: &Registry,
    school: SchoolCode,
    course: &CourseCode,
    right: usize,
) -> Vec<Answer> {
    reg.school(school)
        .expect("school exists")
        .course(course)
        .expect("course exists")
        .questions
        .iter()
        .enumerate()
        .map(|(i, q)| match (&q.kind, i < right) {
            (QuestionKind::MultipleChoice { correct, .. }, true) => Answer::Choice(*correct),
            (QuestionKind::MultipleChoice { correct, .. }, false) => Answer::Choice(correct + 50),
            (QuestionKind::TrueFalse { correct }, true) => Answer::Bool(*correct),
            (QuestionKind::TrueFalse { correct }, false) => Answer::Bool(!correct),
            (QuestionKind::FillInGap { accepted }, true) => Answer::Text(accepted[0].to_string()),
            (QuestionKind::FillInGap { .. }, false) => Answer::Text("definitely wrong".into()),
        })
        .collect()
}

/// Sits a real quiz, scoring `right * 10`.
pub fn sit(
    reg: &mut Registry,
    school: SchoolCode,
    student: StudentId,
    course: &str,
    right: usize,
) -> QuizOutcome {
    let c = code(course);
    let answers = answers_for(reg, school, &c, right);
    quiz::submit(reg, school, student, &c, answers).expect("submitted")
}

/// Sits a quiz expecting to be refused.
pub fn try_sit(
    reg: &mut Registry,
    school: SchoolCode,
    student: StudentId,
    course: &str,
    right: usize,
) -> Result<QuizOutcome, AppError> {
    let c = code(course);
    let answers = answers_for(reg, school, &c, right);
    quiz::submit(reg, school, student, &c, answers)
}
