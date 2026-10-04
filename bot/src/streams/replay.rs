//! The replay source (bot/SPEC.md §3.1, §3.6; `bot/facts/streams.md:317-330`): a `Source` from
//! `.hftf(.gz)` files, three pacing modes, multi-stream merge by `recv_mono_ns`.
//!
//! Every clock the bot reads comes from the records (kind-7 marks and frame stamps); the
//! replay never stamps a record with `Instant::now()`, so `--pace fast` and `--pace slot`
//! make byte-identical decisions (the determinism test, §10.9 `replay_fast_equals_paced`).
//! Control records are replayed too: a recorded `gap` re-emits the gap, a recorded list
//! snapshot re-loads that list (the consumer does both).

use std::collections::BTreeMap;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::recorder::{open_reader, read_record};
use crate::frame::{kind, Record, Source};
use crate::types::StreamId;

/// `--pace fast | slot | slot=<ms>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pace {
    /// as fast as possible
    Fast,
    /// sleep to reproduce the recorded `recv_mono_ns` deltas (silences and bursts included)
    Slot,
    /// synthetic: sleep `ms` per slot advance of the frame stamps, for files whose timing is not trusted
    SlotSynthetic { ms: u64 },
}

impl Pace {
    pub fn parse(s: &str) -> Result<Pace, String> {
        match s {
            "fast" => Ok(Pace::Fast),
            "slot" => Ok(Pace::Slot),
            other => match other.strip_prefix("slot=").and_then(|v| v.strip_suffix("ms")).and_then(|v| v.parse::<u64>().ok()) {
                Some(ms) => Ok(Pace::SlotSynthetic { ms }),
                None => Err(format!("--pace {other}: expected fast, slot or slot=<N>ms")),
            },
        }
    }

    pub fn name(&self) -> String {
        match self {
            Pace::Fast => "fast".into(),
            Pace::Slot => "slot".into(),
            Pace::SlotSynthetic { ms } => format!("slot={ms}ms"),
        }
    }
}

/// One stream's files in stamp order, read one after the other.
struct StreamReader {
    stream: StreamId,
    files: Vec<PathBuf>,
    next_file: usize,
    reader: Option<Box<dyn Read + Send>>,
    head: Option<Record>,
    pub records: u64,
    pub torn: u64,
}

impl StreamReader {
    fn open_next(&mut self) -> bool {
        while self.next_file < self.files.len() {
            let path = self.files[self.next_file].clone();
            self.next_file += 1;
            match open_reader(&path) {
                Ok((s, r)) if s == self.stream => {
                    self.reader = Some(r);
                    return true;
                }
                Ok((s, _)) => tracing::warn!(path = %path.display(), ?s, "replay: file belongs to another stream; skipped"),
                Err(e) => tracing::warn!(path = %path.display(), error = %e, "replay: cannot open; skipped"),
            }
        }
        false
    }

    /// Fills `head` with the next record across the file boundary.
    fn fill(&mut self) {
        while self.head.is_none() {
            if self.reader.is_none() && !self.open_next() {
                return;
            }
            let Some(r) = self.reader.as_mut() else { return };
            match read_record(r) {
                Ok(Some(rec)) => {
                    self.records += 1;
                    self.head = Some(rec);
                }
                Ok(None) => self.reader = None,
                Err(e) => {
                    self.torn += 1;
                    tracing::warn!(error = %e, "replay: torn record; the rest of the file is skipped");
                    self.reader = None;
                }
            }
        }
    }
}

/// The replay `Source`.
pub struct ReplaySource {
    readers: Vec<StreamReader>,
    pace: Pace,
    last_mono: Option<u64>,
    last_slot: u64,
    pub emitted: u64,
    /// files of a retired stream (`types::RETIRED_STREAM_BYTES`: node1's Tx Stream) left out of
    /// the replay with a warning — the 2026-09-23 recordings carry one such file per hour
    files_skipped: u64,
    /// the sleep function: `None` = fast (tests substitute a recorder of sleeps)
    sleeper: Option<Box<dyn FnMut(Duration) + Send>>,
}

