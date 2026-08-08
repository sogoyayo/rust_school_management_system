//! Storage. Holds state, enforces no business rules.
//!
//! The registry is multi-tenant: it owns many [`School`]s, and a school owns
//! everything inside it. Nothing is shared, so `RUST` at one school is a
//! different course — different teacher, different grading scale — from `RUST`
//! at another.
//!
//! Person IDs are allocated from *global* counters. That makes `TCH-001`
//! unique across the whole system, which in turn lets a login resolve its
//! tenant with a single hash lookup instead of searching every school.
//!
//! The one invariant enforced here rather than in a service is the
//! teacher→courses secondary index: [`School::link_teacher`] and
//! [`School::unlink_teacher`] update the course *and* the index together, so
//! the two cannot drift apart.

use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::domain::attempt::AttemptLog;
use crate::domain::course::Course;
use crate::domain::ids::{CourseCode, ManagerId, SchoolCode, StudentId, TeacherId};
use crate::domain::people::{Manager, Student, Teacher};
use crate::errors::AppError;

/// One tenant.
#[derive(Debug, Clone)]
pub struct School {
    pub code: SchoolCode,
    pub name: String,
    pub address: String,
    /// Set at creation and never transferable — hence no setter.
    pub manager: Manager,
    /// `BTreeMap` so every listing renders in the same order without sorting.
    pub courses: BTreeMap<CourseCode, Course>,
    pub teachers: HashMap<TeacherId, Teacher>,
    pub students: HashMap<StudentId, Student>,

    /// Secondary index: "which courses does this teacher hold?" in O(1)
    /// rather than a scan of every course.
    teacher_courses: HashMap<TeacherId, HashSet<CourseCode>>,
    /// Nested so a lookup needs no owned tuple key — no allocation per read.
    attempts: HashMap<StudentId, HashMap<CourseCode, AttemptLog>>,
    graduations: HashMap<StudentId, HashSet<CourseCode>>,
}

impl School {
    pub fn new(
        code: SchoolCode,
        name: impl Into<String>,
        address: impl Into<String>,
        manager: Manager,
        courses: Vec<Course>,
    ) -> Self {
        Self {
            code,
            name: name.into(),
            address: address.into(),
            manager,
            courses: courses.into_iter().map(|c| (c.code.clone(), c)).collect(),
            teachers: HashMap::new(),
            students: HashMap::new(),
            teacher_courses: HashMap::new(),
            attempts: HashMap::new(),
            graduations: HashMap::new(),
        }
    }

    // ---- lookups ----

    pub fn course(&self, code: &CourseCode) -> Result<&Course, AppError> {
        self.courses
            .get(code)
            .ok_or_else(|| AppError::CourseNotFound(code.clone()))
    }

    pub fn course_mut(&mut self, code: &CourseCode) -> Result<&mut Course, AppError> {
        self.courses
            .get_mut(code)
            .ok_or_else(|| AppError::CourseNotFound(code.clone()))
    }

    pub fn teacher(&self, id: TeacherId) -> Result<&Teacher, AppError> {
        self.teachers.get(&id).ok_or(AppError::TeacherNotFound(id))
    }

    pub fn student(&self, id: StudentId) -> Result<&Student, AppError> {
        self.students.get(&id).ok_or(AppError::StudentNotFound(id))
    }

    pub fn student_mut(&mut self, id: StudentId) -> Result<&mut Student, AppError> {
        self.students
            .get_mut(&id)
            .ok_or(AppError::StudentNotFound(id))
    }

    // ---- teacher ↔ course, kept in step ----

    /// Points a course at a teacher and records it in the index. Callers must
    /// have checked that the course is free; this is storage, not policy.
    pub(crate) fn link_teacher(&mut self, teacher: TeacherId, code: &CourseCode) {
        if let Some(course) = self.courses.get_mut(code) {
            course.teacher = Some(teacher);
            self.teacher_courses
                .entry(teacher)
                .or_default()
                .insert(code.clone());
        }
    }

    pub(crate) fn unlink_teacher(&mut self, code: &CourseCode) -> Option<TeacherId> {
        let course = self.courses.get_mut(code)?;
        let previous = course.teacher.take()?;
        if let Some(set) = self.teacher_courses.get_mut(&previous) {
            set.remove(code);
            if set.is_empty() {
                self.teacher_courses.remove(&previous);
            }
        }
        Some(previous)
    }

