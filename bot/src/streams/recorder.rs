//! The frame recorder (bot/SPEC.md §3.3; `bot/facts/streams.md:300-315`): `.hftf` files, one per
//! stream per hour, plain while open, gzipped on rotation (and on a clean close [design: so a
//! finished run is a set of `.gz` files]), swept to `record_keep` per stream.  Fed by a bounded
//! `try_send` channel: a full channel drops the record, counts it, and writes a kind-4
//! `drop{count}` when space returns.  Never on the hot path: one writer thread per stream.
//!
//! File layout: `HFTF` ‖ u16 LE format ‖ u8 stream kind, then records; the first record is the
//! kind-0 header (`frame::Header` JSON).  Record = `u32 LE len ‖ u8 kind ‖ u64 LE recv_unix_ns ‖
//! u64 LE recv_mono_ns ‖ u64 LE slot_hint ‖ payload` (`len` counts everything after itself).

use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, SyncSender, TrySendError};
use std::sync::Arc;
use std::thread::JoinHandle;

use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;

use super::stamp_utc;
use crate::frame::{kind, stream_name, Control, Header, Record, HFTF_FORMAT, HFTF_MAGIC, RECORD_FIXED_LEN};
use crate::types::{StreamId, RETIRED_STREAM_BYTES};

/// The file prefix: magic (4) + format (2) + stream kind (1).
pub const FILE_PREFIX_LEN: usize = 7;
/// A record longer than this is refused (a 16 MB frame is not a frame).
pub const MAX_RECORD_LEN: usize = 64 << 20;

fn stream_byte(s: StreamId) -> u8 {
    s.file_byte()
}

fn stream_from_byte(b: u8) -> Option<StreamId> {
    StreamId::from_file_byte(b)
}

/// Writes the 7-byte file prefix.
pub fn write_prefix(w: &mut impl Write, stream: StreamId) -> io::Result<()> {
    w.write_all(HFTF_MAGIC.as_bytes())?;
    w.write_all(&HFTF_FORMAT.to_le_bytes())?;
    w.write_all(&[stream_byte(stream)])
}

/// Reads and checks the file prefix; returns the stream.
pub fn read_prefix(r: &mut impl Read) -> io::Result<StreamId> {
    let mut p = [0u8; FILE_PREFIX_LEN];
    r.read_exact(&mut p)?;
    if &p[..4] != HFTF_MAGIC.as_bytes() {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "not an HFTF file"));
    }
    let format = u16::from_le_bytes([p[4], p[5]]);
    if format != HFTF_FORMAT {
        return Err(io::Error::new(io::ErrorKind::InvalidData, format!("HFTF format {format} unsupported")));
    }
    if RETIRED_STREAM_BYTES.contains(&p[6]) {
        // a file of a stream the bot no longer has (node1's Tx Stream, byte 5): `Unsupported`, so
        // the replay can skip the file and still refuse a file that is not an HFTF file at all
        return Err(io::Error::new(io::ErrorKind::Unsupported, format!("stream byte {} is retired (node1's Tx Stream, 2026-09-23 → 2026-09-30); the file is skipped", p[6])));
    }
    stream_from_byte(p[6]).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "bad stream kind"))
}

/// Writes one record.
pub fn write_record(w: &mut impl Write, r: &Record) -> io::Result<()> {
    let len = RECORD_FIXED_LEN + r.payload.len();
    if len > MAX_RECORD_LEN {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "record too long"));
    }
    w.write_all(&(len as u32).to_le_bytes())?;
    w.write_all(&[r.kind])?;
    w.write_all(&r.recv_unix_ns.to_le_bytes())?;
    w.write_all(&r.recv_mono_ns.to_le_bytes())?;
    w.write_all(&r.slot_hint.to_le_bytes())?;
    w.write_all(&r.payload)
}

