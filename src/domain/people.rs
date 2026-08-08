//! The three kinds of person in a school.
//!
//! They share a [`Contact`] rather than repeating three identical name/email/
//! phone triples, so a change to what "contact details" means happens once.

use crate::domain::ids::{CourseCode, ManagerId, StudentId, TeacherId};

/// How many courses one student may hold at a time.
pub const MAX_ENROLMENTS: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contact {
    pub name: String,
    pub email: String,
    pub phone: String,
}

impl Contact {
    pub fn new(
        name: impl Into<String>,
        email: impl Into<String>,
        phone: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            email: email.into(),
            phone: phone.into(),
        }
    }
}

/// The sole owner of a school. Created with the school and not transferable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manager {
    pub id: ManagerId,
    pub contact: Contact,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Teacher {
    pub id: TeacherId,
    pub contact: Contact,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Student {
    pub id: StudentId,
    pub contact: Contact,
    /// Capped at [`MAX_ENROLMENTS`], so exactly one allocation ever happens.
    enrolments: Vec<CourseCode>,
}

impl Student {
    pub fn new(id: StudentId, contact: Contact) -> Self {
        Self {
            id,
            contact,
            enrolments: Vec::with_capacity(MAX_ENROLMENTS),
        }
    }

    pub fn enrolments(&self) -> &[CourseCode] {
        &self.enrolments
    }

    pub fn is_enrolled_in(&self, code: &CourseCode) -> bool {
        self.enrolments.iter().any(|c| c == code)
    }

    pub fn has_room(&self) -> bool {
        self.enrolments.len() < MAX_ENROLMENTS
    }

    /// Adds a course. Returns `false` if the student is full or already holds
    /// it — the caller turns that into the appropriate error, since only it
    /// knows which of the two happened.
    pub(crate) fn add_enrolment(&mut self, code: CourseCode) -> bool {
        if !self.has_room() || self.is_enrolled_in(&code) {
            return false;
        }
        self.enrolments.push(code);
        true
    }

    pub(crate) fn remove_enrolment(&mut self, code: &CourseCode) -> bool {
        let before = self.enrolments.len();
        self.enrolments.retain(|c| c != code);
        self.enrolments.len() != before
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn student() -> Student {
        Student::new(
            StudentId::from_number(1),
            Contact::new("Ada Obi", "ada@example.com", "08031234567"),
        )
    }

    fn code(s: &str) -> CourseCode {
        CourseCode::new(s).expect("valid code")
    }

    #[test]
    fn a_new_student_holds_nothing_and_has_room() {
        let s = student();
        assert!(s.enrolments().is_empty());
        assert!(s.has_room());
    }

    #[test]
    fn enrolment_vector_is_preallocated_to_the_cap() {
        // One allocation, never grown: the rule caps it at two.
        assert!(student().enrolments.capacity() >= MAX_ENROLMENTS);
    }

    #[test]
    fn accepts_up_to_the_cap_then_refuses() {
        let mut s = student();
        assert!(s.add_enrolment(code("RUST")));
        assert!(s.add_enrolment(code("SOLIDITY")));
        assert!(!s.has_room());
        assert!(!s.add_enrolment(code("WEB3")));
        assert_eq!(s.enrolments().len(), 2);
    }

    #[test]
    fn refuses_a_duplicate_even_with_room_to_spare() {
        let mut s = student();
        assert!(s.add_enrolment(code("RUST")));
        assert!(!s.add_enrolment(code("RUST")));
        assert_eq!(s.enrolments().len(), 1);
    }

    #[test]
    fn dropping_frees_a_slot() {
        let mut s = student();
        s.add_enrolment(code("RUST"));
        s.add_enrolment(code("SOLIDITY"));
        assert!(s.remove_enrolment(&code("RUST")));
        assert!(s.has_room());
        assert!(s.add_enrolment(code("WEB3")));
        assert_eq!(s.enrolments(), &[code("SOLIDITY"), code("WEB3")]);
    }

    #[test]
    fn dropping_something_not_held_reports_no_change() {
        let mut s = student();
        assert!(!s.remove_enrolment(&code("RUST")));
    }

    #[test]
    fn is_enrolled_in_matches_only_the_held_courses() {
        let mut s = student();
        s.add_enrolment(code("RUST"));
        assert!(s.is_enrolled_in(&code("RUST")));
        assert!(!s.is_enrolled_in(&code("WEB3")));
    }

    #[test]
    fn contact_details_are_shared_across_roles() {
        let c = Contact::new("Ada Obi", "ada@example.com", "08031234567");
        let m = Manager {
            id: ManagerId::from_number(1),
            contact: c.clone(),
        };
        let t = Teacher {
            id: TeacherId::from_number(1),
            contact: c.clone(),
        };
        assert_eq!(m.contact, t.contact);
        assert_eq!(m.contact.name, "Ada Obi");
    }
}
