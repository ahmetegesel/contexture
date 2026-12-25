//! What a command is handed at its start: the folder it works from, the local day and the second
//! a write stamps, the seed generated ids draw from, who is calling, the storage driver's
//! override, and the drawer's configuration as the shared reader takes it. The value is plain
//! data, held with no method that reads anything; [`gather`] is the one place the edge reads the
//! process, the clock, the environment, and the configuration files, so a verb handed the value
//! takes them from it instead of reading them again. Whether a call is read only is not handed
//! in: no verb decides on it, and the storage child keeps inheriting its variable.

use ctx_storage::conf;
use ctx_storage::sys::{env_bytes, local_time, q, universal_clock};

/// The drawer's configuration file as the shared reader takes it.
pub enum ConfigText {
    /// The file's bytes.
    Text(Vec<u8>),
    /// The refusal line of a file that cannot be served: unreadable, a NUL byte, or bytes that
    /// are not UTF-8.
    Unreadable(Vec<u8>),
    /// No regular file at the configuration's path.
    Absent,
}

/// The drawer's configuration file as a command's start reads it: the path, and its bytes or the
/// reason they cannot be served. Every configuration a verb reads from that file (one key, the
/// whole document, the declared driver) is a pure read of these bytes.
pub struct Config {
    /// The configuration file's path, `<drawer>/config`.
    pub file: Vec<u8>,
    /// Its bytes when it is a regular file, its refusal line when it cannot be served, absent
    /// when there is no file.
    pub text: ConfigText,
}

/// What a command is handed at its start, read once and passed down as plain data.
pub struct Inputs {
    /// The workspace root the dispatch entered; every verb's paths hang from it.
    pub root: Vec<u8>,
    /// The drawer folder under the root.
    pub drawer: Vec<u8>,
    /// The one universal reading a record's mechanical fields take, RFC 3339 UTC with six
    /// fractional digits (`YYYY-MM-DDTHH:MM:SS.ffffffZ`), read once at the start.
    pub now: Vec<u8>,
    /// The local calendar day a write stamps, `%Y-%m-%d`. This is one of the two local stamps
    /// named as the exception to the one-reading rule: [`gather`] takes it from its own
    /// [`local_time`] call, which reads the local clock again beside the one universal reading
    /// behind [`Inputs::now`] and [`Inputs::epoch`], so a write near midnight can stamp `now`
    /// and `date` from different instants (the blueprint fallback; neither platform's local
    /// conversion is driven from the one `SystemTime` reading).
    pub date: Vec<u8>,
    /// The second a write stamps, `%s`; the process id when the clock gives no second (today's
    /// fallback).
    pub epoch: Vec<u8>,
    /// The local date and time a file name stamps, `%Y%m%d-%H%M%S`: the sweep's backup stamp
    /// takes its date and time from this stamp, its process id from [`Inputs::who`]. Like
    /// [`Inputs::date`], this is the local exception to the one-reading rule: [`gather`] takes
    /// it from its own [`local_time`] call, which reads the local clock again beside the one
    /// universal reading, never derived from the instant in [`Inputs::now`].
    pub datetime: Vec<u8>,
    /// The clock's nanoseconds at the start: the seed a generated id draws from, beside who is
    /// calling and the counter the minting keeps.
    pub seed: u64,
    /// Who is calling: today the process id.
    pub who: u32,
    /// The variable `CTX_STORAGE_DRIVER`'s value: the driver a command reads before the
    /// configuration, empty when unset.
    pub storage_driver: Vec<u8>,
    /// The drawer's configuration file.
    pub config: Config,
    /// The drawer's legacy `storage.conf`, read beside the configuration for the driver name a
    /// command falls back to; the configuration's own text never carries it.
    pub legacy: ConfigText,
}

/// The epoch a write stamps: the clock's second the caller hands in, or who is calling when the
/// clock gives none (today's fallback).
fn epoch_at(second: &[u8], who: u32) -> Vec<u8> {
    if second.is_empty() {
        who.to_string().into_bytes()
    } else {
        second.to_vec()
    }
}

/// The edge's one read: the root and the drawer are the caller's own; then the process, the
/// universal clock reading (`now`, `epoch`, and `seed`), the local day and file stamp, the
/// environment's storage driver, and the drawer's configuration and legacy storage.conf, in
/// that order. The one-reading rule covers the universal fields: [`Inputs::now`],
/// [`Inputs::epoch`], and [`Inputs::seed`] all come from the single `SystemTime` read behind
/// [`universal_clock`]. [`Inputs::date`] and [`Inputs::datetime`] are the named exception:
/// each calls [`local_time`] separately and reads the local clock again, so a write near
/// midnight can stamp them from instants other than `now` (the blueprint fallback).
pub fn gather(root: &[u8], drawer: &[u8]) -> Inputs {
    let who = std::process::id();
    let (now, epoch_seconds, seed) = universal_clock();
    let date = local_time("%Y-%m-%d");
    let epoch = epoch_at(&epoch_seconds, who);
    let datetime = local_time("%Y%m%d-%H%M%S");
    let storage_driver = env_bytes("CTX_STORAGE_DRIVER");
    let file = q(&[drawer, b"/config"]);
    let text = match conf::text(&file) {
        None => ConfigText::Absent,
        Some(Err(line)) => ConfigText::Unreadable(line.to_vec()),
        Some(Ok(b)) => ConfigText::Text(b),
    };
    let legacy = match conf::text(&q(&[drawer, b"/storage.conf"])) {
        None => ConfigText::Absent,
        Some(Err(line)) => ConfigText::Unreadable(line.to_vec()),
        Some(Ok(b)) => ConfigText::Text(b),
    };
    Inputs {
        root: root.to_vec(),
        drawer: drawer.to_vec(),
        now,
        date,
        epoch,
        datetime,
        seed,
        who,
        storage_driver,
        config: Config { file, text },
        legacy,
    }
}

#[cfg(test)]
mod tests {
    use super::epoch_at;

    #[test]
    fn the_epoch_is_the_clock_or_who_is_calling_and_one_answer_twice() {
        let second = b"1796889668";
        assert_eq!(epoch_at(second, 4321), second.to_vec());
        assert_eq!(epoch_at(second, 4321), epoch_at(second, 4321));
        // the clock's answer empty: who is calling answers in its place, as today
        assert_eq!(epoch_at(b"", 4321), b"4321".to_vec());
        assert_eq!(epoch_at(b"", 4321), epoch_at(b"", 4321));
    }

    #[test]
    fn the_one_universal_reading_is_rfc3339_utc_with_six_places_and_its_epoch_seconds() {
        let (stamp, secs, _seed) = super::universal_clock();
        assert_eq!(stamp.len(), 27);
        assert_eq!(stamp[4], b'-');
        assert_eq!(stamp[7], b'-');
        assert_eq!(stamp[10], b'T');
        assert_eq!(stamp[13], b':');
        assert_eq!(stamp[16], b':');
        assert_eq!(stamp[19], b'.');
        assert_eq!(stamp[26], b'Z');
        assert!(stamp[20..26].iter().all(u8::is_ascii_digit));
        assert!(!secs.is_empty());
        assert!(secs.iter().all(u8::is_ascii_digit));
    }
}
