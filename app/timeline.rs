//! The edited sequence: clips that follow one another with no gaps, and edits that can be undone.
//! Pure: no files, no clock, no platform.

use crate::motion::{Anim, AnimGroup, View};
use crate::words::Word;

/// Units per second. Frames of 24, 25, 30 and 60 fps, their 1000/1001 forms, and samples of 44.1 and 48 kHz are all
/// whole numbers of these.
pub const TICKS: i64 = 705_600_000;
/// Cuts land on 1/60 s.
pub const GRID: i64 = TICKS / 60;
pub const MIN_LEN: i64 = GRID * 2;
pub const MAX_UNDO: usize = 500;
/// In percent.
pub const MAX_VOLUME: u32 = 200;
/// In percent. The pitch stays what it was.
pub const MIN_SPEED: u32 = 25;
pub const MAX_SPEED: u32 = 400;
/// How long a sound takes to fade out, if it does.
pub const FADE: i64 = TICKS * 2;
/// How long a transition may take.
pub const MIN_JOIN: i64 = GRID * 12;
pub const MAX_JOIN: i64 = TICKS * 2;
/// A title's size, in pixels of a frame whose shorter side has 1080.
pub const MIN_SIZE: u32 = 30;
pub const MAX_SIZE: u32 = 300;
/// In bytes.
pub const MAX_TITLE: usize = 1000;
/// Titles on different lanes may be on at once.
pub const LANES: u32 = 3;
/// How many clips may lie over the main ones at once, each on a lane of its own.
pub const LAYERS: u32 = 4;
/// How many audio/music lanes may play simultaneously (BGM + voiceover + SFX).
pub const SOUNDS: usize = 4;
/// Titles and pictures are placed in units of a 10,000th of the frame, and pictures cropped in as many of themselves.
pub const WHOLE: i32 = 10_000;
/// A picture is a file that stands still for a day. A clip of it begins in the middle, so that both its ends can be pulled.
pub const STILL: i64 = TICKS * 86_400;
/// How long a picture is on when it is put in.
pub const STILL_LEN: i64 = TICKS * 3;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Dissolve, Black, Flash, SlideLeft, SlideRight, SlideUp, SlideDown, ZoomIn, ZoomOut, Spin, Blur, Glitch }
impl Kind {
    pub const ALL: [Kind; 12] = [Self::Dissolve, Self::Black, Self::Flash, Self::SlideLeft, Self::SlideRight, Self::SlideUp, Self::SlideDown, Self::ZoomIn, Self::ZoomOut, Self::Spin, Self::Blur, Self::Glitch];
    /// Whether both clips are on simultaneously across the cut (equal-power audio crossfade).
    pub fn overlaps(self) -> bool { !matches!(self, Self::Black | Self::Flash) }
    pub fn id(self) -> &'static str {
        match self {
            Self::Dissolve => "dissolve", Self::Black => "black", Self::Flash => "flash",
            Self::SlideLeft => "slide_left", Self::SlideRight => "slide_right", Self::SlideUp => "slide_up", Self::SlideDown => "slide_down",
            Self::ZoomIn => "zoom_in", Self::ZoomOut => "zoom_out", Self::Spin => "spin", Self::Blur => "blur", Self::Glitch => "glitch",
        }
    }
    pub fn from_id(s: &str) -> Option<Kind> { Self::ALL.into_iter().find(|k| k.id() == s) }
    pub fn label(self) -> (&'static str, &'static str) {
        match self {
            Self::Dissolve => ("Hòa tan", "Dissolve"), Self::Black => ("Qua đen", "Black"), Self::Flash => ("Chớp trắng", "Flash"),
            Self::SlideLeft => ("Trượt trái", "Slide left"), Self::SlideRight => ("Trượt phải", "Slide right"),
            Self::SlideUp => ("Trượt lên", "Slide up"), Self::SlideDown => ("Trượt xuống", "Slide down"),
            Self::ZoomIn => ("Phóng vào", "Zoom in"), Self::ZoomOut => ("Thu ra", "Zoom out"),
            Self::Spin => ("Xoay", "Spin"), Self::Blur => ("Xóa mờ", "Blur"), Self::Glitch => ("Glitch", "Glitch"),
        }
    }
    pub fn glyph(self) -> &'static str {
        match self {
            Self::Black => "■", Self::Flash => "□", Self::SlideLeft | Self::SlideRight => "↔",
            Self::SlideUp | Self::SlideDown => "↕", Self::ZoomIn | Self::ZoomOut => "⊕", Self::Spin => "↻",
            Self::Glitch => "≈", _ => "◧",
        }
    }
}
/// How a clip follows the one before it. The cut is in the middle of it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Join { pub kind: Kind, pub len: i64 }
impl Join { pub fn valid(&self) -> bool { self.len >= MIN_JOIN && self.len <= MAX_JOIN } }

