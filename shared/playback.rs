// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::actions::{Action, Input};
use std::num::NonZeroU32;
use std::time::{Duration, Instant};

pub(crate) struct Playback {
    actions: Vec<Action>,
    index: usize,
    remaining: Option<u32>,
    due: Instant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AfterAction {
    Continue,
    NextLoop,
    Finished,
}

impl Playback {
    pub(crate) fn new(
        actions: Vec<Action>,
        loops: Option<NonZeroU32>,
        now: Instant,
    ) -> Option<Self> {
        let due = now + Duration::from_millis(u64::from(actions.first()?.delay));
        Some(Self {
            actions,
            index: 0,
            remaining: loops.map(NonZeroU32::get),
            due,
        })
    }

    pub(crate) fn next(&mut self, now: Instant) -> Option<(Input, AfterAction)> {
        if self.remaining == Some(0) || now < self.due {
            return None;
        }
        let input = self.actions[self.index].input;
        self.index += 1;
        let after = if self.index == self.actions.len() {
            if let Some(remaining) = &mut self.remaining {
                *remaining -= 1;
                if *remaining == 0 {
                    return Some((input, AfterAction::Finished));
                }
            }
            self.index = 0;
            AfterAction::NextLoop
        } else {
            AfterAction::Continue
        };
        self.due += Duration::from_millis(u64::from(self.actions[self.index].delay));
        Some((input, after))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_delays_through_the_first_action_and_loop_boundary() {
        let now = Instant::now();
        let press = Input::Key {
            code: 87,
            extended: false,
            pressed: true,
        };
        let release = Input::Key {
            code: 87,
            extended: false,
            pressed: false,
        };
        let mut playback = Playback::new(
            vec![
                Action {
                    delay: 10,
                    input: press,
                },
                Action {
                    delay: 20,
                    input: release,
                },
            ],
            NonZeroU32::new(2),
            now,
        )
        .unwrap();
        let at = |millis| now + Duration::from_millis(millis);
        assert_eq!(playback.next(at(9)), None);
        assert_eq!(playback.next(at(10)), Some((press, AfterAction::Continue)));
        assert_eq!(playback.next(at(29)), None);
        assert_eq!(
            playback.next(at(30)),
            Some((release, AfterAction::NextLoop))
        );
        assert_eq!(playback.next(at(39)), None);
        assert_eq!(playback.next(at(40)), Some((press, AfterAction::Continue)));
        assert_eq!(
            playback.next(at(60)),
            Some((release, AfterAction::Finished))
        );
        assert_eq!(playback.next(at(61)), None);
    }
    #[test]
    fn repeats_without_counting_down_when_endless_is_enabled() {
        let now = Instant::now();
        let input = Input::Mouse {
            x: 12,
            y: 34,
            action: crate::actions::MouseAction::Move,
        };
        let mut playback = Playback::new(vec![Action { delay: 0, input }], None, now).unwrap();
        for _ in 0..10 {
            assert_eq!(playback.next(now), Some((input, AfterAction::NextLoop)));
        }
    }
}
