//! The order the answers are dealt to a judge in. The system's chance gives it, and nothing else does: an order made of the time, of the
//! participants' own order or of a digest of a name tells whose answer stands under a number to whoever makes it once more.

use net::Randomness;

/// The system's chance.
pub(super) struct Chance;

impl Chance {
    /// How often a number two judges have alike is given to another answer. Far more than it takes, unless the judges are nearly as many as the answers.
    const TRIES: usize = 20_000;

    /// A number below `limit`, one as likely as another. None where the system gives no random bytes, which nothing here may guess its way around.
    fn below(limit: usize) -> Option<usize> {
        let limit = u64::try_from(limit).ok().filter(|limit| *limit > 0)?;
        // What is over the last whole run of `limit` is drawn again: taken, it would make the first numbers likelier than the rest.
        let fair = u64::MAX - u64::MAX % limit;
        loop {
            let drawn = u64::from_le_bytes(Randomness::bytes(8)?.try_into().ok()?);
            if drawn < fair {
                return usize::try_from(drawn % limit).ok();
            }
        }
    }

    /// The numbers from 0 up to `count` in a random order.
    pub(super) fn order(count: usize) -> Option<Vec<usize>> {
        let mut order: Vec<usize> = (0..count).collect();
        for last in (1..count).rev() {
            order.swap(last, Self::below(last + 1)?);
        }
        Some(order)
    }

    /// An order of its own for each of `judges`. No answer stands under one number with two of them, so that they cannot compare by the number; where the
    /// judges are nearly as many as the answers there may be no such orders, and chance alone decides.
    pub(super) fn orders(judges: usize, count: usize) -> Option<Vec<Vec<usize>>> {
        let mut dealt: Vec<Vec<usize>> = Vec::with_capacity(judges);
        for _ in 0..judges {
            let mut order = Self::order(count)?;
            for _ in 0..Self::TRIES {
                let alike = (0..count).find(|at| dealt.iter().any(|before| before.get(*at) == order.get(*at)));
                let Some(at) = alike else { break };
                order.swap(at, Self::below(count)?);
            }
            dealt.push(order);
        }
        Some(dealt)
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a failed test stops at the violated invariant")]

    use super::Chance;

    #[test]
    fn every_order_holds_each_answer_once() {
        for count in [0, 1, 2, 10, 420] {
            let mut order = Chance::order(count).unwrap();
            order.sort_unstable();
            assert_eq!(order, (0..count).collect::<Vec<_>>());
        }
    }

    #[test]
    fn two_judges_have_no_answer_under_one_number() {
        for (judges, count) in [(2, 3), (4, 10), (6, 30)] {
            let orders = Chance::orders(judges, count).unwrap();
            assert_eq!(orders.len(), judges);
            for (at, one) in orders.iter().enumerate() {
                let mut whole = one.clone();
                whole.sort_unstable();
                assert_eq!(whole, (0..count).collect::<Vec<_>>());
                for other in &orders[at + 1..] {
                    assert!(one.iter().zip(other).all(|(left, right)| left != right), "{judges} judges, {count} answers");
                }
            }
        }
    }

    /// More judges than answers: no such orders are, and a judge gets one all the same.
    #[test]
    fn more_judges_than_answers_get_an_order_each() {
        let orders = Chance::orders(3, 1).unwrap();
        assert_eq!(orders, vec![vec![0]; 3]);
    }

    /// 6000 orders of 3: each of the 6 comes a thousand times or so. A chance that leans, or stands still, is far from it.
    #[test]
    fn one_order_is_as_likely_as_another() {
        let mut came = std::collections::BTreeMap::new();
        for _ in 0..6_000 {
            *came.entry(Chance::order(3).unwrap()).or_insert(0) += 1;
        }
        assert_eq!(came.len(), 6);
        assert!(came.values().all(|times| (800..1_200).contains(times)), "{came:?}");
    }
}
