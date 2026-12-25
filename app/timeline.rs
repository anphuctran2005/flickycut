//! The edited sequence: clips that follow one another with no gaps, and edits that can be undone.
//! Pure: no files, no clock, no platform.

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
pub const LAYERS: u32 = 2;
/// Titles and pictures are placed in units of a 10,000th of the frame, and pictures cropped in as many of themselves.
pub const WHOLE: i32 = 10_000;
/// A picture is a file that stands still for a day. A clip of it begins in the middle, so that both its ends can be pulled.
pub const STILL: i64 = TICKS * 86_400;
/// How long a picture is on when it is put in.
pub const STILL_LEN: i64 = TICKS * 3;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Dissolve, Black }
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

#[derive(Clone, Copy, PartialEq, Debug)]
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
    pub look: Look,
    pub pose: Pose,
}
impl Clip {
    /// How much of the media it shows.
    pub fn span(&self) -> i64 { span(self.len, self.speed) }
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
    /// The length of the end that fades out, or 0.
    pub fade: i64,
}
impl Sound {
    pub fn end(&self) -> i64 { self.start + self.len }
    fn valid(&self) -> bool {
        self.start >= 0 && self.from >= 0 && self.len >= MIN_LEN && self.volume <= MAX_VOLUME && self.fade >= 0 && self.fade <= FADE * 30
    }
}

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
}
impl Title {
    pub fn end(&self) -> i64 { self.start + self.len }
    fn valid(&self) -> bool {
        self.start >= 0 && self.len >= MIN_LEN && !self.text.is_empty() && self.text.len() <= MAX_TITLE
            && self.size >= MIN_SIZE && self.size <= MAX_SIZE && self.color <= 0xFF_FFFF
            && self.x >= 0 && self.x <= WHOLE && self.y >= 0 && self.y <= WHOLE && self.lane < LANES
    }
}

/// A clip that lies over the main ones. Like music and titles it stays at its time when they change. It has no transition.
#[derive(Clone, Copy, PartialEq, Debug)]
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
            && c.join.is_none() && c.pose.valid() && c.look.iter().all(|x| *x >= -100 && *x <= 100)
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
    /// For as many clips as there are looks, from `at` on.
    SetLooks { at: usize, looks: Vec<Look> },
    /// The same with how their pictures lie.
    SetPoses { at: usize, poses: Vec<Pose> },
    SetJoin { at: usize, join: Option<Join> },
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
    /// Only how it looks.
    SetView { id: u32, look: Look, pose: Pose },
    /// The second part gets the id `new`.
    SplitLayer { id: u32, offset: i64, new: u32 },
    /// Undoes a split.
    JoinLayer { id: u32 },
}
impl Edit {
    /// Whether the player can go on as it is: no picture or sound comes from elsewhere in a file.
    pub fn light(&self) -> bool {
        match self { Edit::AddTitle { .. } | Edit::DeleteTitle { .. } | Edit::SetTitle { .. } | Edit::SwapTitles { .. } | Edit::SetLooks { .. } | Edit::SetPoses { .. } | Edit::SetView { .. } => true, _ => false }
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

    pub fn sound(&self, id: u32) -> Option<usize> { self.music.iter().position(|s| s.id == id) }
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
        match place(&self.music, &sound) { Some(at) => { self.music.insert(at, sound); true } None => false }
    }

