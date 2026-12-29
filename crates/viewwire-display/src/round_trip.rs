//! The round-trip time to the app, measured with `Ping` and `Pong` on the
//! display's own clock.
//!
//! A ping is never sent on its own once the first has been: on a mobile
//! network, a message wakes the radio, which then stays in its connected,
//! power-hungry state for seconds after the last byte, so a ping every
//! few seconds on an idle connection would keep the radio on, drain the
//! battery, and use data for nothing the user asked for. The display
//! sends one ping as a connection opens, to have a round-trip time at
//! all, and after that only beside another message it sends anyway, such
//! as a pointer or a key event, when the radio is already on: the ping
//! rides along, and the app's pong comes back while the radio still is.
//! An idle connection sends no ping, and the last round trip measured is
//! shown until there is traffic again.

use std::collections::VecDeque;

/// The least time between two pings, in milliseconds, however busy the
/// connection is.
pub const PING_INTERVAL_MS: f64 = 2000.0;
/// The most pings that wait for their pong at once. A ping beyond it
/// forgets the oldest, whose pong is then ignored.
pub const MAX_OUTSTANDING: usize = 4;
/// How many of the latest round trips the median is taken over.
pub const SAMPLES: usize = 5;
/// After a ping has waited this long for its pong, in milliseconds, the
/// round-trip time is no longer known.
pub const STALE_MS: f64 = 3.0 * PING_INTERVAL_MS;

/// The round-trip time that the display knows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoundTrip {
    /// The latest round trip, in milliseconds.
    pub latest: f64,
    /// The median of the last [`SAMPLES`] round trips, in milliseconds.
    pub median: f64,
}

/// The pings of one connection and the round trips they measured. Times
/// are in milliseconds on a monotonic clock that the caller supplies.
#[derive(Debug)]
pub struct RoundTrips {
    next_id: u32,
    last_ping: Option<f64>,
    /// The id of each ping that waits for its pong, and when it was sent,
    /// oldest first.
    outstanding: VecDeque<(u32, f64)>,
    /// The latest round trips, oldest first.
    samples: VecDeque<f64>,
}

impl Default for RoundTrips {
    fn default() -> Self {
        RoundTrips {
            next_id: 1,
            last_ping: None,
            outstanding: VecDeque::with_capacity(MAX_OUTSTANDING),
            samples: VecDeque::with_capacity(SAMPLES),
        }
    }
}

impl RoundTrips {
    /// Forgets every ping and round trip, as for a new connection, and
    /// makes a ping due at once.
    pub fn reset(&mut self) {
        let next_id = self.next_id;
        *self = RoundTrips::default();
        // A pong that crosses the reset is not taken for a new ping's.
        self.next_id = next_id;
    }

    /// The id of a ping to send at `now`, if one is due, which is then
    /// taken as sent. The first ping of a connection is due at once;
    /// after it, a ping is due only when `piggyback`, that is when the
    /// display has just sent another message, which woke the radio
    /// already (see the module's comment), and [`PING_INTERVAL_MS`] has
    /// passed since the last.
    pub fn ping_due(&mut self, now: f64, piggyback: bool) -> Option<u32> {
        if let Some(then) = self.last_ping
            && (!piggyback || now - then < PING_INTERVAL_MS)
        {
            return None;
        }
        self.last_ping = Some(now);
        let id = self.next_id;
        // Zero, the default on the wire, is never sent.
        self.next_id = self.next_id.checked_add(1).unwrap_or(1);
        if self.outstanding.len() == MAX_OUTSTANDING {
            self.outstanding.pop_front();
        }
        self.outstanding.push_back((id, now));
        Some(id)
    }

    /// Takes the pong for `id`, received at `now`. Returns false, and
    /// changes nothing, for an id that no ping waits for.
    pub fn pong(&mut self, id: u32, now: f64) -> bool {
        let Some(index) = self.outstanding.iter().position(|&(sent, _)| sent == id) else {
            return false;
        };
        let (_, sent_at) = self.outstanding[index];
        // A pong answers its ping and every one sent before it, whose
        // pongs are lost or late.
        self.outstanding.drain(..=index);
        if self.samples.len() == SAMPLES {
            self.samples.pop_front();
        }
        self.samples.push_back((now - sent_at).max(0.0));
        true
    }

