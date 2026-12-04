//! Login throttling (brute-force protection), shared by the API and the administration page.
//!
//! Two counters with a simple sliding window: one per **e-mail address** (protects an account against guesses,
//! wherever they come from) and one per **IP address** (limits an attacker trying many accounts). Only
//! failures count; a successful login resets the e-mail counter. In memory: restarting the server
//! resets the counters (enough here; a single instance is the target).
//!
//! **Atomic reservation**: [`Throttle::begin`] checks the limits *and* counts the attempt as a failure in one
//! locked step, before the (slow) password check. Checking first and recording afterwards let a burst of
//! concurrent requests all pass the check before any failure was recorded (N guesses per window instead of 5).
//! The returned [`Attempt`] is then settled: [`Attempt::failed`] keeps the count, [`Attempt::succeeded`] resets the
//! account and gives the IP its unit back, and dropping it unsettled (database error, aborted request) releases it.
//!
//! **IPv6**: counted per `/64` (one subscriber usually holds a whole `/64`; per address, an attacker would get
//! 2^64 fresh counters). IPv4-mapped IPv6 addresses count as their IPv4 address.
//!
//! **Memory bound**: at most `MAX_ENTRIES` counters. When full, finished windows are forgotten first, then
//! counters that block nothing, then IP counters; locked accounts are only forgotten as a last resort, so flooding
//! the map with fake attempts does not reset the counter of the account under attack.

use std::{
  collections::HashMap,
  net::IpAddr,
  sync::Mutex,
  time::{Duration, Instant},
};

const MAX_ENTRIES: usize = 50_000;

#[derive(Debug)]
struct Entry {
  failures: u32,
  since: Instant,
}

#[derive(Debug)]
pub struct Throttle {
  window: Duration,
  max_per_email: u32,
  max_per_ip: u32,
  entries: Mutex<HashMap<String, Entry>>,
}

impl Default for Throttle {
  fn default() -> Self {
    Self::with_limits(Duration::from_secs(15 * 60), 5, 20)
  }
}

fn email_key(email: &str) -> String {
  format!(
    "e:{}",
    email
      .trim()
      .to_lowercase()
      .chars()
      .take(254)
      .collect::<String>()
  )
}

/// IPv4: the address. IPv6: its `/64` prefix (IPv4-mapped: the IPv4 address). Anything else: as given.
fn ip_key(ip: &str) -> String {
  match ip.parse::<IpAddr>() {
    Ok(IpAddr::V6(v6)) => match v6.to_ipv4_mapped() {
      Some(v4) => format!("i:{v4}"),
      None => {
        let s = v6.segments();
        format!("i:{:x}:{:x}:{:x}:{:x}::/64", s[0], s[1], s[2], s[3])
      }
    },
    Ok(IpAddr::V4(v4)) => format!("i:{v4}"),
    Err(_) => format!("i:{ip}"),
  }
}

fn is_ip_key(key: &str) -> bool {
  key.starts_with("i:")
}

/// Login attempt counted by [`Throttle::begin`]; settle it with [`Attempt::failed`] or [`Attempt::succeeded`].
/// Dropped unsettled, it is not counted.
#[must_use = "settle the attempt with `failed()` or `succeeded()`"]
pub struct Attempt<'a> {
  throttle: &'a Throttle,
  email: String,
  ip: String,
  settled: bool,
}

impl Attempt<'_> {
  /// Wrong credentials: the attempt stays counted.
  pub fn failed(mut self) {
    self.settled = true;
  }

  /// Successful login: this account's counter starts again from zero; the IP only counts failures.
  pub fn succeeded(mut self) {
    self.settled = true;
    let mut map = self.throttle.lock();
    map.remove(&self.email);
    Throttle::give_back(&mut map, &self.ip);
  }
}

impl Drop for Attempt<'_> {
  fn drop(&mut self) {
    if !self.settled {
      let mut map = self.throttle.lock();
      Throttle::give_back(&mut map, &self.email);
      Throttle::give_back(&mut map, &self.ip);
    }
  }
}

impl Throttle {
  pub fn with_limits(window: Duration, max_per_email: u32, max_per_ip: u32) -> Self {
    Self {
      window,
      max_per_email,
      max_per_ip,
      entries: Mutex::new(HashMap::new()),
    }
  }

  fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Entry>> {
    self.entries.lock().unwrap_or_else(|p| p.into_inner())
  }

  fn limit_of(&self, key: &str) -> u32 {
    if is_ip_key(key) {
      self.max_per_ip
    } else {
      self.max_per_email
    }
  }

  fn give_back(map: &mut HashMap<String, Entry>, key: &str) {
    if let Some(e) = map.get_mut(key) {
      e.failures = e.failures.saturating_sub(1);
    }
  }