/// Reads one record; `Ok(None)` at a clean end of file, an error on a torn record (a crash
/// mid-write leaves the file readable up to it).
pub fn read_record(r: &mut impl Read) -> io::Result<Option<Record>> {
    let mut len4 = [0u8; 4];
    match r.read_exact(&mut len4) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e),
    }
    let len = u32::from_le_bytes(len4) as usize;
    if !(RECORD_FIXED_LEN..=MAX_RECORD_LEN).contains(&len) {
        return Err(io::Error::new(io::ErrorKind::InvalidData, format!("record length {len}")));
    }
    let mut fixed = [0u8; RECORD_FIXED_LEN];
    r.read_exact(&mut fixed)?;
    let mut payload = vec![0u8; len - RECORD_FIXED_LEN];
    r.read_exact(&mut payload)?;
    let u64_at = |o: usize| u64::from_le_bytes(fixed[o..o + 8].try_into().unwrap_or([0; 8]));
    Ok(Some(Record { kind: fixed[0], recv_unix_ns: u64_at(1), recv_mono_ns: u64_at(9), slot_hint: u64_at(17), payload }))
}

/// Opens a `.hftf` or `.hftf.gz` file for reading records (after the prefix).
pub fn open_reader(path: &Path) -> io::Result<(StreamId, Box<dyn Read + Send>)> {
    let f = File::open(path)?;
    let mut r: Box<dyn Read + Send> = if path.extension().is_some_and(|e| e == "gz") {
        Box::new(BufReader::with_capacity(1 << 16, GzDecoder::new(BufReader::with_capacity(1 << 16, f))))
    } else {
        Box::new(BufReader::with_capacity(1 << 16, f))
    };
    let stream = read_prefix(&mut r)?;
    Ok((stream, r))
}

/// Reads a whole file into memory (tests, small files).
pub fn read_all(path: &Path) -> io::Result<(StreamId, Vec<Record>)> {
    let (stream, mut r) = open_reader(path)?;
    let mut out = Vec::new();
    while let Some(rec) = read_record(&mut r)? {
        out.push(rec);
    }
    Ok((stream, out))
}

/// The header record a file starts with.
pub fn header_record(h: &Header, recv_unix_ns: u64, recv_mono_ns: u64) -> Record {
    Record::new(kind::HEADER, recv_unix_ns, recv_mono_ns, h.slot_at_open, serde_json::to_vec(h).unwrap_or_default())
}

/// The recorder's sending side: `push` never blocks; drops are counted here and reported
/// into the file by the writer as a kind-4 `drop{count}` once space returns.
#[derive(Clone)]
pub struct RecorderHandle {
    tx: SyncSender<Record>,
    dropped: Arc<AtomicU64>,
    pending_drop: Arc<AtomicU64>,
    stream: StreamId,
}

