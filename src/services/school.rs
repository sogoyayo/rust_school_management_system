//! Creating a school, and with it its one manager.
//!
//! The manager is built as part of the school and there is no API to replace
//! them. "Exactly one manager per school, non-transferable" is therefore not a
//! rule that gets checked — it is a rule that has no way to be broken.

use crate::domain::people::{Contact, Manager};
use crate::domain::validation;
use crate::errors::AppError;
use crate::registry::{Registry, School};
use crate::seed;

use super::{check, validate_contact};

pub struct NewSchool {
    pub name: String,
    pub address: String,
    pub owner: Contact,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CreatedSchool {
    pub code: crate::domain::ids::SchoolCode,
    pub manager: crate::domain::ids::ManagerId,
    pub seeded_courses: usize,
}

/// Registers a school and its owner, seeded with the standard catalogue.
pub fn create(reg: &mut Registry, req: NewSchool) -> Result<CreatedSchool, AppError> {
    check(validation::school_name(req.name.trim()))?;
    check(validation::address(req.address.trim()))?;
    validate_contact(&req.owner)?;

    let manager = Manager {
        id: reg.next_manager_id(),
        contact: req.owner,
    };
    let code = reg.fresh_school_code();
    let courses = seed::catalogue();
    let seeded_courses = courses.len();

    let created = CreatedSchool {
        code,
        manager: manager.id,
        seeded_courses,
    };
    reg.insert_school(School::new(
        code,
        req.name.trim(),
        req.address.trim(),
        manager,
        courses,
    ));

    Ok(created)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ids::CourseCode;

    fn request() -> NewSchool {
        NewSchool {
            name: "Web3 Academy".into(),
            address: "12 Admiralty Way, Lekki".into(),
            owner: Contact::new("Ada Obi", "ada@web3academy.ng", "08031234567"),
        }
    }

    #[test]
    fn creates_a_school_with_a_manager_and_the_seeded_catalogue() {
        let mut reg = Registry::seeded(1);
        let made = create(&mut reg, request()).expect("valid request");

        assert_eq!(made.seeded_courses, 5);
        let school = reg.school(made.code).expect("school exists");
        assert_eq!(school.name, "Web3 Academy");
        assert_eq!(school.manager.id, made.manager);
        assert_eq!(school.manager.contact.name, "Ada Obi");
        assert_eq!(school.courses.len(), 5);
        assert!(school.course(&CourseCode::new("RUST").unwrap()).is_ok());
    }

    #[test]
    fn the_manager_is_indexed_for_login() {
        let mut reg = Registry::seeded(1);
        let made = create(&mut reg, request()).expect("valid request");
        assert_eq!(reg.school_of_manager(made.manager), Ok(made.code));
    }

    #[test]
    fn many_schools_coexist_with_distinct_codes_and_managers() {
        let mut reg = Registry::seeded(9);
        let a = create(&mut reg, request()).expect("valid");
        let b = create(&mut reg, request()).expect("valid");

        assert_ne!(a.code, b.code);
        assert_ne!(a.manager, b.manager);
        assert_eq!(reg.count(), 2);
    }

    #[test]
    fn each_school_gets_its_own_copy_of_a_course() {
        // Editing school A's RUST must not touch school B's.
        let mut reg = Registry::seeded(9);
        let a = create(&mut reg, request()).expect("valid");
        let b = create(&mut reg, request()).expect("valid");
        let rust = CourseCode::new("RUST").unwrap();

        reg.school_mut(a.code)
            .unwrap()
            .course_mut(&rust)
            .unwrap()
            .title = "Changed".into();

        assert_eq!(
            reg.school(a.code).unwrap().course(&rust).unwrap().title,
            "Changed"
        );
        assert_eq!(
            reg.school(b.code).unwrap().course(&rust).unwrap().title,
            "Rust Programming"
        );
    }

    #[test]
    fn trims_surrounding_whitespace_from_name_and_address() {
        let mut reg = Registry::seeded(1);
        let made = create(
            &mut reg,
            NewSchool {
                name: "  Web3 Academy  ".into(),
                ..request()
            },
        )
        .expect("valid");
        assert_eq!(reg.school(made.code).unwrap().name, "Web3 Academy");
    }

    #[test]
    fn rejects_a_school_name_that_is_too_short() {
        let mut reg = Registry::seeded(1);
        let got = create(
            &mut reg,
            NewSchool {
                name: "ab".into(),
                ..request()
            },
        );
        assert!(matches!(got, Err(AppError::Validation(_))));
        assert_eq!(reg.count(), 0, "nothing was created");
    }

    #[test]
    fn rejects_a_bad_address() {
        let mut reg = Registry::seeded(1);
        let got = create(
            &mut reg,
            NewSchool {
                address: "abc".into(),
                ..request()
            },
        );
        assert!(matches!(got, Err(AppError::Validation(_))));
        assert_eq!(reg.count(), 0);
    }

    #[test]
    fn rejects_bad_owner_details() {
        let mut reg = Registry::seeded(1);
        for owner in [
            Contact::new("A", "ada@example.com", "08031234567"),
            Contact::new("Ada Obi", "not-an-email", "08031234567"),
            Contact::new("Ada Obi", "ada@example.com", "123"),
        ] {
            let got = create(&mut reg, NewSchool { owner, ..request() });
            assert!(matches!(got, Err(AppError::Validation(_))));
        }
        assert_eq!(reg.count(), 0);
    }

    #[test]
    fn a_rejected_request_does_not_consume_a_manager_id() {
        let mut reg = Registry::seeded(1);
        let _ = create(
            &mut reg,
            NewSchool {
                name: "ab".into(),
                ..request()
            },
        );
        let made = create(&mut reg, request()).expect("valid");
        assert_eq!(made.manager.number(), 1, "the failed attempt burned an ID");
    }
}
