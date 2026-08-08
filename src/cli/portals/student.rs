//! The student's portal — enrolling, sitting quizzes, and checking standing.

use std::io::{BufRead, Write};

use crate::cli::render;
use crate::cli::{Term, say};
use crate::domain::ids::{CourseCode, SchoolCode, StudentId};
use crate::domain::people::MAX_ENROLMENTS;
use crate::domain::question::{Answer, QuestionKind};
use crate::domain::validation;
use crate::errors::AppError;
use crate::registry::Registry;
use crate::services::{enrollment, grading, quiz, reporting};

use super::{menu, open_course_choices};

const OPTIONS: &[&str] = &[
    "My profile",
    "Enrol in a course",
    "Take or retake a quiz",
    "My results",
    "Graduation status",
];

pub fn run<R: BufRead, W: Write>(
    term: &mut Term<R, W>,
    reg: &mut Registry,
    school: SchoolCode,
    student: StudentId,
) -> Result<(), AppError> {
    let name = reg.school(school)?.student(student)?.contact.name.clone();
    say!(term, "\nWelcome back, {name}.\n")?;

    loop {
        let held = enrolled(reg, school, student)?;
        say!(
            term,
            "\n[{student} @ {school}] {} of {MAX_ENROLMENTS} course(s)\n",
            held.len()
        )?;

        match menu(term, "Student", OPTIONS)? {
            0 => return Ok(()),
            1 => profile(term, reg, school, student)?,
            2 => enrol(term, reg, school, student)?,
            3 => sit_quiz(term, reg, school, student)?,
            4 => results(term, reg, school, student)?,
            5 => status(term, reg, school, student)?,
            _ => unreachable!("menu() bounds the choice to OPTIONS.len()"),
        }
    }
}

fn enrolled(
    reg: &Registry,
    school: SchoolCode,
    student: StudentId,
) -> Result<Vec<(String, CourseCode)>, AppError> {
    let s = reg.school(school)?;
    s.student(student)?
        .enrolments()
        .iter()
        .map(|c| Ok((format!("{:<9} {}", c, s.course(c)?.title), c.clone())))
        .collect()
}

fn profile<R: BufRead, W: Write>(
    term: &mut Term<R, W>,
    reg: &Registry,
    school: SchoolCode,
    student: StudentId,
) -> Result<(), AppError> {
    let s = reg.school(school)?;
    let me = s.student(student)?;

    say!(term, "{}", render::rule("My profile"))?;
    say!(term, "  id       {student}\n")?;
    say!(term, "  name     {}\n", me.contact.name)?;
    say!(term, "  email    {}\n", me.contact.email)?;
    say!(term, "  phone    {}\n", me.contact.phone)?;
    say!(term, "  school   {} ({school})\n", s.name)?;

    say!(
        term,
        "\n  Enrolled in {} of {MAX_ENROLMENTS}:\n",
        me.enrolments().len()
    )?;
    for code in me.enrolments() {
        let course = s.course(code)?;
        let teacher = match course.teacher {
            Some(t) => t.to_string(),
            None => "no teacher yet".into(),
        };
        say!(
            term,
            "    {:<9} {:<28} {teacher}\n",
            course.code,
            course.title
        )?;
    }
    Ok(())
}

fn enrol<R: BufRead, W: Write>(
    term: &mut Term<R, W>,
    reg: &mut Registry,
    school: SchoolCode,
    student: StudentId,
) -> Result<(), AppError> {
    let choices = open_course_choices(reg.school(school)?);
    let Some(course) = term.pick("Enrol in which course?", &choices)? else {
        return Ok(());
    };

    if term
        .report(enrollment::enroll(reg, school, student, &course))?
        .is_some()
    {
        say!(term, "  + enrolled in {course}\n")?;
    }
    Ok(())
}