impl RecorderHandle {
    pub fn push(&self, record: Record) {
        match self.tx.try_send(record) {
            Ok(()) => {}
            Err(TrySendError::Full(_)) => {
                self.dropped.fetch_add(1, Ordering::Relaxed);
                self.pending_drop.fetch_add(1, Ordering::Relaxed);
            }
            Err(TrySendError::Disconnected(_)) => {
                self.dropped.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }

    pub fn stream(&self) -> StreamId {
        self.stream
    }
}

/// Summary of a closed recorder.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize)]
pub struct RecorderSummary {
    pub files: Vec<PathBuf>,
    pub records: u64,
    pub bytes_plain: u64,
    pub bytes_gz: u64,
    pub dropped: u64,
    pub write_errors: u64,
}

/// One writer thread per stream.
pub struct Recorder {
    handle: RecorderHandle,
    thread: Option<JoinHandle<RecorderSummary>>,
}

impl Recorder {
    /// `dir` = `<recorder_dir>/frames`; `capacity` = `streams.channel_capacity`; `keep` files
    /// per stream after the sweep (0 = keep all).  `header` is written first into every file.
    pub fn spawn(dir: &Path, stream: StreamId, header: Header, capacity: usize, keep: u32) -> io::Result<Self> {
        fs::create_dir_all(dir)?;
        let (tx, rx) = mpsc::sync_channel::<Record>(capacity.max(16));
        let dropped = Arc::new(AtomicU64::new(0));
        let pending_drop = Arc::new(AtomicU64::new(0));
        let handle = RecorderHandle { tx, dropped: dropped.clone(), pending_drop: pending_drop.clone(), stream };
        let dir = dir.to_path_buf();
        let thread = std::thread::Builder::new().name(format!("rec-{}", stream_name(stream))).spawn(move || {
            let mut w = Writer { dir, stream, header, keep, current: None, summary: RecorderSummary::default(), pending_drop, dropped, gzip_pending: Vec::new() };
            for rec in rx {
                w.write(rec);
            }
            w.close();
            w.summary
        })?;
        Ok(Self { handle, thread: Some(thread) })
    }

    pub fn handle(&self) -> RecorderHandle {
        self.handle.clone()
    }

    /// Closes the channel, waits for the writer, gzips the last file.  Every `RecorderHandle`
    /// clone must have been dropped by the caller first (the writer ends when the last sender goes).
    pub fn close(self) -> RecorderSummary {
        let Recorder { handle, thread } = self;
        drop(handle);
        match thread {
            Some(t) => t.join().unwrap_or_default(),
            None => RecorderSummary::default(),
        }
    }
}

struct Open {
    path: PathBuf,
    file: BufWriter<File>,
    hour: u64,
    bytes: u64,
}

struct Writer {
    dir: PathBuf,
    stream: StreamId,
    header: Header,
    keep: u32,
    current: Option<Open>,
    summary: RecorderSummary,
    pending_drop: Arc<AtomicU64>,
    dropped: Arc<AtomicU64>,
    /// finished hours being gzipped OFF this thread (2026-09-21): `(plain path, the compressor)`.
    /// Rotation used to gzip synchronously here; on leg 2 of the 24 h shadow a 3–4 GB hour took
    /// minutes at level 6, the 16,384-record channel filled behind it, and **370,863 records
    /// (14.1%) were dropped** — leg 1's smaller hours squeaked through with 0.  The writer must
    /// never wait on compression.  Joined at `close`, so a clean run still ends as `.gz` files.
    gzip_pending: Vec<(PathBuf, std::thread::JoinHandle<io::Result<u64>>)>,
}

impl Writer {
    fn write(&mut self, rec: Record) {
        let hour = rec.recv_unix_ns / 3_600_000_000_000;
        if self.current.as_ref().is_some_and(|o| o.hour != hour) {
            self.rotate();
        }
        if self.current.is_none() {
            if let Err(e) = self.open(hour, rec.recv_unix_ns, rec.recv_mono_ns) {
                tracing::error!(error = %e, "recorder: cannot open a frame file");
                self.summary.write_errors += 1;
                return;
            }
        }
        let pending = self.pending_drop.swap(0, Ordering::Relaxed);
        if pending > 0 {
            let d = Record::control(rec.recv_unix_ns, rec.recv_mono_ns, &Control::Drop { stream: self.stream, count: pending });
            self.put(&d);
        }
        self.put(&rec);
    }

    fn put(&mut self, rec: &Record) {
        let Some(o) = self.current.as_mut() else { return };
        match write_record(&mut o.file, rec) {
            Ok(()) => {
                o.bytes += rec.disk_len() as u64;
                self.summary.records += 1;
            }
            Err(e) => {
                self.summary.write_errors += 1;
                tracing::error!(error = %e, "recorder: write failed");
            }
        }
    }

    fn open(&mut self, hour: u64, unix_ns: u64, mono_ns: u64) -> io::Result<()> {
        let stamp = stamp_utc(hour * 3_600_000_000_000);
        let mut path = self.dir.join(format!("{}_{}.hftf", stream_name(self.stream), stamp));
        // a restart inside the same hour must not clobber the earlier file
        let mut n = 1;
        while path.exists() || path.with_extension("hftf.gz").exists() {
            path = self.dir.join(format!("{}_{}_{n}.hftf", stream_name(self.stream), stamp));
            n += 1;
        }
        let mut file = BufWriter::with_capacity(1 << 16, File::create(&path)?);
        write_prefix(&mut file, self.stream)?;
        let mut h = self.header.clone();
        h.open_unix_ns = unix_ns;
        let hr = header_record(&h, unix_ns, mono_ns);
        write_record(&mut file, &hr)?;
        let bytes = (FILE_PREFIX_LEN + hr.disk_len()) as u64;
        self.summary.files.push(path.clone());
        self.current = Some(Open { path, file, hour, bytes });
        Ok(())
    }

    fn rotate(&mut self) {
        let Some(mut o) = self.current.take() else { return };
        if let Err(e) = o.file.flush() {
            self.summary.write_errors += 1;
            tracing::error!(error = %e, "recorder: flush failed");
        }
        drop(o.file);
        self.summary.bytes_plain += o.bytes;
        // compress OFF this thread; the outcome is folded into the summary at `close`
        let path = o.path.clone();
        match std::thread::Builder::new().name(format!("gzip-{}", stream_name(self.stream))).spawn(move || gzip_file(&path)) {
            Ok(h) => self.gzip_pending.push((o.path, h)),
            Err(e) => {
                self.summary.write_errors += 1;
                tracing::error!(error = %e, path = %o.path.display(), "recorder: could not spawn the compressor; the plain file stays");
            }
        }
        self.reap_gzip(false);
        self.sweep();
    }

    /// Folds finished compressions into the summary; `wait` joins the rest (at `close`).
    fn reap_gzip(&mut self, wait: bool) {
        let mut still = Vec::new();
        for (path, h) in self.gzip_pending.drain(..) {
            if !wait && !h.is_finished() {
                still.push((path, h));
                continue;
            }
            match h.join() {
                Ok(Ok(gz_bytes)) => {
                    self.summary.bytes_gz += gz_bytes;
                    let gz = path.with_extension("hftf.gz");
                    if let Some(f) = self.summary.files.iter_mut().find(|f| **f == path) {
                        *f = gz;
                    }
                }
                Ok(Err(e)) => {
                    self.summary.write_errors += 1;
                    tracing::error!(error = %e, path = %path.display(), "recorder: gzip failed; the plain file stays");
                }
                Err(_) => {
                    self.summary.write_errors += 1;
                    tracing::error!(path = %path.display(), "recorder: the compressor panicked; the plain file stays");
                }
            }
        }
        self.gzip_pending = still;
    }

    fn close(&mut self) {
        self.rotate();
        self.reap_gzip(true);
        self.summary.dropped = self.dropped.load(Ordering::Relaxed);
    }

    /// Keeps the newest `keep` files of this stream (`record_keep`, SPEC §3.3).
    fn sweep(&mut self) {
        if self.keep == 0 {
            return;
        }
        let prefix = format!("{}_", stream_name(self.stream));
        let Ok(rd) = fs::read_dir(&self.dir) else { return };
        let mut files: Vec<PathBuf> = rd
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(&prefix) && n.contains(".hftf")))
            .collect();
        files.sort();
        while files.len() > self.keep as usize {
            let old = files.remove(0);
            let _ = fs::remove_file(old);
        }
    }
}

