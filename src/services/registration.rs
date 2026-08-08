//! Teachers and students joining a school.
//!
//! Both routes — the manager adding someone, or someone registering themselves
//! with the school's code — end in the same function, so a self-registered
//! teacher is indistinguishable from one the manager created. There is only one
//! way into a school, and therefore only one place to get it wrong.

use crate::domain::ids::{SchoolCode, StudentId, TeacherId};
use crate::domain::people::{Contact, Student, Teacher};
use crate::errors::AppError;
use crate::registry::Registry;

use super::validate_contact;

/// The gate for self-registration: does this code name a real school?
///
/// Reports [`AppError::WrongSchoolCode`] rather than `SchoolNotFound`, because
/// to the person typing it the meaningful fact is "that code is not recognised",
/// not that some internal lookup missed.
pub fn verify_school_code(reg: &Registry, code: SchoolCode) -> Result<SchoolCode, AppError> {
    match reg.school(code) {
        Ok(s) => Ok(s.code),
        Err(_) => Err(AppError::WrongSchoolCode),
    }
}

pub fn add_teacher(
    reg: &mut Registry,
    school: SchoolCode,
    contact: Contact,
) -> Result<TeacherId, AppError> {
    validate_contact(&contact)?;
    reg.school(school)?; // fail before allocating an ID

    let id = reg.next_teacher_id();
    reg.school_mut(school)?
        .teachers
        .insert(id, Teacher { id, contact });
    reg.index_teacher(id, school);
    Ok(id)
}

pub fn add_student(
    reg: &mut Registry,
    school: SchoolCode,
    contact: Contact,
) -> Result<StudentId, AppError> {
    validate_contact(&contact)?;
    reg.school(school)?;

    let id = reg.next_student_id();
    reg.school_mut(school)?
        .students
        .insert(id, Student::new(id, contact));
    reg.index_student(id, school);
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::school::{self, NewSchool};

    fn contact(name: &str) -> Contact {
        Contact::new(name, "person@example.com", "08031234567")
    }

    fn school_with(reg: &mut Registry) -> SchoolCode {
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

    #[test]
    fn a_registered_teacher_is_stored_and_indexed() {
        let mut reg = Registry::seeded(1);
        let s = school_with(&mut reg);

        let id = add_teacher(&mut reg, s, contact("Bola Ade")).expect("valid");
        assert_eq!(reg.school_of_teacher(id), Ok(s));
        assert_eq!(
            reg.school(s).unwrap().teacher(id).unwrap().contact.name,
            "Bola Ade"
        );
    }

    #[test]
    fn a_registered_student_is_stored_and_indexed() {
        let mut reg = Registry::seeded(1);
        let s = school_with(&mut reg);

        let id = add_student(&mut reg, s, contact("Chidi Eze")).expect("valid");
        assert_eq!(reg.school_of_student(id), Ok(s));
        assert!(
            reg.school(s)
                .unwrap()
                .student(id)
                .unwrap()
                .enrolments()
                .is_empty()
        );
    }

    #[test]
    fn ids_stay_unique_across_schools() {
        let mut reg = Registry::seeded(5);
        let a = school_with(&mut reg);
        let b = school_with(&mut reg);

        let t1 = add_teacher(&mut reg, a, contact("Bola Ade")).expect("valid");
        let t2 = add_teacher(&mut reg, b, contact("Chidi Eze")).expect("valid");

        assert_ne!(t1, t2);
        assert_eq!(reg.school_of_teacher(t1), Ok(a));
        assert_eq!(reg.school_of_teacher(t2), Ok(b));
    }

    #[test]
    fn registering_into_an_unknown_school_is_refused() {
        let mut reg = Registry::seeded(1);
        let ghost = SchoolCode::from_number(4242);

        assert_eq!(
            add_teacher(&mut reg, ghost, contact("Bola Ade")),
            Err(AppError::SchoolNotFound(ghost))
        );
        assert_eq!(
            add_student(&mut reg, ghost, contact("Chidi Eze")),
            Err(AppError::SchoolNotFound(ghost))
        );
    }

    #[test]
    fn bad_contact_details_are_refused_before_an_id_is_allocated() {
        let mut reg = Registry::seeded(1);
        let s = school_with(&mut reg);

        assert!(matches!(
            add_teacher(
                &mut reg,
                s,
                Contact::new("A", "a@example.com", "08031234567")
            ),
            Err(AppError::Validation(_))
        ));

        let good = add_teacher(&mut reg, s, contact("Bola Ade")).expect("valid");
        assert_eq!(good.number(), 1, "a rejected registration consumed an ID");
    }

    #[test]
    fn the_school_code_gate_accepts_a_real_code() {
        let mut reg = Registry::seeded(1);
        let s = school_with(&mut reg);
        assert_eq!(verify_school_code(&reg, s), Ok(s));
    }

    #[test]
    fn the_school_code_gate_refuses_an_unknown_code() {
        let mut reg = Registry::seeded(1);
        school_with(&mut reg);
        assert_eq!(
            verify_school_code(&reg, SchoolCode::from_number(4242)),
            Err(AppError::WrongSchoolCode)
        );
    }

    #[test]
    fn people_registered_at_one_school_are_invisible_to_another() {
        let mut reg = Registry::seeded(5);
        let a = school_with(&mut reg);
        let b = school_with(&mut reg);
        let t = add_teacher(&mut reg, a, contact("Bola Ade")).expect("valid");

        assert!(reg.school(b).unwrap().teacher(t).is_err());
        assert!(matches!(
            reg.assert_teacher_at(t, b),
            Err(AppError::WrongSchool { .. })
        ));
    }
}
