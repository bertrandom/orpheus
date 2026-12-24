//! A computer at the other end of the cable, or only a charger: the player
//! asks what to do with the connection (05 §7.11, Settings › USB › When
//! connected) once for each time the cable is put in. A charger gives VBUS
//! and nothing else; a computer sends SETUP packets.
//!
//! Stepped once a second with what the liveness check samples
//! ([`crate::liveness`]).

/// What changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    /// A computer talks to the player, for the first time since the cable
    /// was put in.
    Host,
    /// The cable is out.
    Unplugged,
}

/// Steps without VBUS until the cable counts as out (a loose plug or one
/// bad reading does not ask again, nor take the card from the computer).
const OUT_STEPS: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    /// The cable is in and [`Link::Host`] was reported (or need not be).
    Told,
    /// The cable is in, nobody has talked to the player yet.
    Waiting,
    /// This many steps without VBUS; the state before the first was `told`.
    Dropped {
        steps: u8,
        told: bool,
    },
    Out,
}

/// Four bytes or so: it lives in a resident task's state (the stack budget
/// counts in 256 B steps).
#[derive(Clone, Debug)]
pub struct HostWatch {
    state: State,
    /// The SETUP counter's low half when the cable was last out.
    setups: u16,
}

impl Default for HostWatch {
    fn default() -> Self {
        Self::new()
    }
}

impl HostWatch {
    /// A cable that is in when the player starts is not reported: a restart
    /// (an update, a test) goes on where the player was.
    #[must_use]
    pub const fn new() -> Self {
        HostWatch { state: State::Told, setups: 0 }
    }

    /// `vbus`: 5 V on the cable; `setups`: SETUP packets seen so far.
    pub fn step(&mut self, vbus: bool, setups: u32) -> Option<Link> {
        let setups = setups as u16;
        if !vbus {
            let (steps, told) = match self.state {
                State::Out => {
                    self.setups = setups;
                    return None;
                }
                State::Told => (1, true),
                State::Waiting => (1, false),
                State::Dropped { steps, told } => (steps + 1, told),
            };
            if steps < OUT_STEPS {
                self.state = State::Dropped { steps, told };
                return None;
            }
            self.state = State::Out;
            self.setups = setups;
            return Some(Link::Unplugged);
        }
        match self.state {
            State::Told | State::Dropped { told: true, .. } => self.state = State::Told,
            _ if setups != self.setups => {
                self.state = State::Told;
                return Some(Link::Host);
            }
            _ => self.state = State::Waiting,
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unplugged(setups: u32) -> HostWatch {
        let mut w = HostWatch::new();
        assert_eq!(w.step(false, setups), None);
        assert_eq!(w.step(false, setups), Some(Link::Unplugged));
        assert_eq!(w.step(false, setups), None, "once");
        w
    }

    /// Regression (2026-12-24, a player's owner): connected to a computer
    /// the player never asked what to do, and "When connected: File
    /// transfer" did nothing: no code of the firmware said that a computer
    /// is there.
    #[test]
    fn regress_a_computer_was_never_noticed() {
        let mut w = unplugged(7);
        assert_eq!(w.step(true, 7), None, "VBUS first");
        assert_eq!(w.step(true, 12), Some(Link::Host));
        // Other personalities (the card reader, after an eject the
        // developer channel) enumerate again: not asked again.
        for n in 13..60 {
            assert_eq!(w.step(true, n), None);
        }
        // The next time the cable is put in it is.
        assert_eq!(w.step(false, 60), None);
        assert_eq!(w.step(false, 60), Some(Link::Unplugged));
        assert_eq!(w.step(true, 64), Some(Link::Host), "enumerated within one step");
    }

    #[test]
    fn a_charger_is_not_a_computer() {
        let mut w = unplugged(3);
        for _ in 0..100 {
            assert_eq!(w.step(true, 3), None);
        }
        assert_eq!(w.step(true, 4), Some(Link::Host), "a hub's computer switched on later");
    }

    #[test]
    fn a_cable_in_at_the_start_and_a_short_drop_are_not_reported() {
        let mut w = HostWatch::new();
        for n in 0..20 {
            assert_eq!(w.step(true, n), None);
        }
        assert_eq!(w.step(false, 20), None);
        assert_eq!(w.step(true, 25), None);
        assert_eq!(w.step(false, 25), None);
        assert_eq!(w.step(true, 30), None);
    }
}
