//! Grading scales.
//!
//! Each course owns a template, editable by the teacher assigned to it. That
//! makes [`GradingTemplate::new`] the most safety-critical function in the
//! program: a template with a gap or an overlap in it silently mis-grades every
//! student in the course, and nothing downstream would notice. So the
//! constructor is the only way to build one, and it refuses anything that does
//! not cover `0..=100` exactly once.
//!
//! Grades are never stored — only raw scores are. A letter is derived through
//! whatever template the course holds *now*, so editing a scale re-grades the
//! whole course instantly and there is no such thing as a stale grade.

use std::borrow::Cow;

use crate::errors::TemplateError;

/// One row of a grading scale, inclusive at both ends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Band {
    pub letter: char,
    pub label: Cow<'static, str>,
    pub min: u8,
    pub max: u8,
}

impl Band {
    pub fn new(letter: char, label: impl Into<Cow<'static, str>>, min: u8, max: u8) -> Self {
        Self {
            letter: letter.to_ascii_uppercase(),
            label: label.into(),
            min,
            max,
        }
    }

    pub fn contains(&self, score: u8) -> bool {
        (self.min..=self.max).contains(&score)
    }
}

/// Returned by [`GradingTemplate::grade_for`] only if the internal invariant
/// were ever violated. Keeping it as a value rather than a panic means a bug
/// here degrades to a visible `?` on screen instead of killing the session.
static UNCLASSIFIED: Band = Band {
    letter: '?',
    label: Cow::Borrowed("unclassified"),
    min: 0,
    max: 100,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GradingTemplate {
    /// Sorted descending by `min`, contiguous, covering `0..=100`.
    bands: Vec<Band>,
    pass_mark: u8,
}

impl GradingTemplate {
    /// The scale every course starts with.
    ///
    /// Ten questions worth ten points each means scores are always multiples
    /// of ten, so the bands are cut on multiples of ten too — otherwise a band
    /// like `45..=49` could never be awarded to anyone.
    pub fn default_scale() -> Self {
        let bands = vec![
            Band::new('A', "Distinction", 90, 100),
            Band::new('B', "Very good", 80, 89),
            Band::new('C', "Good", 70, 79),
            Band::new('D', "Credit", 60, 69),
            Band::new('E', "Pass", 50, 59),
            Band::new('F', "Fail", 0, 49),
        ];
        // Constructed from known-good input; the fallback keeps this total
        // without an `unwrap` on a path that can also be reached in release.
        Self::new(bands, 50).unwrap_or_else(|_| Self {
            bands: vec![UNCLASSIFIED.clone()],
            pass_mark: 50,
        })
    }

    /// Validates a candidate scale and takes ownership of it.
    ///
    /// `pass_mark` is a `u16` so that "101" arrives as an out-of-range value to
    /// be reported, rather than having already wrapped into something plausible.
    pub fn new(mut bands: Vec<Band>, pass_mark: u16) -> Result<Self, TemplateError> {
        if bands.len() < 2 {
            return Err(TemplateError::TooFewBands { count: bands.len() });
        }

        for b in &bands {
            if b.min > b.max {
                return Err(TemplateError::InvertedBand {
                    letter: b.letter,
                    min: b.min,
                    max: b.max,
                });
            }
        }

        for (i, b) in bands.iter().enumerate() {
            if bands[..i].iter().any(|other| other.letter == b.letter) {
                return Err(TemplateError::DuplicateLetter(b.letter));
            }
        }

        // Highest band first, so the scale reads the way it is printed.
        bands.sort_by_key(|b| std::cmp::Reverse(b.min));

        let highest = bands.iter().map(|b| b.max).max().unwrap_or(0);
        if highest != 100 {
            return Err(TemplateError::MissingCeiling { highest });
        }
        let lowest = bands.iter().map(|b| b.min).min().unwrap_or(0);
        if lowest != 0 {
            return Err(TemplateError::MissingFloor { lowest });
        }

        // Walk neighbouring pairs: the lower band must stop exactly one point
        // below where the upper one starts.
        for pair in bands.windows(2) {
            let (upper, lower) = (&pair[0], &pair[1]);
            if lower.max >= upper.min {
                return Err(TemplateError::Overlap {
                    upper: upper.letter,
                    lower: lower.letter,
                    at: upper.min,
                });
            }
            if u16::from(lower.max) + 1 != u16::from(upper.min) {
                return Err(TemplateError::Gap {
                    after: lower.max,
                    before: upper.min,
                });
            }
        }

        if pass_mark > 100 {
            return Err(TemplateError::PassMarkOutOfRange(pass_mark));
        }
        let pass_mark = pass_mark as u8;

        // A pass mark inside a band would split it: two students with the same
        // letter, one passing and one not.
        if !bands.iter().any(|b| b.min == pass_mark) {
            let band = bands
                .iter()
                .find(|b| b.contains(pass_mark))
                .map(|b| b.letter)
                .unwrap_or('?');
            return Err(TemplateError::PassMarkOffBoundary { pass_mark, band });
        }

        Ok(Self { bands, pass_mark })
    }

    pub fn bands(&self) -> &[Band] {
        &self.bands
    }

    pub fn pass_mark(&self) -> u8 {
        self.pass_mark
    }

    /// Total by construction: the bands cover `0..=100` and the score is
    /// clamped into that range.
    pub fn grade_for(&self, score: u8) -> &Band {
        let score = score.min(100);
        self.bands
            .iter()
            .find(|b| b.contains(score))
            .unwrap_or(&UNCLASSIFIED)
    }

    pub fn passed(&self, score: u8) -> bool {
        score >= self.pass_mark
    }

    /// Bands no student could ever be awarded, given that scores only land on
    /// multiples of `step`.
    ///
    /// Advisory, not an error — an unusual scale may be deliberate. The CLI
    /// prints this as a warning after a successful save.
    pub fn unreachable_bands(&self, step: u8) -> Vec<char> {
        if step == 0 {
            return Vec::new();
        }
        self.bands
            .iter()
            .filter(|b| !(b.min..=b.max).any(|s| s % step == 0))
            .map(|b| b.letter)
            .collect()
    }
}

impl Default for GradingTemplate {
    fn default() -> Self {
        Self::default_scale()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bands(spec: &[(char, u8, u8)]) -> Vec<Band> {
        spec.iter()
            .map(|&(l, min, max)| Band::new(l, "band", min, max))
            .collect()
    }

    fn valid() -> Vec<Band> {
        bands(&[('A', 50, 100), ('F', 0, 49)])
    }

    // ---- the default scale ----

    #[test]
    fn default_scale_is_valid_and_has_six_bands() {
        let t = GradingTemplate::default_scale();
        assert_eq!(t.bands().len(), 6);
        assert_eq!(t.pass_mark(), 50);
        assert_eq!(t, GradingTemplate::default());
    }

    #[test]
    fn default_scale_grades_every_boundary() {
        let t = GradingTemplate::default_scale();
        for (score, letter) in [
            (0, 'F'),
            (49, 'F'),
            (50, 'E'),
            (59, 'E'),
            (60, 'D'),
            (69, 'D'),
            (70, 'C'),
            (79, 'C'),
            (80, 'B'),
            (89, 'B'),
            (90, 'A'),
            (100, 'A'),
        ] {
            assert_eq!(t.grade_for(score).letter, letter, "score {score}");
        }
    }

    #[test]
    fn default_scale_pass_boundary_is_exact() {
        let t = GradingTemplate::default_scale();
        assert!(!t.passed(49));
        assert!(t.passed(50));
        assert!(t.passed(100));
    }

    #[test]
    fn no_default_band_is_unreachable_with_ten_point_scoring() {
        assert!(
            GradingTemplate::default_scale()
                .unreachable_bands(10)
                .is_empty()
        );
    }

    #[test]
    fn scores_above_one_hundred_clamp_rather_than_fall_through() {
        let t = GradingTemplate::default_scale();
        assert_eq!(t.grade_for(255).letter, 'A');
    }

    // ---- accepted templates ----

    #[test]
    fn accepts_a_minimal_two_band_scale() {
        let t = GradingTemplate::new(valid(), 50).expect("valid");
        assert_eq!(t.grade_for(49).letter, 'F');
        assert_eq!(t.grade_for(50).letter, 'A');
    }

    #[test]
    fn bands_are_sorted_highest_first_regardless_of_input_order() {
        let t = GradingTemplate::new(bands(&[('F', 0, 49), ('C', 50, 79), ('A', 80, 100)]), 50)
            .expect("valid");
        let letters: Vec<char> = t.bands().iter().map(|b| b.letter).collect();
        assert_eq!(letters, vec!['A', 'C', 'F']);
    }

    #[test]
    fn pass_mark_of_zero_is_allowed() {
        let t = GradingTemplate::new(valid(), 0).expect("valid");
        assert!(t.passed(0));
    }

    #[test]
    fn a_single_point_band_is_allowed() {
        let t = GradingTemplate::new(bands(&[('A', 100, 100), ('F', 0, 99)]), 100).expect("valid");
        assert_eq!(t.grade_for(99).letter, 'F');
        assert_eq!(t.grade_for(100).letter, 'A');
        assert!(!t.passed(99));
        assert!(t.passed(100));
    }

    #[test]
    fn band_letters_are_normalised_to_uppercase() {
        let t = GradingTemplate::new(bands(&[('a', 50, 100), ('f', 0, 49)]), 50).expect("valid");
        assert_eq!(t.bands()[0].letter, 'A');
    }

    // ---- rejected templates ----

    #[test]
    fn rejects_too_few_bands() {
        assert_eq!(
            GradingTemplate::new(vec![], 50),
            Err(TemplateError::TooFewBands { count: 0 })
        );
        assert_eq!(
            GradingTemplate::new(bands(&[('A', 0, 100)]), 50),
            Err(TemplateError::TooFewBands { count: 1 })
        );
    }

    #[test]
    fn rejects_an_inverted_band() {
        assert_eq!(
            GradingTemplate::new(bands(&[('A', 100, 50), ('F', 0, 49)]), 50),
            Err(TemplateError::InvertedBand {
                letter: 'A',
                min: 100,
                max: 50
            })
        );
    }

    #[test]
    fn rejects_a_duplicate_letter() {
        assert_eq!(
            GradingTemplate::new(bands(&[('A', 50, 100), ('A', 0, 49)]), 50),
            Err(TemplateError::DuplicateLetter('A'))
        );
    }

    #[test]
    fn rejects_a_gap_and_names_the_uncovered_range() {
        // 70..=79 belongs to nobody.
        let got = GradingTemplate::new(bands(&[('A', 80, 100), ('F', 0, 69)]), 80);
        assert_eq!(
            got,
            Err(TemplateError::Gap {
                after: 69,
                before: 80
            })
        );
        assert!(got.unwrap_err().to_string().contains("70..=79"));
    }

    #[test]
    fn rejects_overlapping_bands() {
        assert_eq!(
            GradingTemplate::new(bands(&[('A', 50, 100), ('F', 0, 60)]), 50),
            Err(TemplateError::Overlap {
                upper: 'A',
                lower: 'F',
                at: 50
            })
        );
    }

    #[test]
    fn rejects_a_scale_that_does_not_reach_zero() {
        assert_eq!(
            GradingTemplate::new(bands(&[('A', 50, 100), ('F', 10, 49)]), 50),
            Err(TemplateError::MissingFloor { lowest: 10 })
        );
    }

    #[test]
    fn rejects_a_scale_that_does_not_reach_one_hundred() {
        assert_eq!(
            GradingTemplate::new(bands(&[('A', 50, 90), ('F', 0, 49)]), 50),
            Err(TemplateError::MissingCeiling { highest: 90 })
        );
    }

    #[test]
    fn rejects_a_scale_that_overshoots_one_hundred() {
        assert_eq!(
            GradingTemplate::new(bands(&[('A', 50, 200), ('F', 0, 49)]), 50),
            Err(TemplateError::MissingCeiling { highest: 200 })
        );
    }

    #[test]
    fn rejects_a_pass_mark_above_one_hundred() {
        assert_eq!(
            GradingTemplate::new(valid(), 101),
            Err(TemplateError::PassMarkOutOfRange(101))
        );
        assert_eq!(
            GradingTemplate::new(valid(), 65_535),
            Err(TemplateError::PassMarkOutOfRange(65_535))
        );
    }

    #[test]
    fn rejects_a_pass_mark_inside_a_band() {
        // 75 sits in the middle of A (50..=100): two students would share a
        // letter while one passed and the other failed.
        assert_eq!(
            GradingTemplate::new(valid(), 75),
            Err(TemplateError::PassMarkOffBoundary {
                pass_mark: 75,
                band: 'A'
            })
        );
    }

    #[test]
    fn rejects_a_pass_mark_of_one_hundred_against_a_wider_top_band() {
        assert_eq!(
            GradingTemplate::new(GradingTemplate::default_scale().bands().to_vec(), 100),
            Err(TemplateError::PassMarkOffBoundary {
                pass_mark: 100,
                band: 'A'
            })
        );
    }

    // ---- unreachable-band advice ----

    #[test]
    fn flags_bands_no_score_can_land_in() {
        // 45..=49 contains no multiple of 10.
        let t = GradingTemplate::new(bands(&[('A', 50, 100), ('D', 45, 49), ('F', 0, 44)]), 50)
            .expect("structurally valid");
        assert_eq!(t.unreachable_bands(10), vec!['D']);
    }

    #[test]
    fn an_unreachable_band_is_a_warning_not_a_rejection() {
        assert!(
            GradingTemplate::new(bands(&[('A', 50, 100), ('D', 45, 49), ('F', 0, 44)]), 50).is_ok()
        );
    }

    #[test]
    fn every_band_is_reachable_at_step_one() {
        let t = GradingTemplate::default_scale();
        assert!(t.unreachable_bands(1).is_empty());
    }

    #[test]
    fn step_of_zero_reports_nothing_instead_of_dividing_by_zero() {
        assert!(
            GradingTemplate::default_scale()
                .unreachable_bands(0)
                .is_empty()
        );
    }

    #[test]
    fn band_contains_is_inclusive_at_both_ends() {
        let b = Band::new('C', "Good", 70, 79);
        assert!(b.contains(70));
        assert!(b.contains(79));
        assert!(!b.contains(69));
        assert!(!b.contains(80));
    }
}