    /// The teacher's courses, in the same deterministic order as any other
    /// course listing.
    pub fn courses_of(&self, teacher: TeacherId) -> Vec<&Course> {
        match self.teacher_courses.get(&teacher) {
            Some(codes) => self
                .courses
                .values()
                .filter(|c| codes.contains(&c.code))
                .collect(),
            None => Vec::new(),
        }
    }

    pub fn teaches(&self, teacher: TeacherId, code: &CourseCode) -> bool {
        self.teacher_courses
            .get(&teacher)
            .is_some_and(|s| s.contains(code))
    }

    /// Students holding a given course.
    pub fn roster(&self, code: &CourseCode) -> Vec<&Student> {
        let mut roster: Vec<&Student> = self
            .students
            .values()
            .filter(|s| s.is_enrolled_in(code))
            .collect();
        roster.sort_by_key(|s| s.id);
        roster
    }

    // ---- attempts ----

    pub fn attempts(&self, student: StudentId, code: &CourseCode) -> Option<&AttemptLog> {
        self.attempts.get(&student)?.get(code)
    }

    pub(crate) fn attempts_mut(
        &mut self,
        student: StudentId,
        code: &CourseCode,
    ) -> &mut AttemptLog {
        self.attempts
            .entry(student)
            .or_default()
            .entry(code.clone())
            .or_default()
    }

    pub fn live_score(&self, student: StudentId, code: &CourseCode) -> Option<u8> {
        self.attempts(student, code)
            .and_then(|log| log.live_score())
    }

    // ---- graduation marks ----

    pub fn is_graduated(&self, student: StudentId, code: &CourseCode) -> bool {
        self.graduations
            .get(&student)
            .is_some_and(|s| s.contains(code))
    }

    pub(crate) fn set_graduated(&mut self, student: StudentId, code: &CourseCode) {
        self.graduations
            .entry(student)
            .or_default()
            .insert(code.clone());
    }

    pub(crate) fn clear_graduated(&mut self, student: StudentId, code: &CourseCode) -> bool {
        match self.graduations.get_mut(&student) {
            Some(set) => set.remove(code),
            None => false,
        }
    }

    /// Erases a student's history for one course.
    ///
    /// Used when they drop it: keeping a stale score and graduation mark for a
    /// course they no longer hold would let a re-enrolment inherit a grade
    /// nobody re-earned.
    pub(crate) fn forget_record(&mut self, student: StudentId, code: &CourseCode) {
        if let Some(log) = self.attempts.get_mut(&student) {
            log.remove(code);
        }
        self.clear_graduated(student, code);
    }

    /// Every student currently marked as graduated in a given course.
    pub fn graduates_of(&self, code: &CourseCode) -> Vec<StudentId> {
        let mut ids: Vec<StudentId> = self
            .graduations
            .iter()
            .filter(|(_, codes)| codes.contains(code))
            .map(|(id, _)| *id)
            .collect();
        ids.sort();
        ids
    }

    /// Students sorted by ID, for stable listings.
    pub fn students_sorted(&self) -> Vec<&Student> {
        let mut all: Vec<&Student> = self.students.values().collect();
        all.sort_by_key(|s| s.id);
        all
    }

    pub fn teachers_sorted(&self) -> Vec<&Teacher> {
        let mut all: Vec<&Teacher> = self.teachers.values().collect();
        all.sort_by_key(|t| t.id);
        all
    }
}

/// Owns every school and routes IDs to the school they belong to.
#[derive(Debug)]
pub struct Registry {
    schools: HashMap<SchoolCode, School>,
    manager_index: HashMap<ManagerId, SchoolCode>,
    teacher_index: HashMap<TeacherId, SchoolCode>,
    student_index: HashMap<StudentId, SchoolCode>,
    next_manager: u32,
    next_teacher: u32,
    next_student: u32,
    rng: u64,
}

