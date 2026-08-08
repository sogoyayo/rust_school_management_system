//! Turning domain values into text.
//!
//! Every function here is `-> String` with no I/O, so the layout can be checked
//! by eye in one place instead of being scattered through the portals.

use crate::domain::course::Course;
use crate::domain::grade::GradingTemplate;
use crate::registry::School;
use crate::services::reporting::{CourseResult, StudentReport};

pub const BANNER: &str = "\
+--------------------------------------------+
|      RUST SCHOOL MANAGEMENT SYSTEM         |
+--------------------------------------------+
";

pub fn rule(title: &str) -> String {
    format!(
        "\n-- {title} {}\n",
        "-".repeat(44_usize.saturating_sub(title.len()))
    )
}

/// `RUST — Rust Programming [open] teacher TCH-001`
pub fn course_line(course: &Course) -> String {
    let teacher = match course.teacher {
        Some(t) => t.to_string(),
        None => "unassigned".to_string(),
    };
    let state = if course.is_open() {
        format!("{} questions", course.questions.len())
    } else {
        format!("draft, {}/10 questions", course.questions.len())
    };
    format!(
        "{:<9} {:<28} {:<20} {}",
        course.code, course.title, state, teacher
    )
}

pub fn school_profile(school: &School) -> String {
    let mut s = String::new();
    s.push_str(&format!("  code      {}\n", school.code));
    s.push_str(&format!("  name      {}\n", school.name));
    s.push_str(&format!("  address   {}\n", school.address));
    s.push_str(&format!(
        "  manager   {} ({})\n",
        school.manager.contact.name, school.manager.id
    ));
    s.push_str(&format!(
        "  courses   {}   teachers {}   students {}\n",
        school.courses.len(),
        school.teachers.len(),
        school.students.len()
    ));
    s
}

pub fn grading_table(template: &GradingTemplate) -> String {
    let mut s = String::new();
    for band in template.bands() {
        s.push_str(&format!(
            "  {}  {:>3}-{:<3}  {}\n",
            band.letter, band.min, band.max, band.label
        ));
    }
    s.push_str(&format!("  pass mark: {}\n", template.pass_mark()));
    s
}

/// One line of a results table.
pub fn result_line(r: &CourseResult) -> String {
    let score = match (r.score, r.letter) {
        (Some(v), Some(l)) => format!("{v:>3} ({l})"),
        _ => "  - (-)".to_string(),
    };
    let standing = if r.graduated {
        "GRADUATED"
    } else if r.score.is_none() {
        "not sat"
    } else if r.passed {
        "passed, awaiting clearance"
    } else {
        "failed"
    };
    format!(
        "  {:<9} {:<10} attempts {:<3} pass {:<4} {}",
        r.course, score, r.attempts, r.pass_mark, standing
    )
}

pub fn student_report(report: &StudentReport) -> String {
    let mut s = format!("\n  {} ({})\n", report.name, report.student);
    for r in &report.results {
        s.push_str(&result_line(r));
        s.push('\n');
    }
    if report.graduated {
        s.push_str("\n  ** GRADUATED from this school **\n");
    } else {
        s.push_str("\n  Not yet graduated:\n");
        for reason in &report.outstanding {
            s.push_str(&format!("    - {reason}\n"));
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ids::{CourseCode, StudentId, TeacherId};
    use crate::seed;

    fn course() -> Course {
        seed::catalogue()
            .into_iter()
            .next()
            .expect("catalogue is not empty")
    }

    fn result(score: Option<u8>, graduated: bool) -> CourseResult {
        CourseResult {
            course: CourseCode::new("RUST").unwrap(),
            title: "Rust Programming".into(),
            teacher: Some(TeacherId::from_number(1)),
            attempts: if score.is_some() { 1 } else { 0 },
            score,
            best: score,
            letter: score.map(|v| if v >= 50 { 'E' } else { 'F' }),
            label: score.map(|_| "Pass".to_string()),
            pass_mark: 50,
            passed: score.is_some_and(|v| v >= 50),
            graduated,
        }
    }

    #[test]
    fn a_course_line_shows_code_title_and_assignment() {
        let mut c = course();
        assert!(course_line(&c).contains("unassigned"));

        c.teacher = Some(TeacherId::from_number(3));
        let line = course_line(&c);
        assert!(line.contains("RUST"), "{line}");
        assert!(line.contains("TCH-003"), "{line}");
        assert!(line.contains("10 questions"), "{line}");
    }

    #[test]
    fn a_draft_course_says_how_many_questions_are_missing() {
        let mut c = course();
        c.questions.truncate(4);
        assert!(course_line(&c).contains("draft, 4/10"));
    }

    #[test]
    fn the_grading_table_lists_every_band_and_the_pass_mark() {
        let table = grading_table(&GradingTemplate::default_scale());
        for letter in ['A', 'B', 'C', 'D', 'E', 'F'] {
            assert!(table.contains(letter), "{table}");
        }
        assert!(table.contains("90-100"), "{table}");
        assert!(table.contains("pass mark: 50"), "{table}");
    }

    #[test]
    fn a_result_line_distinguishes_the_four_standings() {
        assert!(result_line(&result(None, false)).contains("not sat"));
        assert!(result_line(&result(Some(40), false)).contains("failed"));
        assert!(result_line(&result(Some(60), false)).contains("awaiting clearance"));
        assert!(result_line(&result(Some(60), true)).contains("GRADUATED"));
    }

    #[test]
    fn a_graduated_report_says_so_and_lists_nothing_outstanding() {
        let report = StudentReport {
            student: StudentId::from_number(1),
            name: "Dami Ola".into(),
            results: vec![result(Some(80), true)],
            graduated: true,
            outstanding: vec![],
        };
        let text = student_report(&report);
        assert!(text.contains("Dami Ola (STU-001)"), "{text}");
        assert!(text.contains("GRADUATED from this school"), "{text}");
    }

    #[test]
    fn an_ungraduated_report_lists_every_reason() {
        let report = StudentReport {
            student: StudentId::from_number(1),
            name: "Dami Ola".into(),
            results: vec![result(Some(40), false)],
            graduated: false,
            outstanding: vec!["RUST — scored 40".into(), "WEB3 — quiz not sat yet".into()],
        };
        let text = student_report(&report);
        assert!(text.contains("Not yet graduated"), "{text}");
        assert!(text.contains("- RUST — scored 40"), "{text}");
        assert!(text.contains("- WEB3 — quiz not sat yet"), "{text}");
    }

    #[test]
    fn a_rule_is_padded_to_a_fixed_width_and_never_panics_on_a_long_title() {
        assert!(rule("Courses").contains("-- Courses ----"));
        let long = "x".repeat(80);
        assert!(rule(&long).contains(&long), "saturating_sub kept it safe");
    }
}