    /// Applies an edit and returns the one that undoes it. An edit that makes no sense changes nothing.
    pub fn apply(&mut self, edit: Edit) -> Option<Edit> {
        let n = self.clips.len();
        match edit {
            Edit::Insert { at, clip } => {
                if at > n || clip.len < MIN_LEN || clip.from < 0 || clip.speed < MIN_SPEED || clip.speed > MAX_SPEED { return None; }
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
                let old = self.clips[at];
                if old.from == from && old.len == len { return None; }
                self.clips[at].from = from;
                self.clips[at].len = len;
                Some(Edit::Trim { at, from: old.from, len: old.len })
            }
            Edit::Split { at, offset, id } => {
                if at >= n { return None; }
                let old = self.clips[at];
                if offset < MIN_LEN || old.len - offset < MIN_LEN { return None; }
                self.clips[at].len = offset;
                self.clips.insert(at + 1, Clip { id, from: old.from + span(offset, old.speed), len: old.len - offset, join: None, ..old });
                Some(Edit::Join { at })
            }
            Edit::Join { at } => {
                if at + 1 >= n { return None; }
                let (a, b) = (self.clips[at], self.clips[at + 1]);
                if a.media != b.media || a.speed != b.speed || a.from + a.span() != b.from { return None; }
                self.clips.remove(at + 1);
                self.clips[at].len = a.len + b.len;
                Some(Edit::Split { at, offset: a.len, id: b.id })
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
                let old = self.clips[at];
                self.clips[at].speed = speed;
                self.clips[at].len = len;
                Some(Edit::SetSpeed { at, speed: old.speed, len: old.len })
            }
            Edit::SetLooks { at, looks } => {
                if looks.is_empty() || at > n || looks.len() > n - at || looks.iter().any(|l| l.iter().any(|x| *x < -100 || *x > 100)) { return None; }
                let old: Vec<Look> = self.clips[at..at + looks.len()].iter().map(|c| c.look).collect();
                if old == looks { return None; }
                for (i, l) in looks.iter().enumerate() { self.clips[at + i].look = *l; }
                Some(Edit::SetLooks { at, looks: old })
            }
            Edit::SetPoses { at, poses } => {
                if poses.is_empty() || at > n || poses.len() > n - at || poses.iter().any(|p| !p.valid()) { return None; }
                let old: Vec<Pose> = self.clips[at..at + poses.len()].iter().map(|c| c.pose).collect();
                if old == poses { return None; }
                for (i, p) in poses.iter().enumerate() { self.clips[at + i].pose = *p; }
                Some(Edit::SetPoses { at, poses: old })
            }
            Edit::SetJoin { at, join } => {
                if at >= n || self.clips[at].join == join { return None; }
                if let Some(j) = join { if !j.valid() { return None; } }
                let old = self.clips[at].join;
                self.clips[at].join = join;
                Some(Edit::SetJoin { at, join: old })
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
                self.music.insert(at + 1, Sound { id: new, start: old.start + offset, from: old.from + offset, len: old.len - offset, ..old });
                Some(Edit::JoinSound { id })
            }
            Edit::JoinSound { id } => {
                let at = self.sound(id)?;
                if at + 1 >= self.music.len() { return None; }
                let (a, b) = (self.music[at], self.music[at + 1]);
                if a.media != b.media || a.end() != b.start || a.from + a.len != b.from { return None; }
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
                if self.layer(layer.clip.id).is_some() || !self.put_layer(layer) { return None; }
                Some(Edit::DeleteLayer { id: layer.clip.id })
            }
            Edit::DeleteLayer { id } => {
                let at = self.layer(id)?;
                Some(Edit::AddLayer { layer: self.layers.remove(at) })
            }
            Edit::SetLayer { layer } => {
                let at = self.layer(layer.clip.id)?;
                let old = self.layers[at];
                if old == layer || old.clip.media != layer.clip.media { return None; }
                self.layers.remove(at);
                if !self.put_layer(layer) { self.layers.insert(at, old); return None; }
                Some(Edit::SetLayer { layer: old })
            }
            Edit::SetView { id, look, pose } => {
                let at = self.layer(id)?;
                let old = self.layers[at];
                let new = Layer { clip: Clip { look, pose, ..old.clip }, ..old };
                if new == old || !new.valid() { return None; }
                self.layers[at] = new;
                Some(Edit::SetView { id, look: old.clip.look, pose: old.clip.pose })
            }
            Edit::SplitLayer { id, offset, new } => {
                let at = self.layer(id)?;
                let old = self.layers[at];
                if offset < MIN_LEN || old.clip.len - offset < MIN_LEN || self.layer(new).is_some() { return None; }
                self.layers[at].clip.len = offset;
                self.layers.insert(at + 1, Layer { start: old.start + offset, clip: Clip { id: new, from: old.clip.from + span(offset, old.clip.speed), len: old.clip.len - offset, ..old.clip }, ..old });
                Some(Edit::JoinLayer { id })
            }
            Edit::JoinLayer { id } => {
                let at = self.layer(id)?;
                if at + 1 >= self.layers.len() { return None; }
                let (a, b) = (self.layers[at], self.layers[at + 1]);
                if a.lane != b.lane || a.clip.media != b.clip.media || a.clip.speed != b.clip.speed || a.end() != b.start || a.clip.from + a.clip.span() != b.clip.from { return None; }
                self.layers.remove(at + 1);
                self.layers[at].clip.len = a.clip.len + b.clip.len;
                Some(Edit::SplitLayer { id, offset: a.clip.len, new: b.clip.id })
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
