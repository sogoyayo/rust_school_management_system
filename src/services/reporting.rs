//! Results, and who graduated.
//!
//! Nothing here is stored — every figure is computed from scores and clearances
//! at the moment it is asked for. A report can therefore never disagree with
//! the data behind it.
//!
//! School-level graduation is derived too: a student has graduated when they
//! hold at least one course and have been cleared in **every** course they
//! hold. When they have not, `outstanding` says exactly what is missing, so the
//! answer is never a bare "no".

use crate::domain::ids::{CourseCode, SchoolCode, StudentId, TeacherId};
use crate::errors::AppError;
use crate::registry::Registry;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CourseResult {
    pub course: CourseCode,
    pub title: String,
    pub teacher: Option<TeacherId>,
    pub attempts: usize,
    /// The live score — the latest sitting, not the best.
    pub score: Option<u8>,
    pub best: Option<u8>,
    pub letter: Option<char>,
    pub label: Option<String>,
    pub pass_mark: u8,
    pub passed: bool,
    pub graduated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudentReport {
    pub student: StudentId,
    pub name: String,
    pub results: Vec<CourseResult>,
    pub graduated: bool,
    /// One line per reason the student has not graduated. Empty once they have.
    pub outstanding: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RosterRow {
    pub student: StudentId,
    pub name: String,
    pub result: CourseResult,
}

/// One course's outcome for one student.
pub fn course_result(
    reg: &Registry,
    school: SchoolCode,
    student: StudentId,
    course: &CourseCode,
) -> Result<CourseResult, AppError> {
    let s = reg.school(school)?;
    let c = s.course(course)?;
    let log = s.attempts(student, course);

    let score = log.and_then(|l| l.live_score());
    let band = score.map(|v| c.grading.grade_for(v));

    Ok(CourseResult {
        course: course.clone(),
        title: c.title.clone(),
        teacher: c.teacher,
        attempts: log.map_or(0, |l| l.count()),
        score,
        best: log.and_then(|l| l.best_score()),
        letter: band.map(|b| b.letter),
        label: band.map(|b| b.label.to_string()),
        pass_mark: c.grading.pass_mark(),
        passed: score.is_some_and(|v| c.grading.passed(v)),
        graduated: s.is_graduated(student, course),
    })
}

/// A student's full standing.
pub fn student_report(
    reg: &Registry,
    school: SchoolCode,
    student: StudentId,
) -> Result<StudentReport, AppError> {
    reg.assert_student_at(student, school)?;
    let s = reg.school(school)?;
    let stu = s.student(student)?;

    let results = stu
        .enrolments()
        .iter()
        .map(|c| course_result(reg, school, student, c))
        .collect::<Result<Vec<_>, _>>()?;

    let mut outstanding = Vec::new();
    if results.is_empty() {
        outstanding.push("not enrolled in any course".to_string());
    }
    for r in &results {
        if r.graduated {
            continue;
        }
        outstanding.push(match r.score {
            None => format!("{} — quiz not sat yet", r.course),
            Some(v) if v < r.pass_mark => {
                format!(
                    "{} — scored {v}, below the pass mark of {}",
                    r.course, r.pass_mark
                )
            }
            Some(v) => format!(
                "{} — passed with {v}, awaiting the teacher's clearance",
                r.course
            ),
        });
    }

    Ok(StudentReport {
        student,
        name: stu.contact.name.clone(),
        graduated: !results.is_empty() && outstanding.is_empty(),
        results,
        outstanding,
    })
}

/// Every student at a school, in ID order.
pub fn school_roll(reg: &Registry, school: SchoolCode) -> Result<Vec<StudentReport>, AppError> {
    let ids: Vec<StudentId> = reg
        .school(school)?
        .students_sorted()
        .iter()
        .map(|s| s.id)
        .collect();
    ids.into_iter()
        .map(|id| student_report(reg, school, id))
        .collect()
}

/// Every student holding one course, in ID order.
pub fn course_results(
    reg: &Registry,
    school: SchoolCode,
    course: &CourseCode,
) -> Result<Vec<RosterRow>, AppError> {
    let s = reg.school(school)?;
    s.course(course)?;

    s.roster(course)
        .iter()
        .map(|stu| {
            Ok(RosterRow {
                student: stu.id,
                name: stu.contact.name.clone(),
                result: course_result(reg, school, stu.id, course)?,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::people::Contact;
    use crate::services::school::{self, NewSchool};
    use crate::services::{assignment, enrollment, marking, registration};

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
        let mut reg = Registry::seeded(111);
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

    // ---- one course ----

    #[test]
    fn a_course_not_yet_sat_reports_no_score() {
        let (reg, s, t1, _, stu) = fixture();
        let r = course_result(&reg, s, stu, &code("RUST")).expect("readable");

        assert_eq!(r.course, code("RUST"));
        assert_eq!(r.title, "Rust Programming");
        assert_eq!(r.teacher, Some(t1));
        assert_eq!(
            (r.attempts, r.score, r.best, r.letter),
            (0, None, None, None)
        );
        assert_eq!(r.pass_mark, 50);
        assert!(!r.passed);
        assert!(!r.graduated);
    }

    #[test]
    fn a_sat_course_reports_the_live_score_and_derived_grade() {
        let (mut reg, s, _, _, stu) = fixture();
        record(&mut reg, s, stu, "RUST", 80);

        let r = course_result(&reg, s, stu, &code("RUST")).expect("readable");
        assert_eq!((r.attempts, r.score, r.letter), (1, Some(80), Some('B')));
        assert_eq!(r.label.as_deref(), Some("Very good"));
        assert!(r.passed);
    }

    #[test]
    fn the_live_score_is_the_latest_and_best_is_reported_separately() {
        let (mut reg, s, _, _, stu) = fixture();
        record(&mut reg, s, stu, "RUST", 90);
        record(&mut reg, s, stu, "RUST", 40);

        let r = course_result(&reg, s, stu, &code("RUST")).expect("readable");
        assert_eq!((r.attempts, r.score, r.best), (2, Some(40), Some(90)));
        assert_eq!(r.letter, Some('F'));
        assert!(!r.passed);
    }

    // ---- a student's standing ----

    #[test]
    fn a_fresh_student_has_two_outstanding_items() {
        let (reg, s, _, _, stu) = fixture();
        let rep = student_report(&reg, s, stu).expect("readable");

        assert_eq!(rep.name, "Dami Ola");
        assert_eq!(rep.results.len(), 2);
        assert!(!rep.graduated);
        assert_eq!(rep.outstanding.len(), 2);
        assert!(
            rep.outstanding.iter().all(|o| o.contains("not sat")),
            "{:?}",
            rep.outstanding
        );
    }

    #[test]
    fn outstanding_distinguishes_failing_from_awaiting_clearance() {
        let (mut reg, s, _, _, stu) = fixture();
        record(&mut reg, s, stu, "RUST", 40);
        record(&mut reg, s, stu, "SOLIDITY", 80);

        let rep = student_report(&reg, s, stu).expect("readable");
        let joined = rep.outstanding.join("\n");

        assert!(
            joined.contains("RUST — scored 40, below the pass mark of 50"),
            "{joined}"
        );
        assert!(
            joined.contains("SOLIDITY — passed with 80, awaiting"),
            "{joined}"
        );
    }

    #[test]
    fn a_student_graduates_only_when_cleared_in_every_enrolled_course() {
        let (mut reg, s, t1, t2, stu) = fixture();
        record(&mut reg, s, stu, "RUST", 80);
        record(&mut reg, s, stu, "SOLIDITY", 80);

        marking::mark_graduated(&mut reg, s, t1, stu, &code("RUST")).expect("cleared");
        let rep = student_report(&reg, s, stu).expect("readable");
        assert!(!rep.graduated, "one course still outstanding");
        assert_eq!(rep.outstanding.len(), 1);

        marking::mark_graduated(&mut reg, s, t2, stu, &code("SOLIDITY")).expect("cleared");
        let rep = student_report(&reg, s, stu).expect("readable");
        assert!(rep.graduated);
        assert!(rep.outstanding.is_empty());
    }

    #[test]
    fn revoking_a_clearance_takes_the_graduation_back() {
        let (mut reg, s, t1, t2, stu) = fixture();
        record(&mut reg, s, stu, "RUST", 80);
        record(&mut reg, s, stu, "SOLIDITY", 80);
        marking::mark_graduated(&mut reg, s, t1, stu, &code("RUST")).expect("cleared");
        marking::mark_graduated(&mut reg, s, t2, stu, &code("SOLIDITY")).expect("cleared");
        assert!(student_report(&reg, s, stu).unwrap().graduated);

        marking::revoke_graduation(&mut reg, s, t1, stu, &code("RUST")).expect("revoked");
        assert!(!student_report(&reg, s, stu).unwrap().graduated);
    }

    #[test]
    fn a_student_with_no_enrolments_has_not_graduated() {
        let (mut reg, s, _, _, _) = fixture();
        let idle = registration::add_student(&mut reg, s, contact("Emeka Nwosu")).expect("valid");

        let rep = student_report(&reg, s, idle).expect("readable");
        assert!(
            !rep.graduated,
            "graduating by taking nothing is not a loophole"
        );
        assert_eq!(
            rep.outstanding,
            vec!["not enrolled in any course".to_string()]
        );
    }

    #[test]
    fn a_single_course_student_graduates_on_that_one_course() {
        let (mut reg, s, t1, _, _) = fixture();
        let solo = registration::add_student(&mut reg, s, contact("Emeka Nwosu")).expect("valid");
        enrollment::enroll(&mut reg, s, solo, &code("RUST")).expect("enrolled");
        record(&mut reg, s, solo, "RUST", 70);
        marking::mark_graduated(&mut reg, s, t1, solo, &code("RUST")).expect("cleared");

        assert!(student_report(&reg, s, solo).unwrap().graduated);
    }

    // ---- listings ----

    #[test]
    fn the_school_roll_covers_every_student_in_id_order() {
        let (mut reg, s, _, _, stu) = fixture();
        let second = registration::add_student(&mut reg, s, contact("Emeka Nwosu")).expect("valid");

        let roll = school_roll(&reg, s).expect("readable");
        assert_eq!(
            roll.iter().map(|r| r.student).collect::<Vec<_>>(),
            vec![stu, second]
        );
    }

    #[test]
    fn course_results_list_only_the_enrolled_students() {
        let (mut reg, s, _, _, stu) = fixture();
        let other = registration::add_student(&mut reg, s, contact("Emeka Nwosu")).expect("valid");
        enrollment::enroll(&mut reg, s, other, &code("WEB3")).expect("enrolled");
        record(&mut reg, s, stu, "RUST", 70);

        let rows = course_results(&reg, s, &code("RUST")).expect("readable");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].student, stu);
        assert_eq!(rows[0].name, "Dami Ola");
        assert_eq!(rows[0].result.score, Some(70));

        assert!(
            course_results(&reg, s, &code("PROMPT"))
                .expect("readable")
                .is_empty()
        );
    }

    // ---- errors and isolation ----

    #[test]
    fn unknown_students_and_courses_are_refused() {
        let (reg, s, _, _, stu) = fixture();
        let ghost = StudentId::from_number(99);

        assert_eq!(
            student_report(&reg, s, ghost).err(),
            Some(AppError::StudentNotFound(ghost))
        );
        assert_eq!(
            course_result(&reg, s, stu, &code("NOSUCH")).err(),
            Some(AppError::CourseNotFound(code("NOSUCH")))
        );
        assert_eq!(
            course_results(&reg, s, &code("NOSUCH")).err(),
            Some(AppError::CourseNotFound(code("NOSUCH")))
        );
    }

    #[test]
    fn a_report_cannot_be_pulled_across_a_school_boundary() {
        let mut reg = Registry::seeded(121);
        let a = new_school(&mut reg);
        let b = new_school(&mut reg);
        let outsider = registration::add_student(&mut reg, b, contact("Dami Ola")).expect("valid");

        assert!(matches!(
            student_report(&reg, a, outsider),
            Err(AppError::WrongSchool { .. })
        ));
    }

    #[test]
    fn each_schools_roll_contains_only_its_own_students() {
        let mut reg = Registry::seeded(121);
        let a = new_school(&mut reg);
        let b = new_school(&mut reg);
        registration::add_student(&mut reg, a, contact("Dami Ola")).expect("valid");
        registration::add_student(&mut reg, b, contact("Emeka Nwosu")).expect("valid");
        registration::add_student(&mut reg, b, contact("Femi Ojo")).expect("valid");

        assert_eq!(school_roll(&reg, a).unwrap().len(), 1);
        assert_eq!(school_roll(&reg, b).unwrap().len(), 2);
    }
}
