//! The manager's portal — the school's owner.
//!
//! Runs the school: courses, people, who teaches what, who takes what. One
//! thing it deliberately cannot do is edit a grading scale; that belongs to the
//! teacher assigned to the course, and the menu reflects it by offering only a
//! read-only view.

use std::io::{BufRead, Write};

use crate::cli::render;
use crate::cli::{Term, say};
use crate::domain::ids::CourseCode;
use crate::domain::ids::SchoolCode;
use crate::domain::question::{Question, QuestionKind};
use crate::domain::validation;
use crate::errors::AppError;
use crate::registry::Registry;
use crate::services::{assignment, enrollment, grading, registration, reporting, school};

use super::{course_choices, menu, open_course_choices, student_choices, teacher_choices};

const OPTIONS: &[&str] = &[
    "School profile",
    "Courses",
    "Teachers",
    "Students",
    "Assign a teacher to a course",
    "Unassign a teacher from a course",
    "Enrol a student in a course",
    "Drop a student from a course",
    "Create a course",
    "Results and graduation roll",
];

pub fn run<R: BufRead, W: Write>(
    term: &mut Term<R, W>,
    reg: &mut Registry,
    school: SchoolCode,
) -> Result<(), AppError> {
    loop {
        let name = reg.school(school)?.name.clone();
        say!(term, "\n[manager @ {name} / {school}]\n")?;

        match menu(term, "Manager", OPTIONS)? {
            0 => return Ok(()),
            1 => profile(term, reg, school)?,
            2 => courses(term, reg, school)?,
            3 => teachers(term, reg, school)?,
            4 => students(term, reg, school)?,
            5 => assign(term, reg, school)?,
            6 => unassign(term, reg, school)?,
            7 => enrol(term, reg, school)?,
            8 => drop_course(term, reg, school)?,
            9 => create_course(term, reg, school)?,
            10 => roll(term, reg, school)?,
            _ => unreachable!("menu() bounds the choice to OPTIONS.len()"),
        }
    }
}

fn profile<R: BufRead, W: Write>(
    term: &mut Term<R, W>,
    reg: &Registry,
    school: SchoolCode,
) -> Result<(), AppError> {
    say!(term, "{}", render::rule("School profile"))?;
    say!(term, "{}", render::school_profile(reg.school(school)?))?;
    Ok(())
}

fn courses<R: BufRead, W: Write>(
    term: &mut Term<R, W>,
    reg: &Registry,
    school: SchoolCode,
) -> Result<(), AppError> {
    say!(term, "{}", render::rule("Courses"))?;
    for course in reg.school(school)?.courses.values() {
        say!(term, "  {}\n", render::course_line(course))?;
    }

    if !term.ask_confirm("inspect one? (y/n)")? {
        return Ok(());
    }
    let choices = course_choices(reg.school(school)?);
    let Some(picked) = term.pick("Which course?", &choices)? else {
        return Ok(());
    };

    let course = reg.school(school)?.course(&picked)?;
    say!(
        term,
        "{}",
        render::rule(&format!("{} — {}", course.code, course.title))
    )?;
    say!(term, "\n  Grading scale (owned by the assigned teacher)\n")?;
    say!(term, "{}", render::grading_table(&course.grading))?;
    say!(term, "\n  Questions\n")?;
    for (i, q) in course.questions.iter().enumerate() {
        say!(term, "  {:>2}. [{}] {}\n", i + 1, q.kind.label(), q.prompt)?;
        say!(term, "      answer: {}\n", render::correct_answer(q))?;
    }
    Ok(())
}

fn teachers<R: BufRead, W: Write>(
    term: &mut Term<R, W>,
    reg: &mut Registry,
    school: SchoolCode,
) -> Result<(), AppError> {
    say!(term, "{}", render::rule("Teachers"))?;
    for (label, _) in teacher_choices(reg.school(school)?) {
        say!(term, "  {label}\n")?;
    }

    if !term.ask_confirm("add a teacher? (y/n)")? {
        return Ok(());
    }
    let contact = super::ask_contact(term)?;
    if let Some(id) = term.report(registration::add_teacher(reg, school, contact))? {
        say!(term, "  + registered as {id}\n")?;
    }
    Ok(())
}

