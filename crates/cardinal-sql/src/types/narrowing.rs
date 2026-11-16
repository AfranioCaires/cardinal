//! Detection of type changes that can lose data, used to flag destructive migrations.

use super::SqlType;

impl SqlType {
    /// Whether changing a column from `self` to `new` can lose or reject existing data.
    ///
    /// Widening conversions (a smaller integer to a larger one, any number to `Text`,
    /// `Real` to `Double`, `Date` to a timestamp, `Boolean` to an integer) are not
    /// narrowing. Shrinking an integer rank, a decimal's precision or scale, or a text
    /// length is. Types that are `Missing` or `Unknown` are never reported, since nothing
    /// is known about them, and unrelated pairs such as `Text` to `Integer` are treated
    /// as narrowing.
    pub fn is_narrowing(&self, new: &SqlType) -> bool {
        use SqlType::*;
        let (from, to) = (self.base(), new.base());
        if from == to {
            return false;
        }
        let int_rank = |t: &SqlType| match t {
            SmallInt => Some(1u8),
            Integer => Some(2),
            BigInt => Some(3),
            _ => None,
        };
        let int_digits = |r: u8| match r {
            1 => 5u32,
            2 => 10,
            _ => 19,
        };
        match (&from, &to) {
            (Missing, _) | (_, Missing) | (Unknown(_), _) | (_, Unknown(_)) => false,
            (_, Text) | (_, Varchar(None)) => false,
            (x, y) if int_rank(x).is_some() && int_rank(y).is_some() => int_rank(y) < int_rank(x),
            (x, Decimal { precision, scale }) if int_rank(x).is_some() => {
                precision.is_some_and(|p| {
                    p.saturating_sub(scale.unwrap_or(0)) < int_digits(int_rank(x).unwrap_or(3))
                })
            }
            (x, Double) if int_rank(x).is_some() => false,
            (
                Decimal {
                    precision: p1,
                    scale: s1,
                },
                Decimal {
                    precision: p2,
                    scale: s2,
                },
            ) => match (p1, p2) {
                (_, None) => false,
                (None, Some(_)) => true,
                (Some(p1), Some(p2)) => {
                    let (s1, s2) = (s1.unwrap_or(0), s2.unwrap_or(0));
                    s2 < s1 || p2.saturating_sub(s2) < p1.saturating_sub(s1)
                }
            },
            (Real, Double) => false,
            (
                Money,
                Decimal {
                    precision: None, ..
                },
            ) => false,
            (Char(from_len) | Varchar(from_len), Char(to_len) | Varchar(to_len)) => {
                match (from_len, to_len) {
                    (_, None) => false,
                    (None, Some(_)) => true,
                    (Some(from_len), Some(to_len)) => to_len < from_len,
                }
            }
            (Date, Timestamp | TimestampTz) => false,
            (Timestamp, TimestampTz) | (TimestampTz, Timestamp) => false,
            (Boolean, x) if int_rank(x).is_some() => false,
            _ => true,
        }
    }
}
