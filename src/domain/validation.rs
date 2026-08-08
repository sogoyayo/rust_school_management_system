//! Field-shape rules.
//!
//! Lives in the domain rather than the CLI so both layers can apply the same
//! definition of "a name". The CLI uses these to re-prompt; the services use
//! them to refuse, which is what keeps a rule true even when it is reached by
//! some path the menus never offer.

/// Names: letters plus the punctuation that appears in real ones.
pub fn person_name(s: &str) -> Result<(), String> {
    let len = s.chars().count();
    if !(2..=50).contains(&len) {
        return Err("name must be 2-50 characters".into());
    }
    if !s
        .chars()
        .all(|c| c.is_alphabetic() || matches!(c, ' ' | '-' | '\'' | '.'))
    {
        return Err("name may only contain letters, spaces, hyphens and apostrophes".into());
    }
    Ok(())
}

pub fn school_name(s: &str) -> Result<(), String> {
    let len = s.chars().count();
    if (3..=80).contains(&len) {
        Ok(())
    } else {
        Err("school name must be 3-80 characters".into())
    }
}

pub fn address(s: &str) -> Result<(), String> {
    let len = s.chars().count();
    if (5..=120).contains(&len) {
        Ok(())
    } else {
        Err("address must be 5-120 characters".into())
    }
}

/// Deliberately shallow: enough structure to catch a typo, not an attempt to
/// implement RFC 5322.
pub fn email(s: &str) -> Result<(), String> {
    let bad = || "email must look like name@example.com".to_string();
    let Some((local, domain)) = s.split_once('@') else {
        return Err(bad());
    };
    if local.is_empty() || domain.is_empty() || s.matches('@').count() != 1 {
        return Err(bad());
    }
    match domain.rsplit_once('.') {
        Some((host, tld)) if !host.is_empty() && tld.len() >= 2 => Ok(()),
        _ => Err(bad()),
    }
}

pub fn phone(s: &str) -> Result<(), String> {
    if s.chars()
        .any(|c| !c.is_ascii_digit() && !matches!(c, '+' | ' ' | '-' | '(' | ')'))
    {
        return Err("phone may only contain digits and + - ( ) spaces".into());
    }
    let digits = s.chars().filter(|c| c.is_ascii_digit()).count();
    if (7..=15).contains(&digits) {
        Ok(())
    } else {
        Err("phone must contain 7-15 digits".into())
    }
}

pub fn question_text(s: &str) -> Result<(), String> {
    let len = s.chars().count();
    if (5..=200).contains(&len) {
        Ok(())
    } else {
        Err("question text must be 5-200 characters".into())
    }
}

pub fn answer_text(s: &str) -> Result<(), String> {
    let len = s.chars().count();
    if (1..=100).contains(&len) {
        Ok(())
    } else {
        Err("answer must be 1-100 characters".into())
    }
}

pub fn course_title(s: &str) -> Result<(), String> {
    let len = s.chars().count();
    if (3..=60).contains(&len) {
        Ok(())
    } else {
        Err("course title must be 3-60 characters".into())
    }
}

pub fn grade_label(s: &str) -> Result<(), String> {
    let len = s.chars().count();
    if (1..=30).contains(&len) {
        Ok(())
    } else {
        Err("grade label must be 1-30 characters".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn person_name_rules() {
        assert!(person_name("Ada Obi").is_ok());
        assert!(person_name("O'Neill-Smith").is_ok());
        assert!(person_name("Ng").is_ok()); // exactly the minimum
        assert!(person_name(&"a".repeat(50)).is_ok()); // exactly the maximum
        assert!(person_name("A").is_err());
        assert!(person_name(&"a".repeat(51)).is_err());
        assert!(person_name("Ada2").is_err());
        assert!(person_name("Ada@Obi").is_err());
    }

    #[test]
    fn school_name_rules() {
        assert!(school_name("Web3 Academy").is_ok());
        assert!(school_name("abc").is_ok());
        assert!(school_name(&"a".repeat(80)).is_ok());
        assert!(school_name("ab").is_err());
        assert!(school_name(&"a".repeat(81)).is_err());
    }

    #[test]
    fn address_rules() {
        assert!(address("12 Admiralty Way, Lekki").is_ok());
        assert!(address("abcde").is_ok());
        assert!(address(&"a".repeat(120)).is_ok());
        assert!(address("abcd").is_err());
        assert!(address(&"a".repeat(121)).is_err());
    }

    #[test]
    fn email_rules() {
        assert!(email("ada@web3academy.ng").is_ok());
        assert!(email("a.b@sub.domain.co.uk").is_ok());
        assert!(email("ada").is_err());
        assert!(email("@example.com").is_err());
        assert!(email("ada@").is_err());
        assert!(email("ada@example").is_err()); // no dot in the domain
        assert!(email("ada@@example.com").is_err());
        assert!(email("ada@.com").is_err());
        assert!(email("ada@example.c").is_err()); // top-level domain too short
    }

    #[test]
    fn phone_rules() {
        assert!(phone("08031234567").is_ok());
        assert!(phone("+234 803 123 4567").is_ok());
        assert!(phone("(080) 312-3456").is_ok());
        assert!(phone("1234567").is_ok()); // exactly 7 digits
        assert!(phone("123456789012345").is_ok()); // exactly 15
        assert!(phone("123456").is_err());
        assert!(phone("1234567890123456").is_err());
        assert!(phone("0803abc4567").is_err());
    }

    #[test]
    fn question_and_answer_text_rules() {
        assert!(question_text("What is a borrow?").is_ok());
        assert!(question_text("hi").is_err());
        assert!(question_text(&"a".repeat(201)).is_err());
        assert!(answer_text("mut").is_ok());
        assert!(answer_text("").is_err());
        assert!(answer_text(&"a".repeat(101)).is_err());
    }

    #[test]
    fn course_title_and_grade_label_rules() {
        assert!(course_title("Rust Programming").is_ok());
        assert!(course_title("ab").is_err());
        assert!(course_title(&"a".repeat(61)).is_err());
        assert!(grade_label("Distinction").is_ok());
        assert!(grade_label("").is_err());
        assert!(grade_label(&"a".repeat(31)).is_err());
    }
}