impl Registry {
    pub fn new() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x5EED);
        Self::seeded(nanos)
    }

    /// Deterministic constructor, so tests can rely on the codes generated.
    pub fn seeded(seed: u64) -> Self {
        Self {
            schools: HashMap::new(),
            manager_index: HashMap::new(),
            teacher_index: HashMap::new(),
            student_index: HashMap::new(),
            next_manager: 0,
            next_teacher: 0,
            next_student: 0,
            rng: seed | 1,
        }
    }

    // ---- ID allocation ----

    pub(crate) fn next_manager_id(&mut self) -> ManagerId {
        self.next_manager += 1;
        ManagerId::from_number(self.next_manager)
    }

    pub(crate) fn next_teacher_id(&mut self) -> TeacherId {
        self.next_teacher += 1;
        TeacherId::from_number(self.next_teacher)
    }

    pub(crate) fn next_student_id(&mut self) -> StudentId {
        self.next_student += 1;
        StudentId::from_number(self.next_student)
    }

    /// A four-digit code not already in use.
    ///
    /// Entropy comes from an LCG stirred with the wall clock and run through
    /// `DefaultHasher` — the standard library's answer to needing a random
    /// number without a `rand` dependency. The linear probe at the end is what
    /// guarantees this terminates rather than merely being very likely to.
    pub(crate) fn fresh_school_code(&mut self) -> SchoolCode {
        for _ in 0..64 {
            self.rng = self
                .rng
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let mut hasher = DefaultHasher::new();
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.subsec_nanos())
                .unwrap_or(0);
            (self.rng, now).hash(&mut hasher);
            let code = SchoolCode::from_number(1000 + (hasher.finish() % 9000) as u16);
            if !self.schools.contains_key(&code) {
                return code;
            }
        }
        (1000..=9999)
            .map(SchoolCode::from_number)
            .find(|c| !self.schools.contains_key(c))
            .unwrap_or(SchoolCode::from_number(0))
    }

    // ---- schools ----

    pub(crate) fn insert_school(&mut self, school: School) {
        self.manager_index.insert(school.manager.id, school.code);
        self.schools.insert(school.code, school);
    }

    pub fn school(&self, code: SchoolCode) -> Result<&School, AppError> {
        self.schools
            .get(&code)
            .ok_or(AppError::SchoolNotFound(code))
    }

    pub(crate) fn school_mut(&mut self, code: SchoolCode) -> Result<&mut School, AppError> {
        self.schools
            .get_mut(&code)
            .ok_or(AppError::SchoolNotFound(code))
    }

    pub fn count(&self) -> usize {
        self.schools.len()
    }

    pub fn is_empty(&self) -> bool {
        self.schools.is_empty()
    }

    /// All schools, ordered by code for stable listings.
    pub fn schools(&self) -> Vec<&School> {
        let mut all: Vec<&School> = self.schools.values().collect();
        all.sort_by_key(|s| s.code);
        all
    }

    // ---- tenant routing ----

    pub fn school_of_manager(&self, id: ManagerId) -> Result<SchoolCode, AppError> {
        self.manager_index
            .get(&id)
            .copied()
            .ok_or(AppError::ManagerNotFound(id))
    }

    pub fn school_of_teacher(&self, id: TeacherId) -> Result<SchoolCode, AppError> {
        self.teacher_index
            .get(&id)
            .copied()
            .ok_or(AppError::TeacherNotFound(id))
    }

    pub fn school_of_student(&self, id: StudentId) -> Result<SchoolCode, AppError> {
        self.student_index
            .get(&id)
            .copied()
            .ok_or(AppError::StudentNotFound(id))
    }

    pub(crate) fn index_teacher(&mut self, id: TeacherId, school: SchoolCode) {
        self.teacher_index.insert(id, school);
    }

    pub(crate) fn index_student(&mut self, id: StudentId, school: SchoolCode) {
        self.student_index.insert(id, school);
    }

    /// The isolation gate. Every service that takes a teacher ID and a school
    /// runs this first, so an ID from another tenant is refused even if the
    /// menu would never have offered it.
    pub fn assert_teacher_at(&self, id: TeacherId, school: SchoolCode) -> Result<(), AppError> {
        let owner = self.school_of_teacher(id)?;
        if owner == school {
            Ok(())
        } else {
            Err(AppError::WrongSchool {
                id: id.to_string(),
                belongs_to: owner,
                used_at: school,
            })
        }
    }

    pub fn assert_student_at(&self, id: StudentId, school: SchoolCode) -> Result<(), AppError> {
        let owner = self.school_of_student(id)?;
        if owner == school {
            Ok(())
        } else {
            Err(AppError::WrongSchool {
                id: id.to_string(),
                belongs_to: owner,
                used_at: school,
            })
        }
    }
}

