//! The teacher's portal.
//!
//! Everything here is scoped to the courses this teacher actually holds. The
//! menus only ever list those — and the services check again anyway, so the
//! rule survives even if a menu were wrong.

use std::io::{BufRead, Write};

use crate::cli::render;
use crate::cli::{Term, say};
use crate::domain::course::POINTS_PER_QUESTION;
use crate::domain::grade::Band;
use crate::domain::ids::{CourseCode, SchoolCode, TeacherId};
use crate::domain::validation;
use crate::errors::AppError;
use crate::registry::Registry;
use crate::services::{grading, marking, reporting};

use super::{menu, roster_choices};

const OPTIONS: &[&str] = &[
    "My courses",
    "Roster and results",
    "Edit a grading scale",
    "Mark a student as graduated",
    "Revoke a graduation",
];

pub fn run<R: BufRead, W: Write>(
    term: &mut Term<R, W>,
    reg: &mut Registry,
    school: SchoolCode,
    teacher: TeacherId,
) -> Result<(), AppError> {
    let name = reg.school(school)?.teacher(teacher)?.contact.name.clone();
    say!(term, "\nWelcome back, {name}.\n")?;

    loop {
        let held = my_courses(reg, school, teacher)?;
        say!(
            term,
            "\n[{teacher} @ {school}] holding {} course(s)\n",
            held.len()
        )?;

        match menu(term, "Teacher", OPTIONS)? {
            0 => return Ok(()),
            1 => list_courses(term, reg, school, teacher)?,
            2 => roster(term, reg, school, teacher)?,
            3 => edit_scale(term, reg, school, teacher)?,
            4 => graduate(term, reg, school, teacher)?,
            5 => revoke(term, reg, school, teacher)?,
            _ => unreachable!("menu() bounds the choice to OPTIONS.len()"),
        }
    }
}

/// The only courses this portal will ever offer.
fn my_courses(
    reg: &Registry,
    school: SchoolCode,
    teacher: TeacherId,
) -> Result<Vec<(String, CourseCode)>, AppError> {
    Ok(reg
        .school(school)?
        .courses_of(teacher)
        .iter()
        .map(|c| (format!("{:<9} {}", c.code, c.title), c.code.clone()))
        .collect())
}

fn list_courses<R: BufRead, W: Write>(
    term: &mut Term<R, W>,
    reg: &Registry,
    school: SchoolCode,
    teacher: TeacherId,
) -> Result<(), AppError> {
    say!(term, "{}", render::rule("My courses"))?;
    let held = reg.school(school)?.courses_of(teacher);
    if held.is_empty() {
        say!(term, "  (the manager has not assigned you a course yet)\n")?;
        return Ok(());
    }
    for course in held {
        say!(term, "  {}\n", render::course_line(course))?;
        say!(term, "{}", render::grading_table(&course.grading))?;
    }
    Ok(())
}

fn roster<R: BufRead, W: Write>(
    term: &mut Term<R, W>,
    reg: &Registry,
    school: SchoolCode,
    teacher: TeacherId,
) -> Result<(), AppError> {
    let choices = my_courses(reg, school, teacher)?;
    let Some(course) = term.pick("Which of your courses?", &choices)? else {
        return Ok(());
    };

    say!(term, "{}", render::rule(&format!("{course} roster")))?;
    let rows = reporting::course_results(reg, school, &course)?;
    if rows.is_empty() {
        say!(term, "  (nobody is enrolled yet)\n")?;
        return Ok(());
    }
    for row in rows {
        say!(term, "  {:<9} {:<24}\n", row.student.to_string(), row.name)?;
        say!(term, "{}\n", render::result_line(&row.result))?;
    }
    Ok(())
}

