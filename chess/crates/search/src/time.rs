//! Turning a chess clock into a time budget for one move.

use std::time::Duration;

#[derive(Clone, Copy, Debug)]
pub struct Budget {
    /// Do not start another iteration once well into this.
    pub soft: Duration,
    /// Abort the search here.
    pub hard: Duration,
}

/// `overhead` is kept back for communication delays.
pub fn budget(
    remaining: Duration,
    increment: Duration,
    moves_to_go: Option<u32>,
    overhead: Duration,
) -> Budget {
    let floor = Duration::from_millis(1);
    let available = remaining.saturating_sub(overhead);
    let moves = moves_to_go.unwrap_or(25).clamp(1, 50);
    // Never commit more than 70% of the clock to one move.
    let cap = (available * 7 / 10).max(floor);
    let soft = (available / moves + increment * 3 / 4).min(cap).max(floor);
    let hard = (soft * 4).min(cap).max(floor);
    Budget { soft, hard }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_exceeds_the_clock() {
        let ms = Duration::from_millis;
        for remaining in [0, 1, 5, 30, 31, 100, 1_000, 60_000] {
            for inc in [0, 100, 10_000] {
                for mtg in [None, Some(1), Some(40)] {
                    let b = budget(ms(remaining), ms(inc), mtg, ms(30));
                    assert!(b.soft <= b.hard);
                    assert!(
                        b.hard <= ms(remaining).max(ms(1)),
                        "{remaining} {inc} {mtg:?}"
                    );
                }
            }
        }
    }
}
