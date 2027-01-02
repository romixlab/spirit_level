//! [`Shard`]: one of several shares of the crates a run is split into.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// One share of the crates, `2/3`: the second of three.
///
/// [`Shard::split`] makes the shares, so `1/3`, `2/3` and `3/3` hold every crate exactly once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Shard {
    number: u16,
    of: u16,
}

impl Shard {
    /// The share `number` (from 1) of `of`; None when there is no such share
    pub fn new(number: u16, of: u16) -> Option<Self> {
        (1..=of).contains(&number).then_some(Self { number, of })
    }

    /// Every share of the split this one belongs to, in order
    pub fn all(self) -> impl Iterator<Item = Self> {
        let of = self.of;
        (1..=of).map(move |number| Self { number, of })
    }

    /// The items of every share of the split this one belongs to: runs of `items` in their order, cut where the sums
    /// of the weights come nearest to equal. Each item is in exactly one share; a share may be empty
    pub fn split<T>(self, items: impl IntoIterator<Item = (u64, T)>) -> Vec<Vec<T>> {
        let items: Vec<(u64, T)> = items.into_iter().collect();
        let total: u64 = items.iter().map(|(w, _)| w).sum();
        let mut shares: Vec<Vec<T>> = self.all().map(|_| Vec::new()).collect();
        let last = shares.len() - 1;
        let mut before = 0;
        for (weight, item) in items {
            // the share the middle of the item falls into
            let middle = u128::from(2 * before + weight) * u128::from(self.of);
            let share = middle / u128::from(2 * total).max(1);
            shares[usize::try_from(share).map_or(last, |s| s.min(last))].push(item);
            before += weight;
        }
        shares
    }

    /// The place of this share among those of [`Shard::split`]
    pub fn index(self) -> usize {
        usize::from(self.number) - 1
    }
}

impl fmt::Display for Shard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.number, self.of)
    }
}

impl FromStr for Shard {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        s.split_once('/')
            .and_then(|(n, of)| Self::new(n.parse().ok()?, of.parse().ok()?))
            .ok_or_else(|| format!("{s}: not a share such as 1/3, the first of three"))
    }
}

impl TryFrom<String> for Shard {
    type Error = String;

    fn try_from(s: String) -> Result<Self, String> {
        s.parse()
    }
}

impl From<Shard> for String {
    fn from(s: Shard) -> Self {
        s.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::Shard;

    #[test]
    fn the_shares_hold_every_item_once() {
        for of in 1..=7 {
            for len in 0..=15 {
                let first = Shard::new(1, of).expect("a first share");
                for weight in [|_| 0, |_| 1, |i| u64::from(i), |i| u64::from(100 - i)] {
                    let shares = first.split((0..len).map(|i: u32| (weight(i), i)));
                    assert_eq!(shares.len(), usize::from(of));
                    assert_eq!(shares.concat(), (0..len).collect::<Vec<_>>(), "{of}");
                }
            }
        }
    }

    #[test]
    fn the_cuts_follow_the_weights() {
        let first = Shard::new(1, 3).expect("a first share");
        let light_then_heavy = [1, 1, 2, 2, 6, 6].map(|w| (w, w));
        assert_eq!(
            first.split(light_then_heavy),
            [vec![1, 1, 2, 2], vec![6], vec![6]]
        );
    }

    #[test]
    fn only_a_share_that_exists_parses() {
        assert_eq!("2/3".parse(), Ok(Shard { number: 2, of: 3 }));
        for bad in ["0/3", "4/3", "1/0", "1", "a/b", "1/2/3", ""] {
            assert!(bad.parse::<Shard>().is_err(), "{bad}");
        }
    }
}