fn students<R: BufRead, W: Write>(
    term: &mut Term<R, W>,
    reg: &mut Registry,
    school: SchoolCode,
) -> Result<(), AppError> {
    say!(term, "{}", render::rule("Students"))?;
    for (label, _) in student_choices(reg.school(school)?) {
        say!(term, "  {label}\n")?;
    }

    if !term.ask_confirm("add a student? (y/n)")? {
        return Ok(());
    }
    let contact = super::ask_contact(term)?;
    if let Some(id) = term.report(registration::add_student(reg, school, contact))? {
        say!(term, "  + registered as {id}\n")?;
    }
    Ok(())
}

fn assign<R: BufRead, W: Write>(
    term: &mut Term<R, W>,
    reg: &mut Registry,
    school: SchoolCode,
) -> Result<(), AppError> {
    let teachers = teacher_choices(reg.school(school)?);
    let Some(teacher) = term.pick("Which teacher?", &teachers)? else {
        return Ok(());
    };
    let courses = course_choices(reg.school(school)?);
    let Some(course) = term.pick("Which course?", &courses)? else {
        return Ok(());
    };

    if term
        .report(assignment::assign(reg, school, teacher, &course))?
        .is_some()
    {
        say!(term, "  + {teacher} now teaches {course}\n")?;
    }
    Ok(())
}

fn unassign<R: BufRead, W: Write>(
    term: &mut Term<R, W>,
    reg: &mut Registry,
    school: SchoolCode,
) -> Result<(), AppError> {
    let courses = course_choices(reg.school(school)?);
    let Some(course) = term.pick("Free which course?", &courses)? else {
        return Ok(());
    };

    if let Some(was) = term.report(assignment::unassign(reg, school, &course))? {
        say!(term, "  - {was} no longer teaches {course}\n")?;
    }
    Ok(())
}

fn enrol<R: BufRead, W: Write>(
    term: &mut Term<R, W>,
    reg: &mut Registry,
    school: SchoolCode,
) -> Result<(), AppError> {
    let students = student_choices(reg.school(school)?);
    let Some(student) = term.pick("Which student?", &students)? else {
        return Ok(());
    };
    let courses = open_course_choices(reg.school(school)?);
    let Some(course) = term.pick("Into which course?", &courses)? else {
        return Ok(());
    };

    if term
        .report(enrollment::enroll(reg, school, student, &course))?
        .is_some()
    {
        say!(term, "  + {student} is enrolled in {course}\n")?;
    }
    Ok(())
}

fn drop_course<R: BufRead, W: Write>(
    term: &mut Term<R, W>,
    reg: &mut Registry,
    school: SchoolCode,
) -> Result<(), AppError> {
    let students = student_choices(reg.school(school)?);
    let Some(student) = term.pick("Which student?", &students)? else {
        return Ok(());
    };
    let held: Vec<(String, CourseCode)> = reg
        .school(school)?
        .student(student)?
        .enrolments()
        .iter()
        .map(|c| (c.to_string(), c.clone()))
        .collect();
    let Some(course) = term.pick("Drop which course?", &held)? else {
        return Ok(());
    };

    say!(
        term,
        "  ! dropping also erases their {course} score and any graduation\n"
    )?;
    if !term.ask_confirm("proceed? (y/n)")? {
        return Ok(());
    }
    if term
        .report(enrollment::drop(reg, school, student, &course))?
        .is_some()
    {
        say!(term, "  - {student} dropped {course}\n")?;
    }
    Ok(())
}

