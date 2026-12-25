//! A point in time, read from what the server sends.

/// Milliseconds of a day.
const DAY: i64 = 86_400_000;

/// Milliseconds since the Unix epoch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Moment(i64);

impl Moment {
    /// The moment `millis` after the epoch.
    #[must_use]
    pub const fn from_millis(millis: i64) -> Self {
        Self(millis)
    }

    /// The milliseconds since the epoch.
    #[must_use]
    pub const fn as_millis(self) -> i64 {
        self.0
    }

    /// Reads the form the api writes a date in, `2026-01-02T03:04:05.678Z`, the fraction being
    /// optional. `None` for any other text.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let (date, time) = text.strip_suffix('Z')?.split_once('T')?;
        let day = days_of(numbers(date, '-')?)?;
        let within = millis_of_day(time)?;
        Some(Self(day.checked_mul(DAY)?.checked_add(within)?))
    }

    /// The creation time a version 7 UUID starts with. The api gives a request such an id, made
    /// in the same call as its creation date, so a request just created shows the time of the
    /// server and not that of the device. `None` for another kind of id.
    #[must_use]
    pub fn of_uuid(uuid: &str) -> Option<Self> {
        let digits: String = uuid.chars().filter(|letter| *letter != '-').collect();
        let version = digits.chars().nth(12)?;
        let millis = i64::from_str_radix(digits.get(..12)?, 16).ok()?;
        (version == '7').then_some(Self(millis))
    }
}

/// The digits of `text` as a number: no sign and no space.
fn number(text: &str) -> Option<i64> {
    let digits = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    digits.then(|| text.parse().ok()).flatten()
}

/// Exactly three numbers between `separator`.
fn numbers(text: &str, separator: char) -> Option<[i64; 3]> {
    let parts: Option<Vec<i64>> = text.split(separator).map(number).collect();
    parts?.try_into().ok()
}

fn millis_of_day(time: &str) -> Option<i64> {
    let (clock, fraction) = time.split_once('.').unwrap_or((time, "0"));
    let [hours, minutes, seconds] = numbers(clock, ':')?;
    if hours > 23 || minutes > 59 || seconds > 60 {
        return None;
    }
    let total = hours
        .checked_mul(60)?
        .checked_add(minutes)?
        .checked_mul(60)?
        .checked_add(seconds)?;
    // The first three digits of the fraction, padded: ".5" is 500 ms.
    number(fraction)?;
    let padded: String = fraction.chars().chain("000".chars()).take(3).collect();
    total.checked_mul(1000)?.checked_add(number(&padded)?)
}

/// Days from the epoch to a date of the Gregorian calendar, with the year counted from March so
/// the leap day is its last.
fn days_of([year, month, day]: [i64; 3]) -> Option<i64> {
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || year > 9999 {
        return None;
    }
    let from_march = month.checked_add(9)?.checked_rem(12)?;
    let march_year = year.checked_sub(i64::from(month < 3))?;
    let leaps = march_year
        .div_euclid(4)
        .checked_sub(march_year.div_euclid(100))?
        .checked_add(march_year.div_euclid(400))?;
    let in_year = from_march
        .checked_mul(153)?
        .checked_add(2)?
        .div_euclid(5)
        .checked_add(day)?;
    march_year
        .checked_mul(365)?
        .checked_add(leaps)?
        .checked_add(in_year)?
        .checked_sub(719_469)
}

#[cfg(test)]
mod tests {
    use crate::domain::Moment;

    fn millis(text: &str) -> Option<i64> {
        Moment::parse(text).map(Moment::as_millis)
    }

    #[test]
    fn a_date_of_the_api_is_read() {
        assert_eq!(millis("1970-01-01T00:00:00.000Z"), Some(0));
        assert_eq!(millis("2000-02-29T00:00:00Z"), Some(951_782_400_000));
        assert_eq!(millis("2000-03-01T00:00:00Z"), Some(951_868_800_000));
        assert_eq!(millis("2025-12-31T23:59:59.999Z"), Some(1_767_225_599_999));
        assert_eq!(millis("2026-01-01T00:00:00.5Z"), Some(1_767_225_600_500));
    }

    #[test]
    fn another_text_is_no_date() {
        let texts = [
            "",
            "2026-01-01",
            "2026-13-01T00:00:00Z",
            "2026-01-01T24:00:00Z",
            "2026-01-01T00:00:00+02:00",
            "2026-01-01T00:00:00.xZ",
            "2026-01-01-01T00:00:00Z",
            "-026-01-01T00:00:00Z",
        ];
        assert_eq!(texts.map(millis), [None; 8]);
    }

    #[test]
    fn a_version_7_id_says_when_it_was_made_and_another_does_not() {
        let made = Moment::of_uuid("019b76da-a800-7000-8000-000000000000");
        assert_eq!(made.map(Moment::as_millis), Some(1_767_225_600_000));
        assert_eq!(
            Moment::of_uuid("123e4567-e89b-12d3-a456-426614174000"),
            None
        );
        assert_eq!(Moment::of_uuid("7"), None);
    }
}
