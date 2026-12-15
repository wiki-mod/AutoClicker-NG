// SPDX-License-Identifier: AGPL-3.0-or-later

use std::fmt;

#[derive(Clone, Copy)]
pub struct Delay {
    pub amount: u32,
    pub milliseconds: u32,
    pub unit: Option<&'static str>,
}

impl Delay {
    pub fn from_milliseconds(milliseconds: u32) -> Self {
        Self {
            amount: milliseconds,
            milliseconds,
            unit: None,
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let Some(separator) =
            text.find(|character: char| character == ',' || character.is_ascii_alphabetic())
        else {
            return text.parse().ok().map(Self::from_milliseconds);
        };
        let (amount, suffix) = text.split_at(separator);
        let (unit, multiplier) = named_unit(suffix.strip_prefix(',').unwrap_or(suffix).trim())?;
        let amount: u32 = amount.trim().parse().ok()?;
        Some(Self {
            amount,
            milliseconds: amount.checked_mul(multiplier)?,
            unit: Some(unit),
        })
    }
}

pub fn named_unit(text: &str) -> Option<(&'static str, u32)> {
    [("ms", 1), ("s", 1_000), ("m", 60_000), ("h", 3_600_000)]
        .into_iter()
        .find(|(name, _)| text.eq_ignore_ascii_case(name))
}

impl fmt::Display for Delay {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.amount)?;
        if let Some(unit) = self.unit {
            write!(formatter, ",{unit}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interprets_optional_units_and_checks_overflow() {
        for (text, millis) in [
            ("38", 38),
            ("38,ms", 38),
            ("39,s", 39_000),
            ("1,m", 60_000),
            ("1,h", 3_600_000),
            (" 39, S ", 39_000),
            ("65 ms", 65),
        ] {
            assert_eq!(Delay::parse(text).unwrap().milliseconds, millis);
        }
        for text in ["1,,h", "1,", "-1,s", "4294967295,s", "39,d"] {
            assert!(Delay::parse(text).is_none());
        }
    }
}
