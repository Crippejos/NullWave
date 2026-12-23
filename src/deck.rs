//! NullWave's own player for music files.
//!
//! It needs no Spotify account and no Spotify player. A library thread reads
//! the chosen folders, and a playback thread decodes one file at a time with
//! Symphonia into the same equalizer, analyser tap and output Spotify's songs
//! go through. The list, its order and what plays next live here, on the
//! interface's thread; the threads only report back.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::time::{Duration, Instant, UNIX_EPOCH};

use librespot_playback::audio_backend::Sink;
use librespot_playback::convert::Converter;
use librespot_playback::decoder::AudioPacket;
use librespot_playback::mixer::VolumeGetter;
use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{CODEC_TYPE_NULL, Decoder, DecoderOptions};
use symphonia::core::errors::Error as DecodeError;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::{MetadataOptions, MetadataRevision, StandardTagKey};
use symphonia::core::probe::Hint;
use symphonia::core::units::Time;

use crate::backend::Waker;
use crate::player::RepeatMode;
use crate::resample::Resampler;
use crate::sink::{AudioControl, RodioSink};
use crate::vis::{AudioTap, Tapped};

/// What the URI of a music file starts with; its path follows.
pub const SCHEME: &str = "nullwave:file:";
/// The formats that play.
const PLAYABLE: [&str; 11] = [
    "mp3", "flac", "m4a", "m4b", "mp4", "aac", "wav", "ogg", "oga", "aif", "aiff",
];
/// Music in formats that do not, which the list counts.
const UNPLAYABLE: [&str; 6] = ["opus", "wma", "ape", "wv", "m4p", "dsf"];
/// The rate of the whole sound chain.
const RATE: u32 = 44_100;
/// Sound the output holds beyond what has been heard.
const AHEAD_MS: u64 = 200;
/// How often a folder on a drive that went away is looked for.
const DRIVE_CHECK: Duration = Duration::from_secs(10);
/// How deep folders inside folders are read.
const MAX_DEPTH: usize = 24;

pub fn is_file_uri(uri: &str) -> bool {
    uri.starts_with(SCHEME)
}

fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// Whether `path` names a music file that plays.
pub fn is_playable(path: &Path) -> bool {
    PLAYABLE.contains(&extension(path).as_str())
}

/// One music file and what its tags say.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Song {
    pub path: PathBuf,
    pub title: String,
    pub artist: String,
    pub album: String,
    /// The artist the album is filed under.
    pub album_artist: String,
    pub disc: u32,
    pub number: u32,
    pub duration_ms: u32,
    pub kbps: u32,
    pub hz: u32,
}

impl Song {
    pub fn uri(&self) -> String {
        format!("{SCHEME}{}", self.path.display())
    }

    /// Whether every word of `query`, in lower case, is in the song's names.
    pub fn matches(&self, query: &str) -> bool {
        let text = format!("{} {} {}", self.artist, self.title, self.album).to_lowercase();
        query.split_whitespace().all(|word| text.contains(word))
    }

    fn sort_key(&self) -> (String, String, u32, u32, &Path) {
        let artist = if self.album_artist.is_empty() {
            &self.artist
        } else {
            &self.album_artist
        };
        (
            artist.to_lowercase(),
            self.album.to_lowercase(),
            self.disc,
            self.number,
            &self.path,
        )
    }
}

/// Opens a file for its tags and its sound.
fn open(path: &Path) -> Result<symphonia::core::probe::ProbeResult, String> {
    let file = File::open(path).map_err(|error| error.to_string())?;
    let source = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    hint.with_extension(&extension(path));
    let format = FormatOptions {
        enable_gapless: true,
        ..Default::default()
    };
    symphonia::default::get_probe()
        .format(&hint, source, &format, &MetadataOptions::default())
        .map_err(|error| error.to_string())
}

/// The first track that is sound.
fn sound_track(format: &dyn FormatReader) -> Option<&symphonia::core::formats::Track> {
    format.tracks().iter().find(|track| {
        track.codec_params.codec != CODEC_TYPE_NULL && track.codec_params.sample_rate.is_some()
    })
}

/// Reads what the list shows of a file. A file without tags goes by its
/// name, split where it reads "Artist - Title".
pub fn read_song(path: &Path) -> Option<Song> {
    let mut probed = open(path).ok()?;
    let mut song = Song {
        path: path.to_path_buf(),
        ..Song::default()
    };
    let track = sound_track(probed.format.as_ref())?;
    let params = &track.codec_params;
    song.hz = params.sample_rate.unwrap_or_default();
    if let (Some(base), Some(frames)) = (params.time_base, params.n_frames) {
        let time = base.calc_time(frames);
        song.duration_ms = (time.seconds as f64 * 1000.0 + time.frac * 1000.0) as u32;
    }
    if song.duration_ms > 0
        && let Ok(size) = std::fs::metadata(path)
    {
        song.kbps = (size.len() * 8 / u64::from(song.duration_ms)) as u32;
    }
    if let Some(mut found) = probed.metadata.get()
        && let Some(tags) = found.skip_to_latest()
    {
        take_tags(&mut song, tags);
    }
    if let Some(tags) = probed.format.metadata().skip_to_latest() {
        take_tags(&mut song, tags);
    }
    if song.title.is_empty() {
        let name = path.file_stem()?.to_string_lossy();
        match name.split_once(" - ") {
            Some((artist, title)) if song.artist.is_empty() && !title.trim().is_empty() => {
                song.artist = artist.trim().to_string();
                song.title = title.trim().to_string();
            }
            _ => song.title = name.into_owned(),
        }
    }
    Some(song)
}