fn edit_scale<R: BufRead, W: Write>(
    term: &mut Term<R, W>,
    reg: &mut Registry,
    school: SchoolCode,
    teacher: TeacherId,
) -> Result<(), AppError> {
    let choices = my_courses(reg, school, teacher)?;
    let Some(course) = term.pick("Rescale which of your courses?", &choices)? else {
        return Ok(());
    };

    say!(term, "{}", render::rule(&format!("{course} grading scale")))?;
    say!(term, "  Current:\n")?;
    say!(
        term,
        "{}",
        render::grading_table(grading::template(reg, school, &course)?)
    )?;
    say!(
        term,
        "\n  Bands must cover 0-100 with no gaps or overlaps, and the pass mark\n  must sit on a band's lower edge.\n"
    )?;

    let count = term.ask::<usize>("how many bands", |n| {
        if (2..=8).contains(n) {
            Ok(())
        } else {
            Err("between 2 and 8".into())
        }
    })?;

    let mut bands = Vec::with_capacity(count);
    for i in 1..=count {
        say!(term, "\n  Band {i} of {count}\n")?;
        let letter = term.ask_text("letter", |s| {
            if s.chars().count() == 1 && s.chars().all(|c| c.is_alphabetic()) {
                Ok(())
            } else {
                Err("a single letter".into())
            }
        })?;
        let label = term.ask_text("label", validation::grade_label)?;
        let min = term.ask::<u8>("lowest score", |v| {
            if *v <= 100 {
                Ok(())
            } else {
                Err("0-100".into())
            }
        })?;
        let max = term.ask::<u8>("highest score", |v| {
            if *v <= 100 {
                Ok(())
            } else {
                Err("0-100".into())
            }
        })?;
        let letter = letter.chars().next().unwrap_or('?');
        bands.push(Band::new(letter, label, min, max));
    }

    let pass_mark = term.ask::<u16>("pass mark", |_| Ok(()))?;

    let Some(outcome) = term.report(grading::update_template(
        reg, school, teacher, &course, bands, pass_mark,
    ))?
    else {
        say!(term, "  (the existing scale is unchanged)\n")?;
        return Ok(());
    };

    say!(
        term,
        "\n  + {course} rescaled; pass mark is now {}\n",
        outcome.pass_mark
    )?;
    say!(
        term,
        "{}",
        render::grading_table(grading::template(reg, school, &course)?)
    )?;

    if !outcome.unreachable.is_empty() {
        say!(
            term,
            "  ! warning: with {POINTS_PER_QUESTION}-point questions, no score can land in band(s) {:?}\n",
            outcome.unreachable
        )?;
    }
    if outcome.revoked.is_empty() {
        say!(term, "  no graduations were affected.\n")?;
    } else {
        say!(
            term,
            "  ! {} graduation(s) revoked — now below the pass mark:\n",
            outcome.revoked.len()
        )?;
        for id in &outcome.revoked {
            let name = reg.school(school)?.student(*id)?.contact.name.clone();
            say!(term, "    - {id} {name}\n")?;
        }
    }
    Ok(())
}

fn graduate<R: BufRead, W: Write>(
    term: &mut Term<R, W>,
    reg: &mut Registry,
    school: SchoolCode,
    teacher: TeacherId,
) -> Result<(), AppError> {
    let choices = my_courses(reg, school, teacher)?;
    let Some(course) = term.pick("Which of your courses?", &choices)? else {
        return Ok(());
    };
    let students = roster_choices(reg.school(school)?, &course);
    let Some(student) = term.pick("Graduate which student?", &students)? else {
        return Ok(());
    };

    if let Some(score) = term.report(marking::mark_graduated(
        reg, school, teacher, student, &course,
    ))? {
        say!(term, "  + {student} graduated {course} with {score}\n")?;

        let report = reporting::student_report(reg, school, student)?;
        if report.graduated {
            say!(term, "  ** they have now graduated from the school **\n")?;
        } else {
            say!(term, "  still outstanding elsewhere:\n")?;
            for reason in &report.outstanding {
                say!(term, "    - {reason}\n")?;
            }
        }
    }
    Ok(())
}

fn revoke<R: BufRead, W: Write>(
    term: &mut Term<R, W>,
    reg: &mut Registry,
    school: SchoolCode,
    teacher: TeacherId,
) -> Result<(), AppError> {
    let choices = my_courses(reg, school, teacher)?;
    let Some(course) = term.pick("Which of your courses?", &choices)? else {
        return Ok(());
    };
    let students = roster_choices(reg.school(school)?, &course);
    let Some(student) = term.pick("Revoke whose graduation?", &students)? else {
        return Ok(());
    };

    if term
        .report(marking::revoke_graduation(
            reg, school, teacher, student, &course,
        ))?
        .is_some()
    {
        say!(term, "  - {student}'s {course} graduation was revoked\n")?;
    }
    Ok(())
}