impl Default for Registry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::people::Contact;
    use crate::seed;

    fn manager(n: u32) -> Manager {
        Manager {
            id: ManagerId::from_number(n),
            contact: Contact::new("Ada Obi", "ada@example.com", "08031234567"),
        }
    }

    fn school(code: u16) -> School {
        School::new(
            SchoolCode::from_number(code),
            "Web3 Academy",
            "12 Admiralty Way, Lekki",
            manager(1),
            seed::catalogue(),
        )
    }

    fn code(s: &str) -> CourseCode {
        CourseCode::new(s).expect("valid code")
    }

    fn student(n: u32) -> Student {
        Student::new(
            StudentId::from_number(n),
            Contact::new("Bola Ade", "bola@example.com", "08031234567"),
        )
    }

    // ---- ID allocation ----

    #[test]
    fn ids_are_allocated_from_one_upward_per_kind() {
        let mut r = Registry::seeded(1);
        assert_eq!(r.next_manager_id(), ManagerId::from_number(1));
        assert_eq!(r.next_manager_id(), ManagerId::from_number(2));
        assert_eq!(r.next_teacher_id(), TeacherId::from_number(1));
        assert_eq!(r.next_student_id(), StudentId::from_number(1));
        assert_eq!(r.next_student_id(), StudentId::from_number(2));
    }

    #[test]
    fn person_ids_are_global_so_two_schools_never_collide() {
        let mut r = Registry::seeded(1);
        r.insert_school(school(1111));
        let first = r.next_teacher_id();
        r.insert_school(school(2222));
        let second = r.next_teacher_id();
        assert_ne!(first, second);
    }

    // ---- school codes ----

    #[test]
    fn generated_school_codes_are_always_four_digits() {
        let mut r = Registry::seeded(42);
        for _ in 0..200 {
            let c = r.fresh_school_code();
            assert_eq!(c.to_string().len(), "WEB3-1234".len());
            assert!((1000..=9999).contains(&c.number()));
        }
    }

    #[test]
    fn a_fresh_code_never_collides_with_an_existing_school() {
        let mut r = Registry::seeded(7);
        for _ in 0..50 {
            let c = r.fresh_school_code();
            let mut s = school(0);
            s.code = c;
            r.insert_school(s);
        }
        assert_eq!(r.count(), 50, "every generated code was distinct");
    }

    /// Exhausts the random path entirely: with every code taken but one, the
    /// linear probe must still find it rather than spinning.
    #[test]
    fn the_probe_finds_the_last_free_code() {
        let mut r = Registry::seeded(3);
        for n in 1000..=9999u16 {
            if n == 5000 {
                continue;
            }
            let mut s = school(0);
            s.code = SchoolCode::from_number(n);
            r.insert_school(s);
        }
        assert_eq!(r.fresh_school_code(), SchoolCode::from_number(5000));
    }

    // ---- tenant routing ----

    #[test]
    fn an_unknown_id_is_not_found_rather_than_wrong_school() {
        let r = Registry::seeded(1);
        assert_eq!(
            r.school_of_teacher(TeacherId::from_number(9)),
            Err(AppError::TeacherNotFound(TeacherId::from_number(9)))
        );
        assert_eq!(
            r.school_of_student(StudentId::from_number(9)),
            Err(AppError::StudentNotFound(StudentId::from_number(9)))
        );
        assert_eq!(
            r.school_of_manager(ManagerId::from_number(9)),
            Err(AppError::ManagerNotFound(ManagerId::from_number(9)))
        );
    }

    #[test]
    fn insert_school_indexes_its_manager() {
        let mut r = Registry::seeded(1);
        r.insert_school(school(1111));
        assert_eq!(
            r.school_of_manager(ManagerId::from_number(1)),
            Ok(SchoolCode::from_number(1111))
        );
    }

    #[test]
    fn assert_at_accepts_the_owning_school_and_refuses_another() {
        let mut r = Registry::seeded(1);
        r.insert_school(school(1111));
        let t = TeacherId::from_number(1);
        r.index_teacher(t, SchoolCode::from_number(1111));

        assert_eq!(
            r.assert_teacher_at(t, SchoolCode::from_number(1111)),
            Ok(())
        );
        assert_eq!(
            r.assert_teacher_at(t, SchoolCode::from_number(2222)),
            Err(AppError::WrongSchool {
                id: "TCH-001".into(),
                belongs_to: SchoolCode::from_number(1111),
                used_at: SchoolCode::from_number(2222),
            })
        );
    }

    #[test]
    fn missing_school_is_reported_not_silently_created() {
        let r = Registry::seeded(1);
        assert_eq!(
            r.school(SchoolCode::from_number(1234)).err(),
            Some(AppError::SchoolNotFound(SchoolCode::from_number(1234)))
        );
        assert!(r.is_empty());
    }

    /// The clock-seeded constructor the binary actually uses. Everything else
    /// here uses `seeded()` for determinism, so this is the one place `new()`
    /// gets exercised at all.
    #[test]
    fn the_clock_seeded_registry_starts_empty_and_issues_valid_codes() {
        let mut r = Registry::new();
        assert!(r.is_empty());
        assert_eq!(r.count(), 0);

        let code = r.fresh_school_code();
        assert!((1000..=9999).contains(&code.number()), "{code}");

        assert!(Registry::default().is_empty());
    }

    #[test]
    fn two_clock_seeded_registries_do_not_march_in_lockstep() {
        // Not a randomness guarantee — just that the seed is not a constant.
        let a: Vec<u16> = (0..8)
            .map(|_| Registry::new().fresh_school_code().number())
            .collect();
        assert!(
            a.iter().any(|&n| n != a[0]),
            "every code was identical: {a:?}"
        );
    }

    #[test]
    fn schools_list_in_code_order() {
        let mut r = Registry::seeded(1);
        for c in [3333u16, 1111, 2222] {
            let mut s = school(c);
            s.code = SchoolCode::from_number(c);
            r.insert_school(s);
        }
        let codes: Vec<u16> = r.schools().iter().map(|s| s.code.number()).collect();
        assert_eq!(codes, vec![1111, 2222, 3333]);
    }

    // ---- the teacher→courses index ----

    #[test]
    fn linking_updates_both_the_course_and_the_index() {
        let mut s = school(1111);
        let t = TeacherId::from_number(1);
        s.link_teacher(t, &code("RUST"));

        assert_eq!(s.course(&code("RUST")).unwrap().teacher, Some(t));
        assert!(s.teaches(t, &code("RUST")));
        assert_eq!(s.courses_of(t).len(), 1);
    }

    #[test]
    fn unlinking_clears_both_and_reports_who_was_removed() {
        let mut s = school(1111);
        let t = TeacherId::from_number(1);
        s.link_teacher(t, &code("RUST"));

        assert_eq!(s.unlink_teacher(&code("RUST")), Some(t));
        assert_eq!(s.course(&code("RUST")).unwrap().teacher, None);
        assert!(!s.teaches(t, &code("RUST")));
        assert!(s.courses_of(t).is_empty());
    }

    #[test]
    fn unlinking_an_unassigned_or_unknown_course_is_a_no_op() {
        let mut s = school(1111);
        assert_eq!(s.unlink_teacher(&code("RUST")), None);
        assert_eq!(s.unlink_teacher(&code("NOSUCH")), None);
    }

    #[test]
    fn linking_an_unknown_course_changes_nothing() {
        let mut s = school(1111);
        let t = TeacherId::from_number(1);
        s.link_teacher(t, &code("NOSUCH"));
        assert!(s.courses_of(t).is_empty());
    }

    #[test]
    fn a_teacher_may_hold_several_courses_listed_deterministically() {
        let mut s = school(1111);
        let t = TeacherId::from_number(1);
        s.link_teacher(t, &code("WEB3"));
        s.link_teacher(t, &code("RUST"));

        let held: Vec<String> = s.courses_of(t).iter().map(|c| c.code.to_string()).collect();
        assert_eq!(
            held,
            vec!["RUST", "WEB3"],
            "BTreeMap order, not insertion order"
        );
    }

    #[test]
    fn courses_of_an_unknown_teacher_is_empty_not_an_error() {
        let s = school(1111);
        assert!(s.courses_of(TeacherId::from_number(99)).is_empty());
        assert!(!s.teaches(TeacherId::from_number(99), &code("RUST")));
    }

    // ---- attempts and graduations ----

    #[test]
    fn attempts_start_absent_and_are_created_on_demand() {
        let mut s = school(1111);
        let stu = StudentId::from_number(1);
        assert!(s.attempts(stu, &code("RUST")).is_none());
        assert_eq!(s.live_score(stu, &code("RUST")), None);

        s.attempts_mut(stu, &code("RUST")).push(vec![], 70);
        assert_eq!(s.live_score(stu, &code("RUST")), Some(70));
        assert_eq!(s.attempts(stu, &code("RUST")).map(|l| l.count()), Some(1));
    }

    #[test]
    fn attempts_are_scoped_per_student_and_per_course() {
        let mut s = school(1111);
        let (a, b) = (StudentId::from_number(1), StudentId::from_number(2));
        s.attempts_mut(a, &code("RUST")).push(vec![], 90);

        assert_eq!(s.live_score(a, &code("RUST")), Some(90));
        assert_eq!(s.live_score(a, &code("WEB3")), None);
        assert_eq!(s.live_score(b, &code("RUST")), None);
    }

    #[test]
    fn graduation_marks_can_be_set_and_cleared() {
        let mut s = school(1111);
        let stu = StudentId::from_number(1);
        assert!(!s.is_graduated(stu, &code("RUST")));

        s.set_graduated(stu, &code("RUST"));
        assert!(s.is_graduated(stu, &code("RUST")));
        assert!(!s.is_graduated(stu, &code("WEB3")));

        assert!(s.clear_graduated(stu, &code("RUST")));
        assert!(!s.is_graduated(stu, &code("RUST")));
        assert!(!s.clear_graduated(stu, &code("RUST")), "already cleared");
        assert!(!s.clear_graduated(StudentId::from_number(9), &code("RUST")));
    }

    #[test]
    fn graduates_of_lists_marked_students_in_id_order() {
        let mut s = school(1111);
        for n in [3u32, 1, 2] {
            s.set_graduated(StudentId::from_number(n), &code("RUST"));
        }
        s.set_graduated(StudentId::from_number(4), &code("WEB3"));

        let ids: Vec<u32> = s
            .graduates_of(&code("RUST"))
            .iter()
            .map(|i| i.number())
            .collect();
        assert_eq!(ids, vec![1, 2, 3]);
    }

    // ---- rosters and listings ----

    #[test]
    fn roster_contains_only_students_holding_the_course_in_id_order() {
        let mut s = school(1111);
        for n in [2u32, 1, 3] {
            let mut stu = student(n);
            if n != 3 {
                stu.add_enrolment(code("RUST"));
            }
            s.students.insert(stu.id, stu);
        }
        let ids: Vec<u32> = s
            .roster(&code("RUST"))
            .iter()
            .map(|s| s.id.number())
            .collect();
        assert_eq!(ids, vec![1, 2]);
    }

    #[test]
    fn sorted_listings_are_stable() {
        let mut s = school(1111);
        for n in [3u32, 1, 2] {
            s.students.insert(StudentId::from_number(n), student(n));
            s.teachers.insert(
                TeacherId::from_number(n),
                Teacher {
                    id: TeacherId::from_number(n),
                    contact: Contact::new("T", "t@example.com", "08031234567"),
                },
            );
        }
        assert_eq!(
            s.students_sorted()
                .iter()
                .map(|s| s.id.number())
                .collect::<Vec<_>>(),
            vec![1, 2, 3]
        );
        assert_eq!(
            s.teachers_sorted()
                .iter()
                .map(|t| t.id.number())
                .collect::<Vec<_>>(),
            vec![1, 2, 3]
        );
    }

    #[test]
    fn a_new_school_carries_the_seeded_catalogue() {
        let s = school(1111);
        assert_eq!(s.courses.len(), 5);
        assert!(s.course(&code("RUST")).is_ok());
        assert_eq!(
            s.course(&code("NOSUCH")).err(),
            Some(AppError::CourseNotFound(code("NOSUCH")))
        );
    }

    #[test]
    fn unknown_people_are_reported_by_id() {
        let s = school(1111);
        assert_eq!(
            s.teacher(TeacherId::from_number(9)).err(),
            Some(AppError::TeacherNotFound(TeacherId::from_number(9)))
        );
        assert_eq!(
            s.student(StudentId::from_number(9)).err(),
            Some(AppError::StudentNotFound(StudentId::from_number(9)))
        );
    }
}
