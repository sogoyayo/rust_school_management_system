//! The three role portals, plus the prompts they share.

pub mod manager;
pub mod student;
pub mod teacher;

use std::io::{BufRead, Write};

use crate::cli::{Term, say};
use crate::domain::ids::{CourseCode, StudentId, TeacherId};
use crate::domain::people::Contact;
use crate::domain::validation;
use crate::errors::AppError;
use crate::registry::School;

/// Collects a person's details. Used by all three registration routes so a
/// teacher and a student are asked for exactly the same things.
pub(crate) fn ask_contact<R: BufRead, W: Write>(
    term: &mut Term<R, W>,
) -> Result<Contact, AppError> {
    let name = term.ask_text("full name", validation::person_name)?;
    let email = term.ask_text("email", validation::email)?;
    let phone = term.ask_text("phone", validation::phone)?;
    Ok(Contact::new(name, email, phone))
}

/// `(label, value)` pairs for [`Term::pick`](crate::cli::Term::pick).
pub(crate) fn course_choices(school: &School) -> Vec<(String, CourseCode)> {
    school
        .courses
        .values()
        .map(|c| (crate::cli::render::course_line(c), c.code.clone()))
        .collect()
}

pub(crate) fn open_course_choices(school: &School) -> Vec<(String, CourseCode)> {
    school
        .courses
        .values()
        .filter(|c| c.is_open())
        .map(|c| (format!("{:<9} {}", c.code, c.title), c.code.clone()))
        .collect()
}

pub(crate) fn teacher_choices(school: &School) -> Vec<(String, TeacherId)> {
    school
        .teachers_sorted()
        .iter()
        .map(|t| {
            let held = school.courses_of(t.id).len();
            (
                format!("{} {:<24} holds {held} course(s)", t.id, t.contact.name),
                t.id,
            )
        })
        .collect()
}

pub(crate) fn student_choices(school: &School) -> Vec<(String, StudentId)> {
    school
        .students_sorted()
        .iter()
        .map(|s| {
            let held: Vec<String> = s.enrolments().iter().map(|c| c.to_string()).collect();
            let held = if held.is_empty() {
                "no courses".to_string()
            } else {
                held.join(", ")
            };
            (format!("{} {:<24} {held}", s.id, s.contact.name), s.id)
        })
        .collect()
}

/// Students holding one course.
pub(crate) fn roster_choices(school: &School, course: &CourseCode) -> Vec<(String, StudentId)> {
    school
        .roster(course)
        .iter()
        .map(|s| {
            let score = match school.live_score(s.id, course) {
                Some(v) => format!("scored {v}"),
                None => "not sat".to_string(),
            };
            let mark = if school.is_graduated(s.id, course) {
                " [graduated]"
            } else {
                ""
            };
            (
                format!("{} {:<24} {score}{mark}", s.id, s.contact.name),
                s.id,
            )
        })
        .collect()
}