impl ReplaySource {
    /// Groups the files by the stream in their prefix, sorts each group by file name (the
    /// stamp), and merges by `recv_mono_ns`.  A run's streams replay together (one run id in
    /// every header) — the caller passes every file of the run.
    pub fn open(files: &[PathBuf], pace: Pace) -> io::Result<Self> {
        if files.is_empty() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "no replay files"));
        }
        let mut by_stream: BTreeMap<u8, Vec<PathBuf>> = BTreeMap::new();
        let mut files_skipped = 0u64;
        for f in files {
            match open_reader(f) {
                Ok((stream, _)) => by_stream.entry(stream.index() as u8).or_default().push(f.clone()),
                // a retired stream's file (node1's Tx Stream, 2026-09-23): skipped, never fatal —
                // the run's other streams replay as they did; anything else wrong with a file
                // (not HFTF, another format) still refuses the whole run
                Err(e) if e.kind() == io::ErrorKind::Unsupported => {
                    files_skipped += 1;
                    tracing::warn!(path = %f.display(), error = %e, "replay: retired stream; file skipped");
                }
                Err(e) => return Err(e),
            }
        }
        if by_stream.is_empty() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "no replayable files (every file belongs to a retired stream)"));
        }
        let mut readers = Vec::new();
        for (idx, mut group) in by_stream {
            group.sort_by_key(|p| p.file_name().map(|n| n.to_os_string()));
            let stream = StreamId::ALL[idx as usize];
            let mut r = StreamReader { stream, files: group, next_file: 0, reader: None, head: None, records: 0, torn: 0 };
            r.fill();
            readers.push(r);
        }
        let sleeper: Option<Box<dyn FnMut(Duration) + Send>> = match pace {
            Pace::Fast => None,
            _ => Some(Box::new(|d: Duration| std::thread::sleep(d))),
        };
        Ok(Self { readers, pace, last_mono: None, last_slot: 0, emitted: 0, files_skipped, sleeper })
    }

    /// The `run_id` of the recorded run, from the first file's header (SPEC §3.3).  The replay
    /// needs it because the shadow key's seeds and the synthetic nonce values are derived from
    /// it: a replay that invented its own would sign different bytes and the §11 replay-clean
    /// diff would fail for a reason that is not a bug.
    pub fn run_id_of(files: &[PathBuf]) -> Option<u64> {
        let mut sorted: Vec<&PathBuf> = files.iter().collect();
        sorted.sort_by_key(|p| p.file_name().map(|n| n.to_os_string()));
        for f in sorted {
            let Ok((_, mut r)) = open_reader(f) else { continue };
            // the header is the FIRST record of every file (SPEC §3.3): one read, no scan
            if let Ok(Some(rec)) = crate::streams::recorder::read_record(&mut r) {
                if rec.kind == kind::HEADER {
                    if let Ok(h) = serde_json::from_slice::<crate::frame::Header>(&rec.payload) {
                        return Some(h.run_id);
                    }
                }
            }
        }
        None
    }

    /// Replaces the sleep with a recorder (tests): the source is then fast in wall time but
    /// reports what it would have slept.
    pub fn with_sleeper(mut self, f: Box<dyn FnMut(Duration) + Send>) -> Self {
        self.sleeper = Some(f);
        self
    }

    pub fn pace(&self) -> Pace {
        self.pace
    }

    /// Records read per stream and torn records.
    pub fn stats(&self) -> Vec<(StreamId, u64, u64)> {
        self.readers.iter().map(|r| (r.stream, r.records, r.torn)).collect()
    }

    /// Files of a retired stream that `open` left out (see `files_skipped`).
    pub fn files_skipped(&self) -> u64 {
        self.files_skipped
    }

    fn pick(&mut self) -> Option<Record> {
        let mut best: Option<(usize, u64)> = None;
        for (i, r) in self.readers.iter().enumerate() {
            if let Some(h) = &r.head {
                if best.is_none_or(|(_, m)| h.recv_mono_ns < m) {
                    best = Some((i, h.recv_mono_ns));
                }
            }
        }
        let (i, _) = best?;
        let rec = self.readers[i].head.take();
        self.readers[i].fill();
        rec
    }

    fn pace_before(&mut self, rec: &Record) {
        if rec.kind == kind::HEADER {
            // a file header's stamp is the writer's open time, not a frame's arrival
            return;
        }
        let sleep = match self.pace {
            Pace::Fast => None,
            Pace::Slot => {
                let d = self.last_mono.map(|l| rec.recv_mono_ns.saturating_sub(l)).unwrap_or(0);
                self.last_mono = Some(rec.recv_mono_ns);
                (d > 0).then(|| Duration::from_nanos(d))
            }
            Pace::SlotSynthetic { ms } => {
                let s = rec.slot_hint;
                if s > self.last_slot && self.last_slot > 0 {
                    let d = Duration::from_millis(ms.saturating_mul(s - self.last_slot));
                    self.last_slot = s;
                    Some(d)
                } else {
                    if s > self.last_slot {
                        self.last_slot = s;
                    }
                    None
                }
            }
        };
        if let (Some(d), Some(f)) = (sleep, self.sleeper.as_mut()) {
            f(d);
        }
    }
}

