//! A student's sitting of one course's quiz.
//!
//! Attempts are auto-scored on submission, so there is no in-progress state to
//! model — an `Attempt` only ever exists as a completed record. Retakes append
//! rather than overwrite: the history is kept, and the **last** entry is the
//! student's live standing, even when an earlier attempt scored higher.
//!
//! Only the raw score is stored. The letter grade is derived through the
//! course's current [`GradingTemplate`](crate::domain::grade::GradingTemplate),
//! so editing a scale re-grades history rather than leaving it stale.

use crate::domain::question::Answer;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attempt {
    /// 1-based sitting number, shown to the student as "attempt 2".
    pub number: usize,
    pub responses: Vec<Answer>,
    pub score: u8,
}

/// The full history for one student on one course.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AttemptLog {
    attempts: Vec<Attempt>,
}

impl AttemptLog {
    /// Records a sitting and returns it. The new attempt immediately becomes
    /// the live one.
    pub fn push(&mut self, responses: Vec<Answer>, score: u8) -> &Attempt {
        self.attempts.push(Attempt {
            number: self.attempts.len() + 1,
            responses,
            score,
        });
        // Just pushed, so the log is non-empty; the fallback keeps this total.
        self.attempts.last().unwrap_or(&PLACEHOLDER)
    }

    /// The attempt that counts.
    pub fn latest(&self) -> Option<&Attempt> {
        self.attempts.last()
    }

    /// The one before the live attempt, for "previous attempt: 60" lines.
    pub fn previous(&self) -> Option<&Attempt> {
        let n = self.attempts.len();
        if n >= 2 {
            self.attempts.get(n - 2)
        } else {
            None
        }
    }

    pub fn all(&self) -> &[Attempt] {
        &self.attempts
    }

    pub fn count(&self) -> usize {
        self.attempts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.attempts.is_empty()
    }

    /// The score that counts, if the student has sat the quiz at all.
    pub fn live_score(&self) -> Option<u8> {
        self.latest().map(|a| a.score)
    }

    /// Best score ever achieved — displayed alongside the live one so a student
    /// whose retake went down can see what happened.
    pub fn best_score(&self) -> Option<u8> {
        self.attempts.iter().map(|a| a.score).max()
    }
}

/// Unreachable fallback that keeps [`AttemptLog::push`] free of `unwrap`.
/// `static`, not `const`: a `const` would be inlined as a temporary and could
/// not be borrowed for the caller's lifetime.
static PLACEHOLDER: Attempt = Attempt {
    number: 0,
    responses: Vec::new(),
    score: 0,
};

#[cfg(test)]
mod tests {
    use super::*;

    fn answers(n: usize) -> Vec<Answer> {
        vec![Answer::Bool(true); n]
    }

    #[test]
    fn an_empty_log_reports_nothing() {
        let log = AttemptLog::default();
        assert!(log.is_empty());
        assert_eq!(log.count(), 0);
        assert_eq!(log.latest(), None);
        assert_eq!(log.previous(), None);
        assert_eq!(log.live_score(), None);
        assert_eq!(log.best_score(), None);
        assert!(log.all().is_empty());
    }

    #[test]
    fn attempts_are_numbered_from_one() {
        let mut log = AttemptLog::default();
        assert_eq!(log.push(answers(10), 60).number, 1);
        assert_eq!(log.push(answers(10), 80).number, 2);
        assert_eq!(log.push(answers(10), 70).number, 3);
        assert_eq!(log.count(), 3);
    }

    #[test]
    fn the_latest_attempt_is_the_live_one() {
        let mut log = AttemptLog::default();
        log.push(answers(10), 60);
        log.push(answers(10), 90);
        assert_eq!(log.live_score(), Some(90));
    }

    /// The counter-intuitive rule, stated as a test so it cannot drift: a
    /// retake supersedes even when it is worse.
    #[test]
    fn a_lower_retake_still_supersedes_a_higher_first_attempt() {
        let mut log = AttemptLog::default();
        log.push(answers(10), 90);
        log.push(answers(10), 40);
        assert_eq!(log.live_score(), Some(40));
        assert_eq!(log.best_score(), Some(90));
    }

    #[test]
    fn previous_reports_the_attempt_before_the_live_one() {
        let mut log = AttemptLog::default();
        log.push(answers(10), 60);
        assert_eq!(log.previous(), None, "nothing precedes the first attempt");
        log.push(answers(10), 80);
        assert_eq!(log.previous().map(|a| a.score), Some(60));
        log.push(answers(10), 50);
        assert_eq!(log.previous().map(|a| a.score), Some(80));
    }

    #[test]
    fn history_is_kept_in_order() {
        let mut log = AttemptLog::default();
        for s in [30, 60, 90] {
            log.push(answers(10), s);
        }
        let scores: Vec<u8> = log.all().iter().map(|a| a.score).collect();
        assert_eq!(scores, vec![30, 60, 90]);
    }

    #[test]
    fn responses_are_retained_for_review() {
        let mut log = AttemptLog::default();
        let submitted = vec![Answer::Choice(1), Answer::Text("mut".into())];
        log.push(submitted.clone(), 100);
        assert_eq!(log.latest().map(|a| a.responses.clone()), Some(submitted));
    }
}