/// Prints a heading and returns the chosen menu index.
pub(crate) fn menu<R: BufRead, W: Write>(
    term: &mut Term<R, W>,
    title: &str,
    options: &[&str],
) -> Result<usize, AppError> {
    say!(term, "{}", crate::cli::render::rule(title))?;
    for (i, opt) in options.iter().enumerate() {
        say!(term, "  {}) {}\n", i + 1, opt)?;
    }
    say!(term, "  0) back\n")?;
    term.ask_choice("choose", options.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ids::SchoolCode;
    use crate::registry::Registry;
    use crate::services::school::{self, NewSchool};
    use crate::services::{assignment, enrollment, registration};
    use std::io::Cursor;

    fn term(input: &str) -> Term<Cursor<Vec<u8>>, Vec<u8>> {
        Term::new(Cursor::new(input.as_bytes().to_vec()), Vec::new())
    }

    fn contact(name: &str) -> Contact {
        Contact::new(name, "person@example.com", "08031234567")
    }

    fn code(s: &str) -> CourseCode {
        CourseCode::new(s).expect("valid code")
    }

    fn fixture() -> (Registry, SchoolCode) {
        let mut reg = Registry::seeded(131);
        let s = school::create(
            &mut reg,
            NewSchool {
                name: "Web3 Academy".into(),
                address: "12 Admiralty Way, Lekki".into(),
                owner: contact("Ada Obi"),
            },
        )
        .expect("valid")
        .code;
        (reg, s)
    }

    #[test]
    fn ask_contact_collects_three_validated_fields() {
        let mut t = term("Ada Obi\nada@example.com\n08031234567\n");
        let got = ask_contact(&mut t).expect("valid");
        assert_eq!(
            got,
            Contact::new("Ada Obi", "ada@example.com", "08031234567")
        );
    }

    #[test]
    fn ask_contact_reprompts_each_bad_field() {
        let mut t = term("A\nAda Obi\nnope\nada@example.com\n12\n08031234567\n");
        let got = ask_contact(&mut t).expect("valid eventually");
        assert_eq!(got.name, "Ada Obi");
        assert_eq!(got.email, "ada@example.com");
        assert_eq!(got.phone, "08031234567");
    }

    #[test]
    fn course_choices_cover_every_course() {
        let (reg, s) = fixture();
        let choices = course_choices(reg.school(s).unwrap());
        assert_eq!(choices.len(), 5);
        assert!(
            choices
                .iter()
                .any(|(label, c)| c == &code("RUST") && label.contains("RUST"))
        );
    }

    #[test]
    fn open_course_choices_exclude_drafts() {
        let (mut reg, s) = fixture();
        school::create_course(&mut reg, s, code("GO"), "Go Basics", Vec::new()).expect("draft");

        let all = course_choices(reg.school(s).unwrap());
        let open = open_course_choices(reg.school(s).unwrap());
        assert_eq!(all.len(), 6);
        assert_eq!(open.len(), 5);
        assert!(!open.iter().any(|(_, c)| c == &code("GO")));
    }

    #[test]
    fn teacher_choices_report_how_many_courses_are_held() {
        let (mut reg, s) = fixture();
        let t = registration::add_teacher(&mut reg, s, contact("Bola Ade")).expect("valid");
        assignment::assign(&mut reg, s, t, &code("RUST")).expect("assigned");

        let choices = teacher_choices(reg.school(s).unwrap());
        assert_eq!(choices.len(), 1);
        assert!(choices[0].0.contains("TCH-001"), "{}", choices[0].0);
        assert!(choices[0].0.contains("holds 1 course"), "{}", choices[0].0);
    }

    #[test]
    fn student_choices_list_enrolments_or_say_none() {
        let (mut reg, s) = fixture();
        let a = registration::add_student(&mut reg, s, contact("Dami Ola")).expect("valid");
        registration::add_student(&mut reg, s, contact("Emeka Nwosu")).expect("valid");
        enrollment::enroll(&mut reg, s, a, &code("RUST")).expect("enrolled");

        let choices = student_choices(reg.school(s).unwrap());
        assert!(choices[0].0.contains("RUST"), "{}", choices[0].0);
        assert!(choices[1].0.contains("no courses"), "{}", choices[1].0);
    }

    #[test]
    fn roster_choices_show_score_and_graduation_state() {
        let (mut reg, s) = fixture();
        let stu = registration::add_student(&mut reg, s, contact("Dami Ola")).expect("valid");
        enrollment::enroll(&mut reg, s, stu, &code("RUST")).expect("enrolled");

        let rows = roster_choices(reg.school(s).unwrap(), &code("RUST"));
        assert!(rows[0].0.contains("not sat"), "{}", rows[0].0);

        reg.school_mut(s)
            .unwrap()
            .attempts_mut(stu, &code("RUST"))
            .push(vec![], 80);
        reg.school_mut(s).unwrap().set_graduated(stu, &code("RUST"));
        let rows = roster_choices(reg.school(s).unwrap(), &code("RUST"));
        assert!(rows[0].0.contains("scored 80"), "{}", rows[0].0);
        assert!(rows[0].0.contains("[graduated]"), "{}", rows[0].0);
    }

    #[test]
    fn menu_lists_options_and_returns_the_choice() {
        let mut t = term("2\n");
        assert_eq!(menu(&mut t, "Manager", &["First", "Second"]), Ok(2));

        let shown = String::from_utf8(t.writer.clone()).unwrap();
        assert!(shown.contains("1) First"), "{shown}");
        assert!(shown.contains("2) Second"), "{shown}");
        assert!(shown.contains("0) back"), "{shown}");
    }

    #[test]
    fn menu_refuses_an_option_that_does_not_exist() {
        let mut t = term("7\n0\n");
        assert_eq!(menu(&mut t, "Manager", &["First", "Second"]), Ok(0));
        assert!(
            String::from_utf8(t.writer.clone())
                .unwrap()
                .contains("between 0 and 2")
        );
    }
}