/// Streams `path` into `path.gz` (never the whole file in memory) and removes the plain file.
/// Returns the compressed size.
pub fn gzip_file(path: &Path) -> io::Result<u64> {
    let gz_path = path.with_extension("hftf.gz");
    {
        let mut src = BufReader::with_capacity(1 << 16, File::open(path)?);
        let dst = BufWriter::with_capacity(1 << 16, File::create(&gz_path)?);
        let mut enc = GzEncoder::new(dst, Compression::new(6));
        io::copy(&mut src, &mut enc)?;
        let mut w = enc.finish()?;
        w.flush()?;
    }
    fs::remove_file(path)?;
    Ok(fs::metadata(&gz_path)?.len())
}

/// A header for tests.
#[cfg(test)]
pub(crate) fn test_header(stream: StreamId) -> Header {
    Header {
        magic: HFTF_MAGIC.into(),
        format: HFTF_FORMAT,
        stream,
        run_id: 7,
        bot_version: "test".into(),
        build_unix: 0,
        host: "test".into(),
        endpoint: "wss://mainnet.helius-rpc.com".into(),
        plan_tier: "developer".into(),
        subscribe_request: "{}".into(),
        max_supported_transaction_version: 1,
        open_unix_ns: 0,
        follow_list_path: "x".into(),
        follow_list_size: 0,
        follow_list_sha256: String::new(),
        slot_at_open: 0,
        shadow: true,
        shadow_pubkey: String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::{ListSnapshotRecord, RpcPair};
    use super::test_header;

    pub(crate) fn all_kinds(base_unix: u64) -> Vec<Record> {
        let ctl = Control::Gap { feeds: vec![StreamId::Ws], through_slot: None };
        let list = ListSnapshotRecord { path: "l".into(), size: 2, sha256: "ab".into(), text: "{}".into() };
        let rpc = RpcPair { method: "getBalance".into(), params: serde_json::json!([]), response: serde_json::json!({"result": 1}), latency_ms: 3 };
        let clock = crate::frame::ClockMark { stream: StreamId::Ws, slot: 5, unix_ns: base_unix + 4, mono_ns: 40, health: Default::default() };
        vec![
            Record::new(kind::WS_TEXT, base_unix + 1, 10, 100, br#"{"slot":100}"#.to_vec()),
            Record::new(kind::PRECONF, base_unix + 2, 20, 101, PreconfBytes::frame()),
            Record::new(kind::LASER, base_unix + 3, 30, 0, vec![0xAA; 300]),
            Record::control(base_unix + 3, 31, &ctl),
            Record::new(kind::RPC, base_unix + 3, 32, 0, serde_json::to_vec(&rpc).unwrap()),
            Record::new(kind::LIST, base_unix + 3, 33, 0, serde_json::to_vec(&list).unwrap()),
            Record::new(kind::CLOCK, base_unix + 4, 40, 0, serde_json::to_vec(&clock).unwrap()),
            // an empty payload and a large one
            Record::new(kind::WS_TEXT, base_unix + 5, 50, 0, Vec::new()),
            Record::new(kind::WS_TEXT, base_unix + 6, 60, 0, vec![b'x'; 70_000]),
            // the leader → region map (step 3A part 3): `Vec<(String, String)>` pairs, the shape
            // a replay's `on_leader_regions` depends on (2026-09-30 review)
            Record::control(base_unix + 7, 65, &Control::LeaderRegions { generated_at: "2026-09-30T00:00:00Z".into(), regions: vec![("11111111111111111111111111111111".into(), "tyo".into()), ("not-a-key".into(), "fra".into())] }),
        ]
    }

    struct PreconfBytes;
    impl PreconfBytes {
        fn frame() -> Vec<u8> {
            super::super::wsframe::PreconfFrame::encode(101, 3, 1, &[0x81, 0x01, 0x02])
        }
    }

    #[test]
    fn recorder_roundtrip_all_kinds() {
        // in-memory: every kind, byte-exact
        let recs = all_kinds(1_789_581_135_000_000_000);
        let mut buf = Vec::new();
        write_prefix(&mut buf, StreamId::Ws).unwrap();
        for r in &recs {
            write_record(&mut buf, r).unwrap();
        }
        let mut cur = io::Cursor::new(buf.clone());
        assert_eq!(read_prefix(&mut cur).unwrap(), StreamId::Ws);
        let mut back = Vec::new();
        while let Some(r) = read_record(&mut cur).unwrap() {
            back.push(r);
        }
        assert_eq!(back, recs);
        assert_eq!(back[3].as_control(), Some(Control::Gap { feeds: vec![StreamId::Ws], through_slot: None }));
        assert_eq!(back[6].as_clock().map(|c| c.slot), Some(5));
        assert!(matches!(back[9].as_control(), Some(Control::LeaderRegions { generated_at, regions }) if generated_at == "2026-09-30T00:00:00Z" && regions.len() == 2 && regions[0].1 == "tyo"));
        // a torn tail is an error, not a phantom record
        let torn = &buf[..buf.len() - 5];
        let mut cur = io::Cursor::new(torn.to_vec());
        read_prefix(&mut cur).unwrap();
        let mut n = 0;
        let err = loop {
            match read_record(&mut cur) {
                Ok(Some(_)) => n += 1,
                Ok(None) => panic!("clean EOF on a torn file"),
                Err(e) => break e,
            }
        };
        assert_eq!(n, recs.len() - 1);
        assert_eq!(err.kind(), io::ErrorKind::UnexpectedEof);
        assert!(read_prefix(&mut io::Cursor::new(b"NOPE\x01\x00\x00".to_vec())).is_err());

        // through the writer thread: header first, hourly rotation, gzip on close, drops reported
        let dir = std::env::temp_dir().join(format!("hftf_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let rec = Recorder::spawn(&dir, StreamId::Ws, test_header(StreamId::Ws), 4, 48).unwrap();
        let h = rec.handle();
        let base = 1_789_581_135_000_000_000u64; // 17:52 UTC
        for r in &recs {
            h.push(r.clone());
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        // next hour → a second file
        h.push(Record::new(kind::WS_TEXT, base + 3_600_000_000_000, 70, 0, b"next-hour".to_vec()));
        drop(h);
        let summary = rec.close();
        assert_eq!(summary.files.len(), 2, "{summary:?}");
        assert!(summary.files.iter().all(|f| f.extension().is_some_and(|e| e == "gz")));
        assert!(summary.files[0].to_string_lossy().contains("ws_20260916T170000Z.hftf.gz"));
        assert!(summary.files[1].to_string_lossy().contains("ws_20260916T180000Z.hftf.gz"));
        assert!(summary.bytes_gz > 0 && summary.bytes_gz < summary.bytes_plain);
        let (stream, first) = read_all(&summary.files[0]).unwrap();
        assert_eq!(stream, StreamId::Ws);
        assert_eq!(first[0].kind, kind::HEADER);
        let hdr: Header = serde_json::from_slice(&first[0].payload).unwrap();
        assert_eq!(hdr.magic, "HFTF");
        assert_eq!(hdr.max_supported_transaction_version, 1);
        assert_eq!(hdr.run_id, 7);
        // every pushed record came back in order (drops, if any, are reported as kind-4 records)
        let data: Vec<&Record> = first.iter().filter(|r| r.kind != kind::HEADER && r.as_control().map(|c| matches!(c, Control::Drop { .. })) != Some(true)).collect();
        let dropped = summary.dropped as usize;
        assert_eq!(data.len() + dropped, recs.len(), "{summary:?}");
        let (_, second) = read_all(&summary.files[1]).unwrap();
        assert_eq!(second.len(), 2);
        assert_eq!(second[1].payload, b"next-hour");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn drop_counter_reports_into_the_file() {
        let dir = std::env::temp_dir().join(format!("hftf_drop_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        // a handle whose channel is never drained fills at its capacity
        let (tx, rx) = mpsc::sync_channel::<Record>(2);
        let h = RecorderHandle { tx, dropped: Arc::new(AtomicU64::new(0)), pending_drop: Arc::new(AtomicU64::new(0)), stream: StreamId::Ws };
        for i in 0..5u64 {
            h.push(Record::new(kind::WS_TEXT, i, i, 0, vec![]));
        }
        assert_eq!(h.dropped(), 3);
        assert_eq!(h.pending_drop.load(Ordering::Relaxed), 3);
        // the writer reports the pending count before the next record it writes
        fs::create_dir_all(&dir).unwrap();
        let mut w = Writer { dir: dir.clone(), stream: StreamId::Ws, header: test_header(StreamId::Ws), keep: 0, current: None, summary: RecorderSummary::default(), pending_drop: h.pending_drop.clone(), dropped: h.dropped.clone(), gzip_pending: Vec::new() };
        drop(rx);
        w.write(Record::new(kind::WS_TEXT, 1_000_000_000, 9, 0, b"after".to_vec()));
        w.close();
        let (_, recs) = read_all(&w.summary.files[0]).unwrap();
        assert_eq!(recs[1].as_control(), Some(Control::Drop { stream: StreamId::Ws, count: 3 }));
        assert_eq!(recs[2].payload, b"after");
        assert_eq!(w.summary.dropped, 3);
        let _ = fs::remove_dir_all(&dir);
    }
}