  /// Checks both limits and, if neither is reached, counts this attempt (in a single locked step).
  /// `Err(seconds)`: too many recent failures, try again after this delay.
  pub fn begin(&self, ip: &str, email: &str) -> Result<Attempt<'_>, u64> {
    let (email_key, ip_key) = (email_key(email), ip_key(ip));
    let mut map = self.lock();
    let wait = [&email_key, &ip_key]
      .iter()
      .filter_map(|key| {
        let e = map.get(key.as_str())?;
        let elapsed = e.since.elapsed();
        (elapsed < self.window && e.failures >= self.limit_of(key))
          .then(|| (self.window - elapsed).as_secs().max(1))
      })
      .max();
    if let Some(wait) = wait {
      return Err(wait);
    }
    if map.len() + 2 > MAX_ENTRIES {
      self.make_room(&mut map);
    }
    for key in [&email_key, &ip_key] {
      let e = map.entry(key.clone()).or_insert_with(|| Entry {
        failures: 0,
        since: Instant::now(),
      });
      if e.since.elapsed() >= self.window {
        *e = Entry {
          failures: 0,
          since: Instant::now(),
        };
      }
      e.failures += 1;
    }
    drop(map);
    Ok(Attempt {
      throttle: self,
      email: email_key,
      ip: ip_key,
      settled: false,
    })
  }

  /// Memory safeguard, from the least to the most useful counters: finished windows, counters that block
  /// nothing, IP counters, and only then everything.
  fn make_room(&self, map: &mut HashMap<String, Entry>) {
    let full = |m: &HashMap<String, Entry>| m.len() + 2 > MAX_ENTRIES;
    map.retain(|_, e| e.since.elapsed() < self.window);
    if full(map) {
      map.retain(|k, e| e.failures >= self.limit_of(k));
    }
    if full(map) {
      map.retain(|k, _| !is_ip_key(k));
    }
    if full(map) {
      map.clear();
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn throttle() -> Throttle {
    Throttle::with_limits(Duration::from_millis(200), 3, 5)
  }

  fn fail(t: &Throttle, ip: &str, email: &str) {
    t.begin(ip, email).expect("not throttled yet").failed();
  }

  fn failures(t: &Throttle, key: &str) -> u32 {
    t.lock().get(key).map_or(0, |e| e.failures)
  }

  #[test]
  fn blocks_an_account_after_too_many_failures_from_anywhere() {
    let t = throttle();
    for i in 0..3 {
      fail(&t, &format!("10.0.0.{i}"), "Moi@Exemple.fr");
    }
    // Other IP, e-mail written differently: the account is locked.
    let wait = t.begin("203.0.113.9", " moi@exemple.fr ").err().unwrap();
    assert!(wait >= 1);
    // Another account is not affected.
    assert!(t.begin("203.0.113.9", "other@example.com").is_ok());
  }

  #[test]
  fn blocks_an_ip_that_tries_many_accounts() {
    let t = throttle();
    for i in 0..5 {
      fail(&t, "198.51.100.7", &format!("account{i}@x.fr"));
    }
    assert!(t.begin("198.51.100.7", "new@x.fr").is_err());
    assert!(t.begin("198.51.100.8", "new@x.fr").is_ok());
  }

  #[test]
  fn concurrent_attempts_cannot_exceed_the_limit() {
    // Attempts still in flight (password being checked) already count: a burst gets no more guesses
    // than sequential tries.
    let t = throttle();
    let in_flight: Vec<_> = (0..10)
      .filter_map(|i| t.begin(&format!("10.3.0.{i}"), "c@x.fr").ok())
      .collect();
    assert_eq!(in_flight.len(), 3, "only max_per_email attempts may start");
    in_flight.into_iter().for_each(Attempt::failed);
    assert!(t.begin("10.3.9.9", "c@x.fr").is_err());
  }

  #[test]
  fn success_resets_the_account_and_does_not_count_for_the_ip() {
    let t = throttle();
    fail(&t, "10.1.1.1", "a@x.fr");
    fail(&t, "10.1.1.1", "a@x.fr");
    t.begin("10.1.1.1", "a@x.fr").unwrap().succeeded();
    assert_eq!(failures(&t, "e:a@x.fr"), 0, "account counter reset");
    assert_eq!(failures(&t, "i:10.1.1.1"), 2, "the IP counts failures only");
  }

  #[test]
  fn an_unsettled_attempt_is_released() {
    let t = throttle();
    drop(t.begin("10.4.4.4", "d@x.fr").unwrap());
    assert_eq!(failures(&t, "e:d@x.fr"), 0);
    assert_eq!(failures(&t, "i:10.4.4.4"), 0);
  }

  #[test]
  fn ipv6_is_counted_per_64_prefix() {
    let t = throttle();
    for i in 0..5 {
      fail(&t, &format!("2001:db8:1:2::{i:x}"), &format!("v{i}@x.fr"));
    }
    assert!(
      t.begin("2001:db8:1:2:ffff::1", "new@x.fr").is_err(),
      "same /64"
    );
    assert!(t.begin("2001:db8:1:3::1", "new@x.fr").is_ok(), "other /64");
    assert_eq!(ip_key("::ffff:192.0.2.1"), "i:192.0.2.1");
    assert_eq!(ip_key("unknown"), "i:unknown");
  }

  #[test]
  fn flooding_the_map_does_not_unlock_an_account() {
    let t = Throttle::with_limits(Duration::from_secs(60), 3, 1_000_000);
    for _ in 0..3 {
      fail(&t, "10.5.5.5", "victim@x.fr");
    }
    // Fill the map with attempts that lock nothing.
    {
      let mut map = t.lock();
      for i in 0..MAX_ENTRIES {
        map.insert(
          format!("e:spam{i}@x.fr"),
          Entry {
            failures: 1,
            since: Instant::now(),
          },
        );
      }
    }
    fail(&t, "10.6.6.6", "one-more@x.fr");
    assert!(
      t.begin("10.7.7.7", "victim@x.fr").is_err(),
      "the locked account survived the eviction"
    );
    assert!(t.lock().len() < MAX_ENTRIES);
  }

  #[test]
  fn the_window_expires() {
    let t = throttle();
    for _ in 0..3 {
      fail(&t, "10.2.2.2", "b@x.fr");
    }
    assert!(t.begin("10.2.2.2", "b@x.fr").is_err());
    std::thread::sleep(Duration::from_millis(260));
    fail(&t, "10.2.2.2", "b@x.fr");
    assert_eq!(failures(&t, "e:b@x.fr"), 1, "new window");
  }
}