fn sit_quiz<R: BufRead, W: Write>(
    term: &mut Term<R, W>,
    reg: &mut Registry,
    school: SchoolCode,
    student: StudentId,
) -> Result<(), AppError> {
    let choices = enrolled(reg, school, student)?;
    let Some(course) = term.pick("Sit which quiz?", &choices)? else {
        return Ok(());
    };
    if term
        .report(quiz::eligibility(reg, school, student, &course))?
        .is_none()
    {
        return Ok(());
    }

    let attempt = quiz::next_attempt_number(reg, school, student, &course);
    if attempt > 1 {
        let previous = reg.school(school)?.live_score(student, &course);
        say!(term, "\n  This is attempt {attempt}. ")?;
        match previous {
            Some(v) => say!(term, "Your current score is {v}; a retake replaces it.\n")?,
            None => say!(term, "\n")?,
        }
        if !term.ask_confirm("continue? (y/n)")? {
            return Ok(());
        }
    }

    let answers = ask_paper(term, reg, school, student, &course, attempt)?;
    let Some(outcome) = term.report(quiz::submit(reg, school, student, &course, answers))? else {
        return Ok(());
    };

    say!(term, "{}", render::rule("Finished"))?;
    say!(
        term,
        "  Score {}/100   Grade {} ({})   Pass mark {} -> {}\n",
        outcome.score,
        outcome.letter,
        outcome.label,
        outcome.pass_mark,
        if outcome.passed { "PASSED" } else { "FAILED" }
    )?;
    if let Some(previous) = outcome.previous_score {
        say!(
            term,
            "  Previous attempt: {previous}. This attempt now stands.\n"
        )?;
        if outcome.best_score > outcome.score {
            say!(
                term,
                "  (your best was {} — the latest sitting is what counts)\n",
                outcome.best_score
            )?;
        }
    }
    if outcome.graduation_revoked {
        say!(
            term,
            "  ! this score is below the pass mark, so your graduation in {course} was revoked\n"
        )?;
    } else if outcome.passed {
        say!(term, "  Awaiting graduation clearance from your teacher.\n")?;
    }

    // Keyed off this course's own scale, so it follows the teacher's pass mark.
    let top_letter = grading::template(reg, school, &course)?
        .bands()
        .first()
        .map(|band| band.letter);
    say!(term, "{}", render::retake_advice(&outcome, top_letter))?;
    Ok(())
}

/// Puts the paper in front of the student and collects one answer per question.
fn ask_paper<R: BufRead, W: Write>(
    term: &mut Term<R, W>,
    reg: &Registry,
    school: SchoolCode,
    student: StudentId,
    course: &CourseCode,
    attempt: usize,
) -> Result<Vec<Answer>, AppError> {
    let questions = quiz::paper(reg, school, student, course)?;
    let total = questions.len();
    let mut answers = Vec::with_capacity(total);
    let mut right = 0usize;

    for (i, question) in questions.iter().enumerate() {
        say!(
            term,
            "\n{course} — Question {} of {total}   [{}]   attempt {attempt}\n",
            i + 1,
            question.kind.label()
        )?;
        say!(term, "{}\n", question.prompt)?;

        let answer = match &question.kind {
            QuestionKind::MultipleChoice { options, .. } => {
                for (n, option) in options.iter().enumerate() {
                    say!(term, "  {}) {option}\n", n + 1)?;
                }
                let count = options.len();
                let picked = term.ask::<usize>("answer", |n| {
                    if (1..=count).contains(n) {
                        Ok(())
                    } else {
                        Err(format!("choose between 1 and {count}"))
                    }
                })?;
                Answer::Choice(picked - 1)
            }
            QuestionKind::TrueFalse { .. } => Answer::Bool(term.ask_confirm("true? (y/n)")?),
            QuestionKind::FillInGap { .. } => {
                Answer::Text(term.ask_text("answer", validation::answer_text)?)
            }
        };

        say!(term, "{}\n", render::verdict(question, &answer))?;
        if question.is_correct(&answer) {
            right += 1;
        }
        answers.push(answer);
    }

    say!(term, "\n  {right} of {total} correct. Marking...\n")?;
    Ok(answers)
}

fn results<R: BufRead, W: Write>(
    term: &mut Term<R, W>,
    reg: &Registry,
    school: SchoolCode,
    student: StudentId,
) -> Result<(), AppError> {
    say!(term, "{}", render::rule("My results"))?;
    let report = reporting::student_report(reg, school, student)?;
    if report.results.is_empty() {
        say!(term, "  (you are not enrolled in anything yet)\n")?;
        return Ok(());
    }

    for result in &report.results {
        say!(term, "{}\n", render::result_line(result))?;
        if let Some(log) = reg.school(school)?.attempts(student, &result.course) {
            for attempt in log.all() {
                say!(
                    term,
                    "        attempt {} — {}\n",
                    attempt.number,
                    attempt.score
                )?;
            }
        }
    }
    Ok(())
}

fn status<R: BufRead, W: Write>(
    term: &mut Term<R, W>,
    reg: &Registry,
    school: SchoolCode,
    student: StudentId,
) -> Result<(), AppError> {
    say!(term, "{}", render::rule("Graduation status"))?;
    let report = reporting::student_report(reg, school, student)?;
    say!(term, "{}", render::student_report(&report))?;
    Ok(())
}