    /// The round-trip time at `now`: none before the first pong, or while
    /// a ping has waited longer than [`STALE_MS`], as with an app that
    /// never answers.
    pub fn round_trip(&self, now: f64) -> Option<RoundTrip> {
        let latest = *self.samples.back()?;
        if self
            .outstanding
            .front()
            .is_some_and(|&(_, sent_at)| now - sent_at > STALE_MS)
        {
            return None;
        }
        let mut sorted: Vec<f64> = self.samples.iter().copied().collect();
        sorted.sort_by(f64::total_cmp);
        let middle = sorted.len() / 2;
        let median = if sorted.len().is_multiple_of(2) {
            (sorted[middle - 1] + sorted[middle]) / 2.0
        } else {
            sorted[middle]
        };
        Some(RoundTrip { latest, median })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pings_at_once_and_then_only_beside_other_messages() {
        let mut trips = RoundTrips::default();
        // The first ping goes on its own.
        assert_eq!(trips.ping_due(0.0, false), Some(1));
        // An idle connection never pings again, however long it waits.
        assert_eq!(trips.ping_due(2000.0, false), None);
        assert_eq!(trips.ping_due(600_000.0, false), None);
        // Beside another message, at most once an interval.
        assert_eq!(trips.ping_due(600_001.0, true), Some(2));
        assert_eq!(trips.ping_due(601_000.0, true), None);
        assert_eq!(trips.ping_due(602_001.0, true), Some(3));
        trips.reset();
        // A new connection pings at once, with ids not used before.
        assert_eq!(trips.ping_due(602_100.0, false), Some(4));
    }

    #[test]
    fn measures_round_trips_on_its_own_clock() {
        let mut trips = RoundTrips::default();
        assert_eq!(trips.round_trip(0.0), None);
        let id = trips.ping_due(100.0, true).unwrap();
        assert!(trips.pong(id, 142.0));
        assert_eq!(
            trips.round_trip(150.0),
            Some(RoundTrip {
                latest: 42.0,
                median: 42.0
            })
        );
        // The same pong again is ignored.
        assert!(!trips.pong(id, 300.0));
        let id = trips.ping_due(2100.0, true).unwrap();
        assert!(trips.pong(id, 2110.0));
        assert_eq!(
            trips.round_trip(2110.0),
            Some(RoundTrip {
                latest: 10.0,
                median: 26.0
            })
        );
    }

    #[test]
    fn the_median_is_of_the_last_samples() {
        let mut trips = RoundTrips::default();
        for (i, rtt) in [500.0, 1.0, 2.0, 3.0, 4.0, 100.0].into_iter().enumerate() {
            let at = i as f64 * PING_INTERVAL_MS;
            let id = trips.ping_due(at, true).unwrap();
            trips.pong(id, at + rtt);
        }
        // 500 is no longer among the last five.
        let trip = trips.round_trip(6.0 * PING_INTERVAL_MS).unwrap();
        assert_eq!(trip.latest, 100.0);
        assert_eq!(trip.median, 3.0);
    }

    #[test]
    fn ignores_stray_pongs() {
        let mut trips = RoundTrips::default();
        assert!(!trips.pong(0, 1.0));
        assert!(!trips.pong(77, 1.0));
        let id = trips.ping_due(0.0, true).unwrap();
        assert!(!trips.pong(id + 1, 5.0));
        assert_eq!(trips.round_trip(5.0), None);
    }

    #[test]
    fn bounds_the_pings_that_wait() {
        let mut trips = RoundTrips::default();
        let ids: Vec<u32> = (0..MAX_OUTSTANDING + 2)
            .map(|i| trips.ping_due(i as f64 * PING_INTERVAL_MS, true).unwrap())
            .collect();
        assert_eq!(trips.outstanding.len(), MAX_OUTSTANDING);
        // The oldest were forgotten.
        assert!(!trips.pong(ids[0], 1e6));
        assert!(!trips.pong(ids[1], 1e6));
        // A pong answers the pings before it too.
        assert!(trips.pong(ids[3], 1e6));
        assert!(!trips.pong(ids[2], 1e6));
        assert_eq!(trips.outstanding.len(), 2);
    }

    #[test]
    fn an_app_that_stops_answering_has_no_round_trip() {
        let mut trips = RoundTrips::default();
        let id = trips.ping_due(0.0, true).unwrap();
        trips.pong(id, 20.0);
        trips.ping_due(2000.0, true).unwrap();
        assert!(trips.round_trip(2000.0 + STALE_MS).is_some());
        assert_eq!(trips.round_trip(2001.0 + STALE_MS), None);
    }

    #[test]
    fn ids_wrap_around_without_zero() {
        let mut trips = RoundTrips {
            next_id: u32::MAX,
            ..RoundTrips::default()
        };
        assert_eq!(trips.ping_due(0.0, true), Some(u32::MAX));
        assert_eq!(trips.ping_due(PING_INTERVAL_MS, true), Some(1));
    }
}