fn create_course<R: BufRead, W: Write>(
    term: &mut Term<R, W>,
    reg: &mut Registry,
    school: SchoolCode,
) -> Result<(), AppError> {
    say!(term, "{}", render::rule("Create a course"))?;
    let code = term.ask::<CourseCode>("course code", |_| Ok(()))?;
    let title = term.ask_text("title", validation::course_title)?;

    say!(
        term,
        "\n  A course needs {} questions before anyone can enrol or sit it.\n",
        crate::domain::course::QUESTIONS_PER_COURSE
    )?;
    let questions = author_questions(term, crate::domain::course::QUESTIONS_PER_COURSE)?;

    match term.report(school::create_course(
        reg,
        school,
        code.clone(),
        &title,
        questions,
    ))? {
        Some(state) => say!(term, "  + {code} created ({state:?})\n")?,
        None => return Ok(()),
    }
    Ok(())
}

/// Walks the manager through authoring a question set.
fn author_questions<R: BufRead, W: Write>(
    term: &mut Term<R, W>,
    count: usize,
) -> Result<Vec<Question>, AppError> {
    let kinds = vec![
        ("multiple choice".to_string(), 1u8),
        ("true / false".to_string(), 2),
        ("fill in the gap".to_string(), 3),
    ];

    let mut questions = Vec::with_capacity(count);
    while questions.len() < count {
        say!(term, "\n  Question {} of {count}\n", questions.len() + 1)?;

        let Some(kind) = term.pick("Question type", &kinds)? else {
            say!(term, "  ! a type is required\n")?;
            continue;
        };
        let prompt = term.ask_text("question", validation::question_text)?;

        let kind = match kind {
            1 => {
                let n = term.ask::<usize>("how many options", |n| {
                    if (2..=6).contains(n) {
                        Ok(())
                    } else {
                        Err("between 2 and 6".into())
                    }
                })?;
                let mut options = Vec::with_capacity(n);
                for i in 1..=n {
                    options.push(
                        term.ask_text(&format!("option {i}"), validation::answer_text)?
                            .into(),
                    );
                }
                let correct = term.ask::<usize>("correct option", |c| {
                    if (1..=n).contains(c) {
                        Ok(())
                    } else {
                        Err(format!("between 1 and {n}"))
                    }
                })?;
                QuestionKind::MultipleChoice {
                    options,
                    correct: correct - 1,
                }
            }
            2 => QuestionKind::TrueFalse {
                correct: term.ask_confirm("is it true? (y/n)")?,
            },
            _ => {
                let n = term.ask::<usize>("how many accepted answers", |n| {
                    if (1..=4).contains(n) {
                        Ok(())
                    } else {
                        Err("between 1 and 4".into())
                    }
                })?;
                let mut accepted = Vec::with_capacity(n);
                for i in 1..=n {
                    accepted.push(
                        term.ask_text(&format!("answer {i}"), validation::answer_text)?
                            .into(),
                    );
                }
                QuestionKind::FillInGap { accepted }
            }
        };
        questions.push(Question::new(prompt, kind));
    }
    Ok(questions)
}

fn roll<R: BufRead, W: Write>(
    term: &mut Term<R, W>,
    reg: &Registry,
    school: SchoolCode,
) -> Result<(), AppError> {
    say!(term, "{}", render::rule("Results and graduation roll"))?;
    let reports = reporting::school_roll(reg, school)?;
    if reports.is_empty() {
        say!(term, "  (no students yet)\n")?;
        return Ok(());
    }

    let graduated = reports.iter().filter(|r| r.graduated).count();
    for report in &reports {
        say!(term, "{}", render::student_report(report))?;
    }
    say!(
        term,
        "\n  {graduated} of {} students have graduated.\n",
        reports.len()
    )?;

    say!(term, "{}", render::rule("Grading scales"))?;
    for course in reg.school(school)?.courses.values() {
        let owner = match course.teacher {
            Some(t) => t.to_string(),
            None => "unassigned".into(),
        };
        say!(
            term,
            "  {:<9} pass mark {:<4} scale owned by {owner}\n",
            course.code,
            grading::template(reg, school, &course.code)?.pass_mark()
        )?;
    }
    Ok(())
}