fn take_tags(song: &mut Song, tags: &MetadataRevision) {
    let number = |text: &str| {
        text.split('/')
            .next()
            .and_then(|number| number.trim().parse().ok())
            .unwrap_or_default()
    };
    for tag in tags.tags() {
        let value = tag.value.to_string();
        let value = value.trim_matches(['\0', ' ']).to_string();
        if value.is_empty() {
            continue;
        }
        match tag.std_key {
            Some(StandardTagKey::TrackTitle) => song.title = value,
            Some(StandardTagKey::Artist) => song.artist = value.replace('\0', ", "),
            Some(StandardTagKey::Album) => song.album = value,
            Some(StandardTagKey::AlbumArtist) => song.album_artist = value,
            Some(StandardTagKey::TrackNumber) => song.number = number(&value),
            Some(StandardTagKey::DiscNumber) => song.disc = number(&value),
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------
// The library
// ---------------------------------------------------------------------------

/// What the folders hold, as last reported.
#[derive(Clone, Debug, Default)]
pub struct Library {
    pub songs: Arc<Vec<Arc<Song>>>,
    /// Folders that are not there now, such as on a drive that is unplugged.
    pub missing: Vec<PathBuf>,
    /// Music files that do not play.
    pub unplayable: usize,
    /// Still reading, with the files read so far.
    pub reading: Option<usize>,
}

enum LibraryCommand {
    Folders(Vec<PathBuf>),
    Rescan,
}

/// A file as the index on disk remembers it.
#[derive(Serialize, Deserialize)]
struct Indexed {
    size: u64,
    modified: u64,
    song: Option<Song>,
}

type Index = HashMap<PathBuf, Indexed>;

/// Every music file below `folder`: those that play, and a count of the rest.
fn walk(
    folder: &Path,
    depth: usize,
    seen: &mut HashSet<PathBuf>,
    found: &mut Vec<PathBuf>,
) -> usize {
    // The same folder can be reached twice through a link, or for ever.
    if depth > MAX_DEPTH || !seen.insert(folder.canonicalize().unwrap_or_else(|_| folder.into())) {
        return 0;
    }
    let Ok(entries) = std::fs::read_dir(folder) else {
        return 0;
    };
    let mut unplayable = 0;
    for path in entries.flatten().map(|entry| entry.path()) {
        // Hidden files, among them the "._" twins macOS leaves on PC drives.
        let hidden = path
            .file_name()
            .is_none_or(|name| name.to_string_lossy().starts_with('.'));
        if hidden {
            continue;
        }
        if is_playable(&path) {
            found.push(path);
        } else if UNPLAYABLE.contains(&extension(&path).as_str()) {
            unplayable += 1;
        } else if path.is_dir() {
            unplayable += walk(&path, depth + 1, seen, found);
        }
    }
    unplayable
}

fn stamp(path: &Path) -> Option<(u64, u64)> {
    let metadata = std::fs::metadata(path).ok()?;
    let modified = metadata.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    Some((metadata.len(), modified.as_secs()))
}

/// Reads the folders. `report` hears of the songs so far now and then, and
/// says whether to stop because the folders changed.
fn scan(
    folders: &[PathBuf],
    index: &mut Index,
    mut report: impl FnMut(Library) -> bool,
) -> Option<Library> {
    let mut library = Library {
        reading: Some(0),
        ..Library::default()
    };
    let mut files = Vec::new();
    let mut seen = HashSet::new();
    for folder in folders {
        if folder.is_dir() {
            library.unplayable += walk(folder, 0, &mut seen, &mut files);
        } else {
            library.missing.push(folder.clone());
        }
    }
    let mut songs = Vec::with_capacity(files.len());
    let finished = |songs: &[Arc<Song>]| {
        let mut sorted = songs.to_vec();
        sorted.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
        Arc::new(sorted)
    };
    let mut reported = Instant::now();
    for (read, path) in files.into_iter().enumerate() {
        let stamp = stamp(&path);
        let known = index
            .get(&path)
            .filter(|known| stamp == Some((known.size, known.modified)))
            .map(|known| known.song.clone());
        let song = known.unwrap_or_else(|| {
            let song = read_song(&path);
            if let Some((size, modified)) = stamp {
                let song = song.clone();
                index.insert(
                    path.clone(),
                    Indexed {
                        size,
                        modified,
                        song,
                    },
                );
            }
            song
        });
        match song {
            Some(song) => songs.push(Arc::new(song)),
            None => library.unplayable += 1,
        }
        if reported.elapsed() > Duration::from_millis(700) {
            library.songs = finished(&songs);
            library.reading = Some(read + 1);
            if !report(library.clone()) {
                return None;
            }
            reported = Instant::now();
        }
    }
    library.songs = finished(&songs);
    library.reading = None;
    Some(library)
}

fn library_thread(
    commands: mpsc::Receiver<LibraryCommand>,
    index_file: PathBuf,
    shared: Arc<Mutex<Option<Library>>>,
    waker: Waker,
) {
    let mut index: Index = std::fs::read(&index_file)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Vec<(PathBuf, Indexed)>>(&bytes).ok())
        .map(|entries| entries.into_iter().collect())
        .unwrap_or_default();
    let send = |library: Library| {
        *shared.lock().unwrap_or_else(PoisonError::into_inner) = Some(library);
        waker.wake();
    };
    let mut folders: Vec<PathBuf> = Vec::new();
    let mut present: Vec<bool> = Vec::new();
    let mut waiting = None;
    loop {
        let command = match waiting.take() {
            Some(command) => Some(command),
            None => match commands.recv_timeout(DRIVE_CHECK) {
                Ok(command) => Some(command),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            },
        };
        match command {
            Some(LibraryCommand::Folders(chosen)) => folders = chosen,
            Some(LibraryCommand::Rescan) => {}
            // A drive that was plugged in or pulled out.
            None if folders
                .iter()
                .map(|folder| folder.is_dir())
                .eq(present.iter().copied()) =>
            {
                continue;
            }
            None => {}
        }
        present = folders.iter().map(|folder| folder.is_dir()).collect();
        let library = scan(&folders, &mut index, |library| {
            send(library);
            match commands.try_recv() {
                Ok(LibraryCommand::Rescan) | Err(_) => true,
                Ok(command) => {
                    waiting = Some(command);
                    false
                }
            }
        });
        let Some(library) = library else {
            continue;
        };
        // Forget files gone from folders that are there.
        let kept: HashSet<&PathBuf> = library.songs.iter().map(|song| &song.path).collect();
        index.retain(|path, known| {
            known.song.is_none() && path.exists()
                || kept.contains(path)
                || library
                    .missing
                    .iter()
                    .any(|folder| path.starts_with(folder))
        });
        let entries: Vec<(&PathBuf, &Indexed)> = index.iter().collect();
        if let Ok(bytes) = serde_json::to_vec(&entries) {
            let _ = index_file.parent().map(std::fs::create_dir_all);
            if let Err(error) = std::fs::write(&index_file, bytes) {
                log::warn!("could not save the music index: {error}");
            }
        }
        log::info!(
            "music folders: {} songs, {} unplayable, {} folders missing",
            library.songs.len(),
            library.unplayable,
            library.missing.len()
        );
        send(library);
    }
}

// ---------------------------------------------------------------------------
// Playback
// ---------------------------------------------------------------------------

/// What the playback thread reports.
#[derive(Default)]
struct Progress {
    /// Which load `position_ms`, `ended` and `error` are about.
    serial: AtomicU64,
    position_ms: AtomicU64,
    ended: AtomicBool,
    error: Mutex<Option<String>>,
}

enum PlayCommand {
    Load {
        path: PathBuf,
        serial: u64,
        from_ms: u32,
        play: bool,
        /// The song before it ended by itself, so its last sound plays out.
        gapless: bool,
    },
    Play,
    Pause,
    Seek(u32),
    Stop,
}

struct SharedVolume(Arc<AtomicU64>);

impl VolumeGetter for SharedVolume {
    fn attenuation_factor(&self) -> f64 {
        f64::from_bits(self.0.load(Ordering::Relaxed))
    }
}

/// Loudness follows the cube of the slider, close to how it is heard.
fn attenuation(percent: u8) -> f64 {
    (f64::from(percent.min(100)) / 100.0).powi(3)
}

/// A file being decoded.
struct Playing {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    track: u32,
    rate: u32,
    resampler: Option<Resampler>,
    buffer: Option<SampleBuffer<f32>>,
    /// Where the decoder is, in frames at `RATE`.
    frames: u64,
}

impl Playing {
    fn open(path: &Path) -> Result<Self, String> {
        let format = open(path)?.format;
        let track = sound_track(format.as_ref()).ok_or("no sound in this file")?;
        let decoder = symphonia::default::get_codecs()
            .make(&track.codec_params, &DecoderOptions::default())
            .map_err(|error| error.to_string())?;
        let rate = track.codec_params.sample_rate.unwrap_or(RATE);
        Ok(Self {
            track: track.id,
            rate,
            resampler: Resampler::new(rate, RATE, 2),
            decoder,
            format,
            buffer: None,
            frames: 0,
        })
    }

    fn seek(&mut self, ms: u32) {
        let time = Time::new(u64::from(ms / 1000), f64::from(ms % 1000) / 1000.0);
        let to = SeekTo::Time {
            time,
            track_id: Some(self.track),
        };
        if let Err(error) = self.format.seek(SeekMode::Accurate, to) {
            log::warn!("could not seek: {error}");
            return;
        }
        self.decoder.reset();
        if let Some(resampler) = &mut self.resampler {
            resampler.reset();
        }
        self.frames = u64::from(ms) * u64::from(RATE) / 1000;
    }

    /// The next stretch of sound, as stereo at `RATE`; none at the end.
    fn next(&mut self) -> Result<Option<Vec<f64>>, String> {
        let mut broken = 0;
        loop {
            let packet = match self.format.next_packet() {
                Ok(packet) => packet,
                Err(DecodeError::IoError(error))
                    if error.kind() == std::io::ErrorKind::UnexpectedEof =>
                {
                    return Ok(None);
                }
                Err(DecodeError::ResetRequired) => return Ok(None),
                Err(error) => return Err(error.to_string()),
            };
            if packet.track_id() != self.track {
                continue;
            }
            let decoded = match self.decoder.decode(&packet) {
                Ok(decoded) => decoded,
                // A damaged stretch is passed over, a damaged file is not.
                Err(DecodeError::DecodeError(error)) if broken < 200 => {
                    log::debug!("skipped a damaged packet: {error}");
                    broken += 1;
                    continue;
                }
                Err(error) => return Err(error.to_string()),
            };
            if decoded.frames() == 0 {
                continue;
            }
            let spec = *decoded.spec();
            // Some files only tell their true rate once decoded.
            if spec.rate != self.rate {
                self.rate = spec.rate;
                self.resampler = Resampler::new(spec.rate, RATE, 2);
            }
            let channels = spec.channels.count();
            let needed = decoded.capacity() * channels;
            if self
                .buffer
                .as_ref()
                .is_none_or(|buffer| buffer.capacity() < needed)
            {
                self.buffer = Some(SampleBuffer::new(decoded.capacity() as u64, spec));
            }
            let buffer = self.buffer.as_mut().expect("just made");
            buffer.copy_interleaved_ref(decoded);
            let stereo = to_stereo(buffer.samples(), channels);
            let samples = match &mut self.resampler {
                Some(resampler) => resampler.process(&stereo),
                None => stereo,
            };
            self.frames += samples.len() as u64 / 2;
            return Ok(Some(samples.into_iter().map(f64::from).collect()));
        }
    }
}

/// Two channels from any number: one is doubled, and what a surround file
/// has beyond left and right is folded in more quietly.
fn to_stereo(samples: &[f32], channels: usize) -> Vec<f32> {
    match channels {
        0 => Vec::new(),
        1 => samples.iter().flat_map(|sample| [*sample; 2]).collect(),
        2 => samples.to_vec(),
        _ => samples
            .chunks_exact(channels)
            .flat_map(|frame| {
                let rest: f32 = frame[2..].iter().sum::<f32>() * 0.5 / (channels - 2) as f32;
                [(frame[0] + rest) * 0.8, (frame[1] + rest) * 0.8]
            })
            .collect(),
    }
}

fn playback_thread(
    commands: mpsc::Receiver<PlayCommand>,
    mut sink: Box<dyn Sink>,
    control: Arc<AudioControl>,
    progress: Arc<Progress>,
    waker: Waker,
) {
    let mut converter = Converter::new(None);
    let mut current: Option<Playing> = None;
    let mut playing = false;
    let mut running = false;
    // Cuts the sound still queued, and lets the next through.
    let cut = || {
        control.interrupt();
        control.track_changed();
    };
    let report = |playing: &Playing| {
        let heard = (playing.frames * 1000 / u64::from(RATE)).saturating_sub(AHEAD_MS);
        progress.position_ms.store(heard, Ordering::Relaxed);
    };
    loop {
        let active = playing && current.is_some();
        let command = if active {
            match commands.try_recv() {
                Ok(command) => Some(command),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => break,
            }
        } else {
            // A song that ended leaves a moment for the next to follow on
            // before the output rests.
            let wait = if running { 400 } else { 3_600_000 };
            match commands.recv_timeout(Duration::from_millis(wait)) {
                Ok(command) => Some(command),
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if running {
                        let _ = sink.stop();
                        running = false;
                    }
                    continue;
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        };
        match command {
            Some(PlayCommand::Load {
                path,
                serial,
                from_ms,
                play,
                gapless,
            }) => {
                if !gapless {
                    cut();
                }
                progress.serial.store(serial, Ordering::SeqCst);
                progress.ended.store(false, Ordering::SeqCst);
                progress
                    .position_ms
                    .store(u64::from(from_ms), Ordering::Relaxed);
                playing = play;
                match Playing::open(&path) {
                    Ok(mut opened) => {
                        if from_ms > 0 {
                            opened.seek(from_ms);
                        }
                        current = Some(opened);
                    }
                    Err(error) => {
                        log::warn!("could not open {}: {error}", path.display());
                        current = None;
                        *progress
                            .error
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner) = Some(error);
                        waker.wake();
                    }
                }
            }
            Some(PlayCommand::Play) => playing = true,
            Some(PlayCommand::Pause) => {
                playing = false;
                if running {
                    let _ = sink.stop();
                    running = false;
                }
            }
            Some(PlayCommand::Seek(ms)) => {
                cut();
                if let Some(current) = &mut current {
                    current.seek(ms);
                }
                progress.position_ms.store(u64::from(ms), Ordering::Relaxed);
            }
            Some(PlayCommand::Stop) => {
                cut();
                playing = false;
                current = None;
                if running {
                    let _ = sink.stop();
                    running = false;
                }
            }
            None => {}
        }
        if !playing {
            continue;
        }
        let Some(song) = &mut current else {
            continue;
        };
        if !running {
            let _ = sink.start();
            running = true;
        }
        let failed = match song.next() {
            Ok(Some(samples)) => {
                report(song);
                sink.write(AudioPacket::Samples(samples), &mut converter)
                    .err()
                    .map(|error| error.to_string())
            }
            Ok(None) => {
                current = None;
                progress.ended.store(true, Ordering::SeqCst);
                waker.wake();
                None
            }
            Err(error) => {
                current = None;
                Some(error)
            }
        };
        if let Some(error) = failed {
            playing = false;
            *progress
                .error
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(error);
            waker.wake();
        }
    }
    let _ = sink.stop();
}

/// What happened since the last look.
#[derive(Debug, PartialEq)]
pub enum Happened {
    /// Files opened by hand were read and wait to be played.
    Opened(Vec<Arc<Song>>),
    /// The library was read, or read further.
    Library,
    /// The next song started by itself.
    Next,
    /// A song would not play, and why.
    Failed(String),
}

/// The player: the library, the list being played and the two threads.
pub struct Deck {
    pub library: Library,
    list: Vec<Arc<Song>>,
    /// The songs of `list` in the order they play.
    order: Vec<usize>,
    /// Where in `order` the song that is on sits.
    at: Option<usize>,
    /// Songs queued by hand right after the one that is on.
    queued: usize,
    pub playing: bool,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    volume: Arc<AtomicU64>,
    serial: u64,
    /// Songs in a row that would not play.
    failures: AtomicU32,
    progress: Arc<Progress>,
    player: Option<mpsc::Sender<PlayCommand>>,
    scanner: Option<mpsc::Sender<LibraryCommand>>,
    scanned: Arc<Mutex<Option<Library>>>,
    opened: Arc<Mutex<Option<Vec<Arc<Song>>>>>,
    asked: Instant,
    index_file: PathBuf,
    waker: Waker,
    tap: Arc<AudioTap>,
    eq: crate::eq::SharedEq,
    /// In tests nothing is opened or decoded.
    silent: bool,
}

impl Deck {
    pub fn new(
        waker: Waker,
        tap: Arc<AudioTap>,
        eq: crate::eq::SharedEq,
        index_file: PathBuf,
    ) -> Self {
        Self {
            library: Library::default(),
            list: Vec::new(),
            order: Vec::new(),
            at: None,
            queued: 0,
            playing: false,
            shuffle: false,
            repeat: RepeatMode::Off,
            volume: Arc::new(AtomicU64::new(attenuation(80).to_bits())),
            serial: 0,
            failures: AtomicU32::new(0),
            progress: Arc::default(),
            player: None,
            scanner: None,
            scanned: Arc::default(),
            opened: Arc::default(),
            asked: Instant::now(),
            index_file,
            waker,
            tap,
            eq,
            silent: cfg!(test),
        }
    }

    /// Reads `folders` from now on.
    pub fn set_folders(&mut self, folders: Vec<PathBuf>) {
        if folders.is_empty() && self.scanner.is_none() {
            return;
        }
        self.library.reading = Some(self.library.songs.len());
        self.ask(LibraryCommand::Folders(folders));
    }

    /// Looks for files added since, unless it just did.
    pub fn refresh(&mut self) {
        if self.scanner.is_some()
            && self.library.reading.is_none()
            && self.asked.elapsed() > Duration::from_secs(30)
        {
            self.ask(LibraryCommand::Rescan);
        }
    }

    /// Reads files dropped on the player, to play once read.
    pub fn open_files(&self, paths: Vec<PathBuf>) {
        let (opened, waker) = (Arc::clone(&self.opened), self.waker.clone());
        std::thread::spawn(move || {
            let songs: Vec<_> = paths
                .iter()
                .filter_map(|path| read_song(path).map(Arc::new))
                .collect();
            if !songs.is_empty() {
                *opened.lock().unwrap_or_else(PoisonError::into_inner) = Some(songs);
                waker.wake();
            }
        });
    }

    fn ask(&mut self, command: LibraryCommand) {
        self.asked = Instant::now();
        if self.silent {
            return;
        }
        let scanner = self.scanner.get_or_insert_with(|| {
            let (send, receive) = mpsc::channel();
            let (index, shared, waker) = (
                self.index_file.clone(),
                Arc::clone(&self.scanned),
                self.waker.clone(),
            );
            std::thread::Builder::new()
                .name("music-library".into())
                .spawn(move || library_thread(receive, index, shared, waker))
                .expect("a thread for the music library");
            send
        });
        let _ = scanner.send(command);
    }

    fn command(&mut self, command: PlayCommand, output: Output) {
        if self.silent {
            return;
        }
        if self.player.is_none() {
            let (send, receive) = mpsc::channel();
            let Output { device, buffer_ms } = output;
            let control = AudioControl::new(buffer_ms);
            let progress = Arc::clone(&self.progress);
            let (tap, eq, waker) = (Arc::clone(&self.tap), self.eq.clone(), self.waker.clone());
            let volume = Arc::clone(&self.volume);
            std::thread::Builder::new()
                .name("music-files".into())
                .spawn(move || {
                    let report = Arc::new(|message: String| log::warn!("{message}"));
                    let output = RodioSink::new(
                        device,
                        report,
                        Box::new(SharedVolume(Arc::clone(&volume))),
                        buffer_ms,
                        Arc::clone(&control),
                    );
                    let sink = Box::new(Tapped::new(
                        Box::new(output),
                        Arc::clone(&control),
                        tap,
                        Box::new(SharedVolume(volume)),
                        false,
                        eq,
                        Arc::new(AtomicU64::new(1.0f64.to_bits())),
                    ));
                    playback_thread(receive, sink, control, progress, waker);
                })
                .expect("a thread for music files");
            self.player = Some(send);
        }
        if let Some(player) = &self.player {
            let _ = player.send(command);
        }
    }

    /// Whether a music file is on, playing or paused.
    pub fn active(&self) -> bool {
        self.at.is_some()
    }

    pub fn current(&self) -> Option<&Arc<Song>> {
        self.list.get(*self.order.get(self.at?)?)
    }

    /// What plays after the song that is on, in order.
    pub fn upcoming(&self) -> impl Iterator<Item = &Arc<Song>> {
        let from = self.at.map_or(self.order.len(), |at| at + 1);
        self.order[from..].iter().map(|index| &self.list[*index])
    }

    pub fn position_ms(&self) -> u32 {
        let length = self.current().map_or(0, |song| song.duration_ms);
        let position = if self.progress.serial.load(Ordering::SeqCst) == self.serial {
            self.progress.position_ms.load(Ordering::Relaxed) as u32
        } else {
            0
        };
        if length > 0 {
            position.min(length)
        } else {
            position
        }
    }

    pub fn set_volume(&self, percent: u8) {
        self.volume
            .store(attenuation(percent).to_bits(), Ordering::Relaxed);
    }

    /// Plays `songs` from the one at `index`.
    pub fn play(&mut self, songs: Vec<Arc<Song>>, index: usize, output: Output) {
        if index >= songs.len() {
            return;
        }
        self.order = (0..songs.len()).collect();
        self.list = songs;
        self.at = Some(index);
        self.queued = 0;
        if self.shuffle {
            self.order.swap(0, index);
            self.at = Some(0);
            self.order[1..].shuffle(&mut rand::rng());
        }
        self.failures.store(0, Ordering::Relaxed);
        self.load(true, false, output);
    }

    fn load(&mut self, play: bool, gapless: bool, output: Output) {
        let Some(path) = self.current().map(|song| song.path.clone()) else {
            return;
        };
        self.serial += 1;
        self.playing = play;
        let command = PlayCommand::Load {
            path,
            serial: self.serial,
            from_ms: 0,
            play,
            gapless,
        };
        self.command(command, output);
    }

    /// Shows songs as playing, for the demo's pictures.
    #[cfg(feature = "demo")]
    pub fn play_silently(&mut self, songs: Vec<Arc<Song>>, index: usize, position_ms: u32) {
        self.silent = true;
        self.play(songs, index, Output::default());
        self.progress.serial.store(self.serial, Ordering::SeqCst);
        self.progress
            .position_ms
            .store(u64::from(position_ms), Ordering::Relaxed);
    }

    /// Lets go of the file, so that something else can play.
    pub fn stop(&mut self) {
        if self.active() {
            self.at = None;
            self.playing = false;
            self.list.clear();
            self.order.clear();
            self.queued = 0;
            self.command(PlayCommand::Stop, Output::default());
        }
    }

    pub fn toggle(&mut self, output: Output) {
        if self.active() {
            self.playing = !self.playing;
            let command = if self.playing {
                PlayCommand::Play
            } else {
                PlayCommand::Pause
            };
            self.command(command, output);
        }
    }

    pub fn seek(&mut self, ms: u32, output: Output) {
        if self.active() {
            self.progress
                .position_ms
                .store(u64::from(ms), Ordering::Relaxed);
            self.command(PlayCommand::Seek(ms), output);
        }
    }

    /// The next song. At the end of the list it starts over, or, when the
    /// last song ran out with Repeat off, stays on the first one, paused.
    fn advance(&mut self, by_itself: bool, output: Output) -> bool {
        let Some(at) = self.at else {
            return false;
        };
        if by_itself && self.repeat == RepeatMode::Track {
            self.load(true, true, output);
            return true;
        }
        self.queued = self.queued.saturating_sub(1);
        if at + 1 < self.order.len() {
            self.at = Some(at + 1);
            self.load(true, by_itself, output);
            return true;
        }
        if self.shuffle {
            self.order.shuffle(&mut rand::rng());
        }
        self.at = Some(0);
        let go_on = !by_itself || self.repeat == RepeatMode::Context;
        self.load(go_on, by_itself, output);
        go_on
    }

    pub fn next(&mut self, output: Output) {
        self.failures.store(0, Ordering::Relaxed);
        self.advance(false, output);
    }

    /// Back to the start of the song, or to the one before it early on.
    pub fn previous(&mut self, output: Output) {
        match self.at {
            Some(at) if at > 0 && self.position_ms() < 3000 => {
                self.at = Some(at - 1);
                self.queued = 0;
                self.load(true, false, output);
            }
            Some(_) => self.seek(0, output),
            None => {}
        }
    }

    /// Plays the upcoming song at `index` now; those before it are passed.
    pub fn jump(&mut self, index: usize, output: Output) {
        if let Some(at) = self.at
            && at + 1 + index < self.order.len()
        {
            self.at = Some(at + 1 + index);
            self.queued = self.queued.saturating_sub(index + 1);
            self.load(true, false, output);
        }
    }

    pub fn set_shuffle(&mut self, shuffle: bool) {
        self.shuffle = shuffle;
        let Some(at) = self.at else {
            return;
        };
        if shuffle {
            // What was queued by hand keeps its place.
            let from = (at + 1 + self.queued).min(self.order.len());
            self.order[from..].shuffle(&mut rand::rng());
        } else {
            let on = self.order[at];
            self.order.sort_unstable();
            self.at = self.order.iter().position(|index| *index == on);
            self.queued = 0;
        }
    }

    /// Queues a song after those queued before it.
    pub fn queue(&mut self, song: Arc<Song>) {
        if let Some(at) = self.at {
            self.list.push(song);
            let place = (at + 1 + self.queued).min(self.order.len());
            self.order.insert(place, self.list.len() - 1);
            self.queued += 1;
        }
    }

    /// Takes upcoming songs off the list, by their places in it.
    pub fn remove(&mut self, places: &[usize]) {
        let Some(at) = self.at else {
            return;
        };
        let mut places = places.to_vec();
        places.sort_unstable();
        places.dedup();
        for place in places.into_iter().rev() {
            if at + 1 + place < self.order.len() {
                self.order.remove(at + 1 + place);
                if place < self.queued {
                    self.queued -= 1;
                }
            }
        }
    }

    pub fn clear_upcoming(&mut self) {
        if let Some(at) = self.at {
            self.order.truncate(at + 1);
            self.queued = 0;
        }
    }

    /// The song of the library or the list at `uri`.
    pub fn song(&self, uri: &str) -> Option<Arc<Song>> {
        let path = Path::new(uri.strip_prefix(SCHEME)?);
        self.list
            .iter()
            .chain(self.library.songs.iter())
            .find(|song| song.path == path)
            .cloned()
    }

    /// Takes in what the threads reported, and goes on to the next song when
    /// one ended.
    pub fn poll(&mut self, output: Output) -> Vec<Happened> {
        let mut happened = Vec::new();
        let scanned = self
            .scanned
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(library) = scanned {
            self.library = library;
            happened.push(Happened::Library);
        }
        let opened = self
            .opened
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        happened.extend(opened.map(Happened::Opened));
        if self.progress.serial.load(Ordering::SeqCst) != self.serial || !self.active() {
            return happened;
        }
        let error = self
            .progress
            .error
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(error) = error {
            let name = self
                .current()
                .map_or_else(String::new, |song| song.title.clone());
            happened.push(Happened::Failed(format!("{name}: {error}")));
            // One bad file is skipped; a run of them means the drive is gone
            // or the output is, and stops.
            if self.failures.fetch_add(1, Ordering::Relaxed) < 3 && self.order.len() > 1 {
                self.advance(false, output);
            } else {
                self.playing = false;
            }
        } else if self.progress.ended.swap(false, Ordering::SeqCst) {
            self.failures.store(0, Ordering::Relaxed);
            self.advance(true, output);
            happened.push(Happened::Next);
        }
        happened
    }
}

/// The sound output chosen in the settings.
#[derive(Clone, Default)]
pub struct Output {
    pub device: Option<String>,
    pub buffer_ms: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("nullwave-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    /// A WAV file of `seconds` of a tone, at `rate` with `channels`.
    fn wav(path: &Path, seconds: u32, rate: u32, channels: u16) {
        let frames = seconds * rate;
        let size = frames * u32::from(channels) * 2;
        let mut bytes = Vec::new();
        bytes.extend(b"RIFF");
        bytes.extend((36 + size).to_le_bytes());
        bytes.extend(b"WAVEfmt ");
        bytes.extend(16u32.to_le_bytes());
        bytes.extend(1u16.to_le_bytes());
        bytes.extend(channels.to_le_bytes());
        bytes.extend(rate.to_le_bytes());
        bytes.extend((rate * u32::from(channels) * 2).to_le_bytes());
        bytes.extend((channels * 2).to_le_bytes());
        bytes.extend(16u16.to_le_bytes());
        bytes.extend(b"data");
        bytes.extend(size.to_le_bytes());
        for frame in 0..frames {
            let sample = ((frame as f32 * 0.06).sin() * 8000.0) as i16;
            for _ in 0..channels {
                bytes.extend(sample.to_le_bytes());
            }
        }
        std::fs::write(path, bytes).unwrap();
    }

    fn deck() -> Deck {
        Deck::new(
            Waker::default(),
            AudioTap::new(),
            crate::eq::shared(),
            std::env::temp_dir().join("nullwave-index-test.json"),
        )
    }

    fn songs(names: &[&str]) -> Vec<Arc<Song>> {
        names
            .iter()
            .map(|name| {
                Arc::new(Song {
                    path: format!("/{name}").into(),
                    title: name.to_string(),
                    duration_ms: 1000,
                    ..Song::default()
                })
            })
            .collect()
    }

    fn on(deck: &Deck) -> &str {
        &deck.current().unwrap().title
    }

    fn next_up(deck: &Deck) -> Vec<&str> {
        deck.upcoming().map(|song| song.title.as_str()).collect()
    }

    #[test]
    fn several_folders_are_read_and_a_missing_drive_is_named() {
        let (one, two) = (folder("one"), folder("two"));
        std::fs::create_dir_all(one.join("album")).unwrap();
        wav(&one.join("album/Ida Rask - Copper Sun.wav"), 2, 22_050, 1);
        wav(&one.join("._Ida Rask - Copper Sun.wav"), 1, 22_050, 1);
        wav(&two.join("Untitled.wav"), 1, 48_000, 2);
        std::fs::write(two.join("old.wma"), b"").unwrap();
        std::fs::write(two.join("broken.mp3"), b"not music").unwrap();
        let gone = PathBuf::from("/nowhere/drive");
        let mut index = Index::new();
        let folders = [one.clone(), two.clone(), gone.clone()];
        let library = scan(&folders, &mut index, |_| true).unwrap();
        let found: Vec<_> = library
            .songs
            .iter()
            .map(|song| (song.artist.as_str(), song.title.as_str(), song.duration_ms))
            .collect();
        assert_eq!(
            found,
            [("", "Untitled", 1000), ("Ida Rask", "Copper Sun", 2000)]
        );
        assert_eq!(library.unplayable, 2);
        assert_eq!(library.missing, [gone]);
        // The next scan answers from the index, the broken file included.
        assert_eq!(index.len(), 3);
        let bytes = serde_json::to_vec(&index.iter().collect::<Vec<_>>()).unwrap();
        let kept: Vec<(PathBuf, Indexed)> = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(kept.len(), 3);
        for path in [one, two] {
            let _ = std::fs::remove_dir_all(path);
        }
    }

    /// Every rate and channel count comes out as stereo at the chain's rate,
    /// and a seek lands where it was asked to.
    #[test]
    fn files_decode_to_stereo_at_one_rate() {
        let folder = folder("decode");
        for (rate, channels) in [(44_100, 2), (22_050, 1), (48_000, 2), (96_000, 6)] {
            let path = folder.join(format!("{rate}-{channels}.wav"));
            wav(&path, 2, rate, channels);
            let mut playing = Playing::open(&path).unwrap();
            let mut frames = 0;
            while let Some(samples) = playing.next().unwrap() {
                assert!(samples.iter().all(|sample| sample.abs() <= 1.0));
                frames += samples.len() / 2;
            }
            assert!(frames.abs_diff(88_200) < 200, "{rate} {channels}: {frames}");
            let mut playing = Playing::open(&path).unwrap();
            playing.seek(1500);
            let mut frames = 0;
            while let Some(samples) = playing.next().unwrap() {
                frames += samples.len() / 2;
            }
            assert!(
                frames.abs_diff(22_050) < 2_500,
                "{rate}: {frames} after a seek"
            );
        }
        let _ = std::fs::remove_dir_all(folder);
    }

    /// Decodes every file in the folder named by `NULLWAVE_MUSIC`, by hand.
    #[test]
    #[ignore = "needs a folder of music"]
    fn real_files_decode() {
        let folder = PathBuf::from(std::env::var("NULLWAVE_MUSIC").unwrap());
        let library = scan(&[folder], &mut Index::new(), |_| true).unwrap();
        println!("unplayable: {}", library.unplayable);
        for song in library.songs.iter() {
            let mut playing = Playing::open(&song.path).unwrap();
            let (mut frames, mut peak) = (0, 0.0f64);
            while let Some(samples) = playing.next().unwrap() {
                frames += samples.len() / 2;
                peak = samples
                    .iter()
                    .fold(peak, |peak, sample| peak.max(sample.abs()));
            }
            println!(
                "{:?} {} - {} [{}] {} ms, {} kbps, {} Hz: {} ms decoded, peak {peak:.2}",
                song.path.file_name().unwrap(),
                song.artist,
                song.title,
                song.album,
                song.duration_ms,
                song.kbps,
                song.hz,
                frames * 1000 / RATE as usize
            );
        }
    }

    /// The whole playback thread, into a sink that only counts.
    #[test]
    fn a_file_plays_to_its_end_and_reports_it() {
        struct Counter(Arc<AtomicU64>);
        impl Sink for Counter {
            fn write(
                &mut self,
                packet: AudioPacket,
                _: &mut Converter,
            ) -> librespot_playback::audio_backend::SinkResult<()> {
                let samples = packet.samples().unwrap().len() as u64;
                self.0.fetch_add(samples / 2, Ordering::SeqCst);
                Ok(())
            }
        }
        let folder = folder("play");
        let path = folder.join("tone.wav");
        wav(&path, 1, 44_100, 2);
        let heard = Arc::new(AtomicU64::new(0));
        let progress = Arc::new(Progress::default());
        let (send, receive) = mpsc::channel();
        let sink = Box::new(Counter(Arc::clone(&heard)));
        let thread = {
            let progress = Arc::clone(&progress);
            std::thread::spawn(move || {
                playback_thread(
                    receive,
                    sink,
                    AudioControl::new(100),
                    progress,
                    Waker::default(),
                )
            })
        };
        let load = |path: PathBuf, serial| PlayCommand::Load {
            path,
            serial,
            from_ms: 0,
            play: true,
            gapless: false,
        };
        let wait = |done: &dyn Fn() -> bool| {
            let start = Instant::now();
            while !done() {
                assert!(start.elapsed() < Duration::from_secs(20));
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        send.send(load(path, 1)).unwrap();
        wait(&|| progress.ended.load(Ordering::SeqCst));
        assert_eq!(heard.load(Ordering::SeqCst), 44_100);
        // A file that is not there says so.
        send.send(load("/nowhere.mp3".into(), 2)).unwrap();
        wait(&|| progress.error.lock().unwrap().is_some());
        drop(send);
        thread.join().unwrap();
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn songs_follow_on_and_the_list_ends_paused_on_its_first() {
        let mut deck = deck();
        deck.play(songs(&["a", "b", "c"]), 1, Output::default());
        assert_eq!((on(&deck), next_up(&deck)), ("b", vec!["c"]));
        let ended = |deck: &mut Deck| {
            deck.progress.serial.store(deck.serial, Ordering::SeqCst);
            deck.progress.ended.store(true, Ordering::SeqCst);
            deck.poll(Output::default())
        };
        assert_eq!(ended(&mut deck), [Happened::Next]);
        assert_eq!(on(&deck), "c");
        ended(&mut deck);
        assert_eq!((on(&deck), deck.playing), ("a", false));
        deck.toggle(Output::default());
        deck.repeat = RepeatMode::Track;
        ended(&mut deck);
        assert_eq!((on(&deck), deck.playing), ("a", true));
        deck.repeat = RepeatMode::Context;
        deck.jump(1, Output::default());
        assert_eq!(on(&deck), "c");
        ended(&mut deck);
        assert_eq!((on(&deck), deck.playing), ("a", true));
    }

    #[test]
    fn queued_songs_come_first_and_shuffle_can_be_undone() {
        let mut deck = deck();
        deck.play(songs(&["a", "b", "c", "d"]), 0, Output::default());
        for song in songs(&["x", "y"]) {
            deck.queue(song);
        }
        assert_eq!(next_up(&deck), ["x", "y", "b", "c", "d"]);
        deck.set_shuffle(true);
        assert_eq!(&next_up(&deck)[..2], ["x", "y"]);
        deck.remove(&[0]);
        assert_eq!(next_up(&deck)[0], "y");
        deck.next(Output::default());
        assert_eq!(on(&deck), "y");
        deck.set_shuffle(false);
        assert_eq!(on(&deck), "y");
        deck.clear_upcoming();
        assert!(next_up(&deck).is_empty());
        deck.stop();
        assert!(!deck.active());
    }

    #[test]
    fn a_run_of_bad_files_stops_instead_of_racing_on() {
        let mut deck = deck();
        deck.repeat = RepeatMode::Context;
        deck.play(songs(&["a", "b"]), 0, Output::default());
        for _ in 0..4 {
            deck.progress.serial.store(deck.serial, Ordering::SeqCst);
            *deck.progress.error.lock().unwrap() = Some("gone".into());
            assert!(matches!(
                deck.poll(Output::default())[..],
                [Happened::Failed(_)]
            ));
        }
        assert!(!deck.playing);
    }
}