/// How a clip's colors are changed, from -100 to 100 each: brightness, contrast, how colorful, how warm.
pub type Look = [i32; 4];
pub const PLAIN: Look = [0; 4];

/// How large a clip's picture may be, in percent.
pub const MIN_SCALE: i32 = 10;
pub const MAX_SCALE: i32 = 1000;
/// How much of a picture must be left when it is cropped, on each of its sides.
pub const MIN_CROP: i32 = 500;
/// How a clip's picture lies in the frame. It is cropped first, then mirrored, made larger or smaller, and turned.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pose {
    /// The middle.
    pub x: i32,
    pub y: i32,
    /// In percent. At 100 what is left after cropping is as large as fits in the frame.
    pub scale: i32,
    /// Clockwise, in degrees, from -180 to 180.
    pub angle: i32,
    /// In percent.
    pub opacity: i32,
    /// What is cut off on the left, at the top, on the right and at the bottom.
    pub crop: [i32; 4],
    /// Left and right changed, and top and bottom.
    pub flip: [bool; 2],
}
impl Pose {
    pub const PLAIN: Pose = Pose { x: WHOLE / 2, y: WHOLE / 2, scale: 100, angle: 0, opacity: 100, crop: [0; 4], flip: [false; 2] };
    pub fn valid(&self) -> bool {
        let place = |x: i32| x >= -WHOLE && x <= WHOLE * 2;
        let c = self.crop;
        place(self.x) && place(self.y) && self.scale >= MIN_SCALE && self.scale <= MAX_SCALE && self.angle >= -180 && self.angle <= 180
            && self.opacity >= 0 && self.opacity <= 100 && c.iter().all(|x| *x >= 0 && *x <= WHOLE) && c[0] + c[2] <= WHOLE - MIN_CROP && c[1] + c[3] <= WHOLE - MIN_CROP
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Clip {
    pub id: u32,
    pub media: u32,
    /// Where it begins in the media.
    pub from: i64,
    /// On the timeline.
    pub len: i64,
    pub muted: bool,
    pub volume: u32,
    pub speed: u32,
    /// Means nothing for the first clip.
    pub join: Option<Join>,
    pub view: View,
}
impl Clip {
    /// How much of the media it shows.
    pub fn span(&self) -> i64 { span(self.len, self.speed) }
    /// The file's time at `offset` into the clip.
    pub fn at(&self, offset: i64) -> i64 { self.from + span(offset, self.speed) }
}
/// How much of a file goes by in `len` at a speed, and how long a part of a file takes. Both round down, so that neither
/// reaches past the end of the file.
pub fn span(len: i64, speed: u32) -> i64 { (len * speed as i64).div_euclid(100) }
pub fn lasting(span: i64, speed: u32) -> i64 { (span * 100).div_euclid(speed as i64) }

/// Music, or any other sound, laid under the clips. It stays at its time when they change.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Sound {
    pub id: u32,
    pub media: u32,
    /// Where it begins on the timeline.
    pub start: i64,
    pub from: i64,
    pub len: i64,
    pub muted: bool,
    pub volume: u32,
    /// The length of the start that fades in, or 0.
    pub rise: i64,
    /// The length of the end that fades out, or 0.
    pub fade: i64,
    /// Audio lane 0..SOUNDS.
    pub lane: u32,
    /// Whether detected beat markers are shown and snapped to on the timeline.
    pub beats: bool,
}
impl Sound {
    pub fn end(&self) -> i64 { self.start + self.len }
    fn valid(&self) -> bool {
        self.start >= 0 && self.from >= 0 && self.len >= MIN_LEN && self.volume <= MAX_VOLUME
            && self.rise >= 0 && self.rise <= FADE * 30 && self.fade >= 0 && self.fade <= FADE * 30 && (self.lane as usize) < SOUNDS
    }
}

/// Auto-contrast outline color (black around light text, white around dark text).
pub const STROKE_AUTO: u32 = 0xFF00_0000;
/// Default outline thickness (matches 0.035 * px).
pub const DEFAULT_STROKE: u8 = 35;

/// Words over the picture. Like music, they stay at their time when the clips change.
#[derive(Clone, PartialEq, Debug)]
pub struct Title {
    pub id: u32,
    pub start: i64,
    pub len: i64,
    pub text: String,
    pub size: u32,
    /// 0xRRGGBB.
    pub color: u32,
    /// The middle.
    pub x: i32,
    pub y: i32,
    /// From 0. Those on higher lanes lie over the others.
    pub lane: u32,
    /// Made from speech, so that making captions again can replace it. It stays so when it is edited.
    pub caption: bool,
    /// Font family name; empty means default ("Segoe UI").
    pub font: String,
    pub bold: bool,
    pub italic: bool,
    /// 0 = center, 1 = left, 2 = right.
    pub align: u8,
    /// 0xRRGGBB, or `STROKE_AUTO` for automatic dark/light outline.
    pub stroke_color: u32,
    /// 0..=100 (default 35).
    pub stroke_width: u8,
    /// 0..=100 (default 0 = off).
    pub shadow: u8,
    /// 0xRRGGBB background box color.
    pub bg_color: u32,
    /// 0..=100 (default 0 = off).
    pub bg_alpha: u8,
    pub enter: Option<Anim>,
    pub leave: Option<Anim>,
    pub loop_: Option<Anim>,
    /// Word timings relative to `start`, in ticks, for karaoke word-by-word highlight.
    pub words: Vec<Word>,
    /// Highlight color (0xRRGGBB) for the currently spoken word; `None` = off.
    pub highlight: Option<u32>,
}
impl Title {
    pub fn plain(id: u32, start: i64, len: i64, text: String, size: u32, color: u32, x: i32, y: i32, lane: u32, caption: bool) -> Title {
        Title {
            id, start, len, text, size, color, x, y, lane, caption,
            font: String::new(), bold: true, italic: false, align: 0,
            stroke_color: STROKE_AUTO, stroke_width: DEFAULT_STROKE, shadow: 0, bg_color: 0, bg_alpha: 0,
            enter: None, leave: None, loop_: None, words: Vec::new(), highlight: None,
        }
    }
    pub fn anim(&self, g: AnimGroup) -> Option<Anim> { match g { AnimGroup::Enter => self.enter, AnimGroup::Leave => self.leave, AnimGroup::Loop => self.loop_ } }
    pub fn with_anim(&self, g: AnimGroup, a: Option<Anim>) -> Title {
        let mut t = self.clone();
        match g { AnimGroup::Enter => t.enter = a, AnimGroup::Leave => t.leave = a, AnimGroup::Loop => t.loop_ = a }
        t
    }
    /// Style flags for DirectWrite: bit 0 = bold, bit 1 = italic, bits 2..3 = align.
    pub fn flags(&self) -> u32 { (self.bold as u32) | ((self.italic as u32) << 1) | ((self.align as u32 & 3) << 2) }
    pub fn end(&self) -> i64 { self.start + self.len }
    fn valid(&self) -> bool {
        self.start >= 0 && self.len >= MIN_LEN && !self.text.is_empty() && self.text.len() <= MAX_TITLE
            && self.size >= MIN_SIZE && self.size <= MAX_SIZE && self.color <= 0xFF_FFFF
            && self.x >= 0 && self.x <= WHOLE && self.y >= 0 && self.y <= WHOLE && self.lane < LANES
            && self.font.len() <= 128 && self.align <= 2
            && (self.stroke_color == STROKE_AUTO || self.stroke_color <= 0xFF_FFFF)
            && self.stroke_width <= 100 && self.shadow <= 100 && self.bg_color <= 0xFF_FFFF && self.bg_alpha <= 100
            && self.enter.is_none_or(|a| a.valid(AnimGroup::Enter))
            && self.leave.is_none_or(|a| a.valid(AnimGroup::Leave))
            && self.loop_.is_none_or(|a| a.valid(AnimGroup::Loop))
            && self.highlight.is_none_or(|c| c <= 0xFF_FFFF)
            && self.words.len() <= 200
    }
}

/// A clip that lies over the main ones. Like music and titles it stays at its time when they change. It has no transition.
#[derive(Clone, PartialEq, Debug)]
pub struct Layer {
    pub start: i64,
    /// From 0. The higher one lies over the other.
    pub lane: u32,
    pub clip: Clip,
}
impl Layer {
    pub fn end(&self) -> i64 { self.start + self.clip.len }
    fn valid(&self) -> bool {
        let c = &self.clip;
        self.start >= 0 && self.lane < LAYERS && c.len >= MIN_LEN && c.from >= 0 && c.speed >= MIN_SPEED && c.speed <= MAX_SPEED && c.volume <= MAX_VOLUME
            && c.join.is_none() && c.view.valid()
    }
}

/// What lies on a lane at a time of its own, none over another.
pub trait Span {
    fn id(&self) -> u32;
    fn from_to(&self) -> (i64, i64);
}
impl Span for Sound { fn id(&self) -> u32 { self.id } fn from_to(&self) -> (i64, i64) { (self.start, self.end()) } }
impl Span for Layer { fn id(&self) -> u32 { self.clip.id } fn from_to(&self) -> (i64, i64) { (self.start, self.end()) } }
impl Span for Title { fn id(&self) -> u32 { self.id } fn from_to(&self) -> (i64, i64) { (self.start, self.end()) } }
/// The free time around one: where the one before it ends, and where the next one starts.
pub fn around<S: Span>(all: &Vec<S>, at: usize) -> (i64, i64) {
    (if at > 0 { all[at - 1].from_to().1 } else { 0 }, if at + 1 < all.len() { all[at + 1].from_to().0 } else { i64::MAX })
}
/// The start nearest to `start` at which `len` is free, not counting the one with the id `but`.
pub fn room<S: Span>(all: &Vec<S>, start: i64, len: i64, but: u32) -> i64 {
    let mut free = 0;
    let mut best: Option<i64> = None;
    let mut try_gap = |low: i64, high: i64| {
        if high - low < len { return; }
        let t = if start < low { low } else if start > high - len { high - len } else { start };
        let nearer = match best { Some(b) => (t - start).abs() < (b - start).abs(), None => true };
        if nearer { best = Some(t); }
    };
    for s in all.iter() {
        if s.id() == but { continue; }
        let (from, to) = s.from_to();
        try_gap(free, from);
        free = to;
    }
    try_gap(free, i64::MAX / 2);
    best.unwrap_or(free)
}
/// The free time from `time`, or from the end of what is on then, up to the next one or `end`.
pub fn gap<S: Span>(all: &Vec<S>, time: i64, end: i64) -> (i64, i64) {
    let (mut start, mut end) = (if time > 0 { time } else { 0 }, end);
    for s in all.iter() {
        let (from, to) = s.from_to();
        if from <= start && start < to { start = to; } else if from > start && from < end { end = from; }
    }
    (start, end)
}
/// Where in the list one goes, if its time is free.
fn place<S: Span>(all: &Vec<S>, new: &S) -> Option<usize> {
    let (from, to) = new.from_to();
    let at = all.iter().take_while(|s| s.from_to().0 < from).count();
    if at > 0 && all[at - 1].from_to().1 > from { return None; }
    if at < all.len() && to > all[at].from_to().0 { return None; }
    Some(at)
}

#[derive(Clone, PartialEq, Debug)]
pub enum Edit {
    Insert { at: usize, clip: Clip },
    Delete { at: usize },
    /// `to` is the index that the clip has afterwards.
    Move { from: usize, to: usize },
    Trim { at: usize, from: i64, len: i64 },
    /// The second part gets the id `id`.
    Split { at: usize, offset: i64, id: u32 },
    /// Undoes a split: the clip after `at` is a continuation of it.
    Join { at: usize },
    SetMuted { at: usize, muted: bool },
    SetVolume { at: usize, volume: u32 },
    /// `len` is the length that it has then.
    SetSpeed { at: usize, speed: u32, len: i64 },
    /// How clips and layers look, by their ids.
    SetViews { views: Vec<(u32, View)> },
    SetJoin { at: usize, join: Option<Join> },
    /// Sets transitions on several cuts at once (e.g. "For all cuts"), undoable in one step.
    SetJoins { joins: Vec<(usize, Option<Join>)> },
    AddSound { sound: Sound },
    DeleteSound { id: u32 },
    /// Replaces the one with the same id.
    SetSound { sound: Sound },
    /// The second part gets the id `new`.
    SplitSound { id: u32, offset: i64, new: u32 },
    /// Undoes a split.
    JoinSound { id: u32 },
    AddTitle { title: Title },
    DeleteTitle { id: u32 },
    /// Replaces the one with the same id.
    SetTitle { title: Title },
    /// Takes away those with the ids in `gone` and adds `titles`: many at once, as captions are.
    SwapTitles { gone: Vec<u32>, titles: Vec<Title> },
    AddLayer { layer: Layer },
    DeleteLayer { id: u32 },
    /// Replaces the one with the same id.
    SetLayer { layer: Layer },
    /// The second part gets the id `new`.
    SplitLayer { id: u32, offset: i64, new: u32 },
    /// Undoes a split.
    JoinLayer { id: u32 },
    /// Multiple edits applied and undone atomically as one history step (for multi-select delete/paste).
    Batch(Vec<Edit>),
}
impl Edit {
    /// Whether the player can go on as it is: no picture or sound comes from elsewhere in a file.
    pub fn light(&self) -> bool {
        match self {
            Edit::AddTitle { .. } | Edit::DeleteTitle { .. } | Edit::SetTitle { .. } | Edit::SwapTitles { .. } | Edit::SetViews { .. } => true,
            Edit::Batch(all) => all.iter().all(|e| e.light()),
            _ => false,
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Track {
    pub clips: Vec<Clip>,
    /// In order of time, and none over another.
    pub music: Vec<Sound>,
    /// The same.
    /// By lane, then by time, which is also the order to draw them in.
    pub titles: Vec<Title>,
    /// By lane, then by time, too.
    pub layers: Vec<Layer>,
}

impl Track {
    pub fn new() -> Track { Track { clips: Vec::new(), music: Vec::new(), titles: Vec::new(), layers: Vec::new() } }
    pub fn duration(&self) -> i64 {
        let mut t = 0;
        for c in self.clips.iter() { t += c.len; }
        t
    }
    pub fn start(&self, at: usize) -> i64 {
        let mut t = 0;
        for c in self.clips.iter().take(at) { t += c.len; }
        t
    }
    /// The transition into a clip, and how far it reaches to each side of the cut: no further than the middle of a clip.
    pub fn joined(&self, at: usize) -> Option<(Kind, i64)> {
        if at == 0 || at >= self.clips.len() { return None; }
        let j = self.clips[at].join?;
        Some((j.kind, (j.len / 2).min(self.clips[at - 1].len / 2).min(self.clips[at].len / 2)))
    }
    /// The clip that is on at `time`, and how far into it that is.
    pub fn find(&self, time: i64) -> Option<(usize, i64)> {
        if time < 0 { return None; }
        let mut t = 0;
        for (i, c) in self.clips.iter().enumerate() {
            if time < t + c.len { return Some((i, time - t)); }
            t += c.len;
        }
        None
    }
    /// Where a clip dropped at `time` goes: before the first clip whose middle is later.
    pub fn slot(&self, time: i64) -> usize {
        let mut t = 0;
        for (i, c) in self.clips.iter().enumerate() {
            if time < t + c.len / 2 { return i; }
            t += c.len;
        }
        self.clips.len()
    }

    /// A clip by its id, also that of a layer.
    pub fn clip(&self, id: u32) -> Option<&Clip> { self.clips.iter().chain(self.layers.iter().map(|l| &l.clip)).find(|c| c.id == id) }

    pub fn sound(&self, id: u32) -> Option<usize> { self.music.iter().position(|s| s.id == id) }
    pub fn sound_lane(&self, lane: u32) -> Vec<Sound> { self.music.iter().filter(|s| s.lane == lane).copied().collect() }
    pub fn title(&self, id: u32) -> Option<usize> { self.titles.iter().position(|s| s.id == id) }
    pub fn lane(&self, lane: u32) -> Vec<Title> { self.titles.iter().filter(|t| t.lane == lane).cloned().collect() }
    pub fn layer(&self, id: u32) -> Option<usize> { self.layers.iter().position(|l| l.clip.id == id) }
    pub fn layer_lane(&self, lane: u32) -> Vec<Layer> { self.layers.iter().filter(|l| l.lane == lane).cloned().collect() }
    fn put_layer(&mut self, layer: Layer) -> bool {
        if !layer.valid() { return false; }
        let below = self.layers.iter().take_while(|l| l.lane < layer.lane).count();
        match place(&self.layer_lane(layer.lane), &layer) { Some(at) => { self.layers.insert(below + at, layer); true } None => false }
    }
    fn place_title(&self, title: &Title) -> Option<usize> {
        let below = self.titles.iter().take_while(|t| t.lane < title.lane).count();
        Some(below + place(&self.lane(title.lane), title)?)
    }
    fn put(&mut self, sound: Sound) -> bool {
        if !sound.valid() { return false; }
        let below = self.music.iter().take_while(|s| s.lane < sound.lane).count();
        match place(&self.sound_lane(sound.lane), &sound) { Some(at) => { self.music.insert(below + at, sound); true } None => false }
    }

    /// Applies an edit and returns the one that undoes it. An edit that makes no sense changes nothing.
    pub fn apply(&mut self, edit: Edit) -> Option<Edit> {
        let n = self.clips.len();
        match edit {
            Edit::Insert { at, clip } => {
                if at > n || clip.len < MIN_LEN || clip.from < 0 || clip.speed < MIN_SPEED || clip.speed > MAX_SPEED || !clip.view.valid() { return None; }
                self.clips.insert(at, clip);
                Some(Edit::Delete { at })
            }
            Edit::Delete { at } => {
                if at >= n { return None; }
                let clip = self.clips.remove(at);
                Some(Edit::Insert { at, clip })
            }
            Edit::Move { from, to } => {
                if from >= n || to >= n || from == to { return None; }
                let clip = self.clips.remove(from);
                self.clips.insert(to, clip);
                Some(Edit::Move { from: to, to: from })
            }
            Edit::Trim { at, from, len } => {
                if at >= n || from < 0 || len < MIN_LEN { return None; }
                let c = &mut self.clips[at];
                let old = (c.from, c.len);
                if old == (from, len) { return None; }
                (c.from, c.len) = (from, len);
                Some(Edit::Trim { at, from: old.0, len: old.1 })
            }
            Edit::Split { at, offset, id } => {
                if at >= n { return None; }
                let old = self.clips[at].clone();
                if offset < MIN_LEN || old.len - offset < MIN_LEN { return None; }
                self.clips[at].len = offset;
                self.clips[at].view.leave = None;
                let mut second = Clip { id, from: old.at(offset), len: old.len - offset, join: None, ..old };
                second.view.enter = None;
                self.clips.insert(at + 1, second);
                Some(Edit::Join { at })
            }
            Edit::Join { at } => {
                if at + 1 >= n { return None; }
                let (a, b) = (&self.clips[at], &self.clips[at + 1]);
                if a.media != b.media || a.speed != b.speed || a.from + a.span() != b.from { return None; }
                let (offset, id) = (a.len, b.id);
                let rest = self.clips.remove(at + 1);
                self.clips[at].len += rest.len;
                self.clips[at].view.leave = rest.view.leave;
                Some(Edit::Split { at, offset, id })
            }
            Edit::SetMuted { at, muted } => {
                if at >= n || self.clips[at].muted == muted { return None; }
                self.clips[at].muted = muted;
                Some(Edit::SetMuted { at, muted: !muted })
            }
            Edit::SetVolume { at, volume } => {
                if at >= n || volume > MAX_VOLUME || self.clips[at].volume == volume { return None; }
                let old = self.clips[at].volume;
                self.clips[at].volume = volume;
                Some(Edit::SetVolume { at, volume: old })
            }
            Edit::SetSpeed { at, speed, len } => {
                if at >= n || speed < MIN_SPEED || speed > MAX_SPEED || len < MIN_LEN || self.clips[at].speed == speed { return None; }
                let c = &mut self.clips[at];
                let old = (c.speed, c.len);
                (c.speed, c.len) = (speed, len);
                Some(Edit::SetSpeed { at, speed: old.0, len: old.1 })
            }
            Edit::SetViews { views } => {
                if views.is_empty() || views.iter().any(|v| !v.1.valid()) { return None; }
                let mut ids: Vec<u32> = views.iter().map(|v| v.0).collect();
                ids.sort();
                if ids.windows(2).any(|w| w[0] == w[1]) { return None; }
                let mut old = Vec::new();
                for (id, _) in views.iter() { old.push((*id, self.clip(*id)?.view.clone())); }
                if old == views { return None; }
                for (id, v) in views { if let Some(c) = self.clips.iter_mut().chain(self.layers.iter_mut().map(|l| &mut l.clip)).find(|c| c.id == id) { c.view = v; } }
                Some(Edit::SetViews { views: old })
            }
            Edit::SetJoin { at, join } => {
                if at >= n || self.clips[at].join == join { return None; }
                if let Some(j) = join { if !j.valid() { return None; } }
                let old = self.clips[at].join;
                self.clips[at].join = join;
                Some(Edit::SetJoin { at, join: old })
            }
            Edit::SetJoins { joins } => {
                if joins.is_empty() || joins.iter().any(|(at, j)| *at >= n || j.is_some_and(|x| !x.valid())) { return None; }
                let mut old = Vec::new();
                for (at, _) in joins.iter() { old.push((*at, self.clips[*at].join)); }
                if old == joins { return None; }
                for (at, j) in joins { self.clips[at].join = j; }
                Some(Edit::SetJoins { joins: old })
            }
            Edit::AddSound { sound } => {
                if self.sound(sound.id).is_some() || !self.put(sound) { return None; }
                Some(Edit::DeleteSound { id: sound.id })
            }
            Edit::DeleteSound { id } => {
                let at = self.sound(id)?;
                Some(Edit::AddSound { sound: self.music.remove(at) })
            }
            Edit::SetSound { sound } => {
                let at = self.sound(sound.id)?;
                let old = self.music[at];
                if old == sound || old.media != sound.media { return None; }
                self.music.remove(at);
                if !self.put(sound) { self.music.insert(at, old); return None; }
                Some(Edit::SetSound { sound: old })
            }
            Edit::SplitSound { id, offset, new } => {
                let at = self.sound(id)?;
                let old = self.music[at];
                if offset < MIN_LEN || old.len - offset < MIN_LEN || self.sound(new).is_some() { return None; }
                self.music[at].len = offset;
                self.music[at].fade = 0; // it goes on in the second part
                self.music.insert(at + 1, Sound { id: new, start: old.start + offset, from: old.from + offset, len: old.len - offset, rise: 0, ..old });
                Some(Edit::JoinSound { id })
            }
            Edit::JoinSound { id } => {
                let at = self.sound(id)?;
                if at + 1 >= self.music.len() { return None; }
                let (a, b) = (self.music[at], self.music[at + 1]);
                if a.lane != b.lane || a.media != b.media || a.end() != b.start || a.from + a.len != b.from { return None; }
                self.music.remove(at + 1);
                self.music[at].len = a.len + b.len;
                self.music[at].fade = b.fade;
                Some(Edit::SplitSound { id, offset: a.len, new: b.id })
            }
            Edit::AddTitle { title } => {
                if self.title(title.id).is_some() || !title.valid() { return None; }
                let (at, id) = (self.place_title(&title)?, title.id);
                self.titles.insert(at, title);
                Some(Edit::DeleteTitle { id })
            }
            Edit::DeleteTitle { id } => {
                let at = self.title(id)?;
                Some(Edit::AddTitle { title: self.titles.remove(at) })
            }
            Edit::SetTitle { title } => {
                let at = self.title(title.id)?;
                if self.titles[at] == title || !title.valid() { return None; }
                let old = self.titles.remove(at);
                match self.place_title(&title) {
                    Some(to) => { self.titles.insert(to, title); Some(Edit::SetTitle { title: old }) }
                    None => { self.titles.insert(at, old); None }
                }
            }
            Edit::SwapTitles { gone, titles } => {
                if gone.is_empty() && titles.is_empty() || titles.iter().any(|t| !t.valid()) { return None; }
                let ids: Vec<u32> = titles.iter().map(|t| t.id).collect();
                let (old, mut all): (Vec<Title>, Vec<Title>) = self.titles.iter().cloned().partition(|t| gone.contains(&t.id));
                if old.len() != gone.len() { return None; }
                all.extend(titles);
                all.sort_by_key(|t| (t.lane, t.start));
                if all.windows(2).any(|w| w[0].lane == w[1].lane && w[0].end() > w[1].start) { return None; }
                let mut seen: Vec<u32> = all.iter().map(|t| t.id).collect();
                seen.sort();
                if seen.windows(2).any(|w| w[0] == w[1]) { return None; }
                self.titles = all;
                Some(Edit::SwapTitles { gone: ids, titles: old })
            }
            Edit::AddLayer { layer } => {
                let id = layer.clip.id;
                if self.layer(id).is_some() || !self.put_layer(layer) { return None; }
                Some(Edit::DeleteLayer { id })
            }
            Edit::DeleteLayer { id } => {
                let at = self.layer(id)?;
                Some(Edit::AddLayer { layer: self.layers.remove(at) })
            }
            Edit::SetLayer { layer } => {
                let at = self.layer(layer.clip.id)?;
                if self.layers[at] == layer || self.layers[at].clip.media != layer.clip.media { return None; }
                let old = self.layers.remove(at);
                if !self.put_layer(layer) { self.layers.insert(at, old); return None; }
                Some(Edit::SetLayer { layer: old })
            }
            Edit::SplitLayer { id, offset, new } => {
                let at = self.layer(id)?;
                let old = self.layers[at].clone();
                if offset < MIN_LEN || old.clip.len - offset < MIN_LEN || self.layer(new).is_some() { return None; }
                self.layers[at].clip.len = offset;
                self.layers[at].clip.view.leave = None;
                let mut second = Layer { start: old.start + offset, clip: Clip { id: new, from: old.clip.at(offset), len: old.clip.len - offset, ..old.clip }, ..old };
                second.clip.view.enter = None;
                self.layers.insert(at + 1, second);
                Some(Edit::JoinLayer { id })
            }
            Edit::JoinLayer { id } => {
                let at = self.layer(id)?;
                if at + 1 >= self.layers.len() { return None; }
                let (a, b) = (&self.layers[at], &self.layers[at + 1]);
                if a.lane != b.lane || a.clip.media != b.clip.media || a.clip.speed != b.clip.speed || a.end() != b.start || a.clip.from + a.clip.span() != b.clip.from { return None; }
                let (offset, new) = (a.clip.len, b.clip.id);
                let rest = self.layers.remove(at + 1);
                self.layers[at].clip.len += rest.clip.len;
                self.layers[at].clip.view.leave = rest.clip.view.leave;
                Some(Edit::SplitLayer { id, offset, new })
            }
            Edit::Batch(edits) => {
                if edits.is_empty() { return None; }
                let mut back = Vec::with_capacity(edits.len());
                for e in edits {
                    match self.apply(e) {
                        Some(inv) => back.push(inv),
                        None => {
                            for inv in back.into_iter().rev() { let _ = self.apply(inv); }
                            return None;
                        }
                    }
                }
                back.reverse();
                Some(Edit::Batch(back))
            }
        }
    }
}

/// Both lists hold the edits to apply, the next one last.
pub struct History { undo: Vec<Edit>, redo: Vec<Edit> }
impl History {
    pub fn new() -> History { History { undo: Vec::new(), redo: Vec::new() } }
    pub fn run(&mut self, track: &mut Track, edit: Edit) -> bool {
        match track.apply(edit) {
            Some(back) => {
                if self.undo.len() == MAX_UNDO { self.undo.remove(0); }
                self.undo.push(back);
                self.redo.clear();
                true
            }
            None => false,
        }
    }
    pub fn undo(&mut self, track: &mut Track) -> bool {
        match self.undo.pop() {
            Some(e) => { if let Some(back) = track.apply(e) { self.redo.push(back); } true }
            None => false,
        }
    }
    pub fn redo(&mut self, track: &mut Track) -> bool {
        match self.redo.pop() {
            Some(e) => { if let Some(back) = track.apply(e) { self.undo.push(back); } true }
            None => false,
        }
    }
    /// The edit that the next undo, or redo, applies.
    pub fn next(&self, back: bool) -> Option<&Edit> { if back { self.undo.last() } else { self.redo.last() } }
    pub fn can_undo(&self) -> bool { !self.undo.is_empty() }
    pub fn can_redo(&self) -> bool { !self.redo.is_empty() }
}

pub fn to_grid(t: i64) -> i64 { (t + GRID / 2).div_euclid(GRID) * GRID }
/// To and from the platform's unit of 100 ns, to the nearest.
pub fn to_100ns(t: i64) -> i64 { mul_div(t, 10_000_000, TICKS) }
pub fn from_100ns(t: i64) -> i64 { mul_div(t, TICKS, 10_000_000) }
pub fn to_samples(t: i64) -> i64 { (t + 7_350).div_euclid(14_700) }
fn mul_div(t: i64, a: i64, b: i64) -> i64 {
    let whole = t.div_euclid(b);
    let part = t.rem_euclid(b);
    whole * a + (part * (a / 100) + b / 200) / (b / 100)
}