impl Source for ReplaySource {
    fn id(&self) -> StreamId {
        StreamId::Replay
    }

    fn next(&mut self) -> Option<Record> {
        let rec = self.pick()?;
        self.pace_before(&rec);
        self.emitted += 1;
        Some(rec)
    }
}

/// Every `.hftf` / `.hftf.gz` under `dir` (one level), sorted.
pub fn frame_files(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.ends_with(".hftf") || n.ends_with(".hftf.gz")))
        .collect();
    out.sort();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::Control;
    use crate::streams::recorder::{header_record, write_prefix, write_record};
    use std::fs;
    use std::sync::{Arc, Mutex};

    fn write_file(path: &Path, stream: StreamId, recs: &[Record]) {
        let mut f = fs::File::create(path).unwrap();
        write_prefix(&mut f, stream).unwrap();
        let h = crate::streams::recorder::test_header(stream);
        write_record(&mut f, &header_record(&h, 0, 0)).unwrap();
        for r in recs {
            write_record(&mut f, r).unwrap();
        }
    }

    #[test]
    fn gap_record_reemits_gap() {
        let dir = std::env::temp_dir().join(format!("hftf_replay_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let gap = Control::Gap { feeds: vec![StreamId::Ws], through_slot: None };
        let ws = vec![
            Record::new(kind::WS_TEXT, 10, 1_000, 5, b"a".to_vec()),
            Record::control(11, 2_000, &gap),
            Record::new(kind::WS_TEXT, 12, 3_000, 6, b"b".to_vec()),
        ];
        // a second stream interleaves by recv_mono_ns, and a second WS file follows by stamp
        let pre = vec![Record::new(kind::PRECONF, 11, 1_500, 5, vec![1; 20]), Record::new(kind::PRECONF, 13, 3_500, 6, vec![1; 20])];
        let ws2 = vec![Record::new(kind::WS_TEXT, 14, 4_000, 7, b"c".to_vec())];
        write_file(&dir.join("ws_20260916T170000Z.hftf"), StreamId::Ws, &ws);
        write_file(&dir.join("ws_20260916T180000Z.hftf"), StreamId::Ws, &ws2);
        write_file(&dir.join("preconf_20260916T170000Z.hftf"), StreamId::Preconf, &pre);
        let files = frame_files(&dir).unwrap();
        assert_eq!(files.len(), 3);
        let mut src = ReplaySource::open(&files, Pace::Fast).unwrap();
        let mut out = Vec::new();
        while let Some(r) = src.next() {
            out.push(r);
        }
        // 3 headers + 6 records, merged by recv_mono_ns (headers first at mono 0)
        assert_eq!(out.len(), 9);
        assert_eq!(out.iter().filter(|r| r.kind == kind::HEADER).count(), 3);
        let data: Vec<&Record> = out.iter().filter(|r| r.kind != kind::HEADER).collect();
        let monos: Vec<u64> = data.iter().map(|r| r.recv_mono_ns).collect();
        assert_eq!(monos, vec![1_000, 1_500, 2_000, 3_000, 3_500, 4_000]);
        assert_eq!(data[2].as_control(), Some(gap.clone()), "the recorded gap is re-emitted in place");
        assert_eq!(data[5].payload, b"c", "the second WS file follows the first");
        assert_eq!(src.emitted, 9);
        // paced: the sleeps reproduce the recv_mono_ns deltas
        let slept = Arc::new(Mutex::new(Vec::new()));
        let s2 = slept.clone();
        let mut paced = ReplaySource::open(&files, Pace::Slot).unwrap().with_sleeper(Box::new(move |d| s2.lock().unwrap().push(d.as_nanos() as u64)));
        let mut out2 = Vec::new();
        while let Some(r) = paced.next() {
            out2.push(r);
        }
        assert_eq!(out2, out, "same records in the same order whatever the pace");
        assert_eq!(*slept.lock().unwrap(), vec![500, 500, 1_000, 500, 500]);
        assert_eq!(Pace::parse("slot=350ms"), Ok(Pace::SlotSynthetic { ms: 350 }));
        assert!(Pace::parse("wall").is_err());
        assert!(ReplaySource::open(&[], Pace::Fast).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn replay_skips_a_retired_stream_file() {
        // the 2026-09-23 node1 Tx Stream hour left `node1_*.hftf` files (stream byte 5, a header
        // saying "Node1") beside the ws files, and its kind-9 datagrams inside the ws files (the
        // recorder routed them there).  Since 2026-09-30 neither the byte nor the name exists:
        // the file is skipped and counted, the records replay and the pipeline skips them
        // (`tests/detector.rs::kind_9_record_is_skipped_by_the_pipeline`), the run replays.
        use std::io::Write as _;
        let dir = std::env::temp_dir().join(format!("hftf_retired_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let ws = vec![Record::new(kind::WS_TEXT, 10, 1_000, 5, b"a".to_vec()), Record::new(kind::RETIRED_NODE1, 11, 2_000, 5, vec![1; 40])];
        write_file(&dir.join("ws_20260923T005600Z.hftf"), StreamId::Ws, &ws);
        // the retired file, byte for byte as the old recorder wrote it
        let mut h = serde_json::to_value(crate::streams::recorder::test_header(StreamId::Ws)).unwrap();
        h["stream"] = serde_json::Value::String("Node1".into());
        let retired = dir.join("node1_20260923T005600Z.hftf");
        let mut f = fs::File::create(&retired).unwrap();
        f.write_all(b"HFTF").unwrap();
        f.write_all(&crate::frame::HFTF_FORMAT.to_le_bytes()).unwrap();
        f.write_all(&[5u8]).unwrap();
        write_record(&mut f, &Record::new(kind::HEADER, 0, 0, 0, serde_json::to_vec(&h).unwrap())).unwrap();
        write_record(&mut f, &Record::new(kind::RETIRED_NODE1, 12, 1_500, 5, vec![1; 40])).unwrap();
        drop(f);
        let files = frame_files(&dir).unwrap();
        assert_eq!(files.len(), 2);
        let mut src = ReplaySource::open(&files, Pace::Fast).expect("the run still opens");
        assert_eq!(src.files_skipped(), 1);
        let mut out = Vec::new();
        while let Some(r) = src.next() {
            out.push(r);
        }
        assert_eq!(out.len(), 3, "the ws header and its two records; nothing from the retired file");
        assert_eq!(out.iter().filter(|r| r.kind == kind::RETIRED_NODE1).count(), 1, "the kind-9 record inside the ws file is delivered as recorded (the pipeline skips it)");
        assert_eq!(src.stats(), vec![(StreamId::Ws, 3, 0)]);
        assert_eq!(ReplaySource::run_id_of(&files), Some(crate::streams::recorder::test_header(StreamId::Ws).run_id), "the run id comes from a live stream's header, the retired file sorting first notwithstanding");
        // a set that holds only retired files is refused, not replayed as nothing
        assert!(ReplaySource::open(std::slice::from_ref(&retired), Pace::Fast).is_err());
        // a file that is not HFTF at all still refuses the whole run
        fs::write(dir.join("junk_20260923T005600Z.hftf"), b"not a recording").unwrap();
        assert!(ReplaySource::open(&frame_files(&dir).unwrap(), Pace::Fast).is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
