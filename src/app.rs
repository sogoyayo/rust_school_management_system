//! The top-level gate: create a school, or enter as one of the three roles.
//!
//! Lives in the library rather than the binary so the whole interactive flow
//! can be driven from a test with a string for stdin.

use std::io::{BufRead, Write};

use crate::cli::portals::{self, ask_contact};
use crate::cli::{Term, render, say};
use crate::domain::ids::{ManagerId, SchoolCode, StudentId, TeacherId};
use crate::domain::validation;
use crate::errors::AppError;
use crate::registry::Registry;
use crate::services::{registration, school};

const GATE: &[&str] = &[
    "Create a school",
    "Manager login",
    "Teacher portal",
    "Student portal",
];

/// The top-level loop: pick a school to create, or a role to enter as.
pub fn gate<R: BufRead, W: Write>(
    term: &mut Term<R, W>,
    reg: &mut Registry,
) -> Result<(), AppError> {
    say!(term, "{}", render::BANNER)?;

    loop {
        say!(term, "\n  Schools registered: {}\n", reg.count())?;
        for school in reg.schools() {
            say!(term, "    {} {}\n", school.code, school.name)?;
        }

        match portals::menu(term, "Main menu", GATE)? {
            0 => {
                say!(term, "\nGoodbye.\n")?;
                return Ok(());
            }
            1 => create_school(term, reg)?,
            2 => manager_login(term, reg)?,
            3 => teacher_login(term, reg)?,
            4 => student_login(term, reg)?,
            _ => unreachable!("menu() bounds the choice to GATE.len()"),
        }
    }
}

fn create_school<R: BufRead, W: Write>(
    term: &mut Term<R, W>,
    reg: &mut Registry,
) -> Result<(), AppError> {
    say!(term, "{}", render::rule("Create a school"))?;
    say!(term, "  You will be its manager.\n\n")?;

    let owner = ask_contact(term)?;
    let name = term.ask_text("school name", validation::school_name)?;
    let address = term.ask_text("school address", validation::address)?;

    let Some(made) = term.report(school::create(
        reg,
        school::NewSchool {
            name,
            address,
            owner,
        },
    ))?
    else {
        return Ok(());
    };

    let school_name = reg.school(made.code)?.name.clone();
    say!(term, "\n  + {school_name} created.\n")?;
    say!(
        term,
        "    Code:    {}   (share with staff and students)\n",
        made.code
    )?;
    say!(term, "    You are: {}\n", made.manager)?;
    say!(
        term,
        "    {} courses seeded, 10 questions each.\n",
        made.seeded_courses
    )?;

    portals::manager::run(term, reg, made.code)
}

fn manager_login<R: BufRead, W: Write>(
    term: &mut Term<R, W>,
    reg: &mut Registry,
) -> Result<(), AppError> {
    let id = term.ask::<ManagerId>("manager ID", |_| Ok(()))?;
    let Some(school) = term.report(reg.school_of_manager(id))? else {
        return Ok(());
    };
    portals::manager::run(term, reg, school)
}

/// `TCH-001`, or `r` to join a school with its code.
fn teacher_login<R: BufRead, W: Write>(
    term: &mut Term<R, W>,
    reg: &mut Registry,
) -> Result<(), AppError> {
    let typed = term.ask_text("teacher ID or 'r'", |s| {
        if s.eq_ignore_ascii_case("r") || s.parse::<TeacherId>().is_ok() {
            Ok(())
        } else {
            Err("a teacher ID like TCH-001, or 'r' to register".into())
        }
    })?;

    let id = if typed.eq_ignore_ascii_case("r") {
        let Some(id) = register_teacher(term, reg)? else {
            return Ok(());
        };
        id
    } else {
        match typed.parse::<TeacherId>() {
            Ok(id) => id,
            // Unreachable: the validator above already parsed it.
            Err(e) => {
                return term
                    .report::<()>(Err(AppError::Validation(e.to_string())))
                    .map(|_| ());
            }
        }
    };

    let Some(school) = term.report(reg.school_of_teacher(id))? else {
        return Ok(());
    };
    portals::teacher::run(term, reg, school, id)
}

fn register_teacher<R: BufRead, W: Write>(
    term: &mut Term<R, W>,
    reg: &mut Registry,
) -> Result<Option<TeacherId>, AppError> {
    let code = term.ask::<SchoolCode>("school code", |_| Ok(()))?;
    if term
        .report(registration::verify_school_code(reg, code))?
        .is_none()
    {
        return Ok(None);
    }
    let contact = ask_contact(term)?;

    let Some(id) = term.report(registration::add_teacher(reg, code, contact))? else {
        return Ok(None);
    };
    say!(
        term,
        "\n  + registered at {code} as {id}. Use that ID to log in.\n"
    )?;
    Ok(Some(id))
}

fn student_login<R: BufRead, W: Write>(
    term: &mut Term<R, W>,
    reg: &mut Registry,
) -> Result<(), AppError> {
    let typed = term.ask_text("student ID or 'r'", |s| {
        if s.eq_ignore_ascii_case("r") || s.parse::<StudentId>().is_ok() {
            Ok(())
        } else {
            Err("a student ID like STU-001, or 'r' to register".into())
        }
    })?;

    let id = if typed.eq_ignore_ascii_case("r") {
        let Some(id) = register_student(term, reg)? else {
            return Ok(());
        };
        id
    } else {
        match typed.parse::<StudentId>() {
            Ok(id) => id,
            Err(e) => {
                return term
                    .report::<()>(Err(AppError::Validation(e.to_string())))
                    .map(|_| ());
            }
        }
    };

    let Some(school) = term.report(reg.school_of_student(id))? else {
        return Ok(());
    };
    portals::student::run(term, reg, school, id)
}

fn register_student<R: BufRead, W: Write>(
    term: &mut Term<R, W>,
    reg: &mut Registry,
) -> Result<Option<StudentId>, AppError> {
    let code = term.ask::<SchoolCode>("school code", |_| Ok(()))?;
    if term
        .report(registration::verify_school_code(reg, code))?
        .is_none()
    {
        return Ok(None);
    }
    let contact = ask_contact(term)?;

    let Some(id) = term.report(registration::add_student(reg, code, contact))? else {
        return Ok(None);
    };
    say!(
        term,
        "\n  + registered at {code} as {id}. Use that ID to log in.\n"
    )?;
    Ok(Some(id))
}
