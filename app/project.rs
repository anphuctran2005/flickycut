//! A project: the files that were added, the track and its history. Reads and writes the text of a `.flicky` file.

use crate::json;
use crate::json::Json;
use crate::lang::tr;
use crate::motion::{Anim, AnimKind, Ease, Effect, FxKind, Key, View};
use crate::timeline::{gap, lasting, to_grid, Clip, Edit, History, Join, Kind, Layer, Look, Pose, Sound, Title, Track, DEFAULT_STROKE, LANES, LAYERS, MAX_SPEED, MAX_VOLUME, MIN_LEN, MIN_SPEED, PLAIN, SOUNDS, STILL, STILL_LEN, STROKE_AUTO, TICKS, WHOLE};
use crate::words::{Line, Word};

/// A year. Longer times are refused in a file, which keeps every sum of them far from overflow.
const LONGEST: i64 = 22_251_801_600_000_000;

#[derive(Clone, PartialEq, Debug)]
pub struct Media {
    pub id: u32,
    pub path: String,
    /// In ticks.
    pub duration: i64,
    /// 0 for a file with sound only.
    pub w: u32,
    pub h: u32,
    pub audio: bool,
    /// A picture, which has no time of its own: see `STILL`.
    pub still: bool,
    /// Not saved: whether the file could not be found.
    pub missing: bool,
}
impl Media {
    pub fn name(&self) -> &str {
        match self.path.rfind(|c: char| c == '\\' || c == '/') { Some(i) => &self.path[i + 1..], None => &self.path }
    }
}

/// Supported export resolutions.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Resolution { Sd720, Hd1080, Uhd4k }

/// Supported output frame aspect ratios.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Aspect { Wide, Tall, Square, Portrait }
impl Aspect {
    pub const ALL: [Aspect; 4] = [Self::Wide, Self::Tall, Self::Square, Self::Portrait];
    pub fn id(self) -> &'static str { match self { Self::Wide => "16:9", Self::Tall => "9:16", Self::Square => "1:1", Self::Portrait => "4:5" } }
    pub fn from_id(s: &str) -> Option<Aspect> { Self::ALL.into_iter().find(|a| a.id() == s) }
    pub fn ratio(self) -> (f32, f32) { match self { Self::Wide => (16.0, 9.0), Self::Tall => (9.0, 16.0), Self::Square => (1.0, 1.0), Self::Portrait => (4.0, 5.0) } }
    pub fn size_for(self, res: Resolution) -> (u32, u32) {
        match (self, res) {
            (Self::Wide, Resolution::Sd720) => (1280, 720),
            (Self::Wide, Resolution::Hd1080) => (1920, 1080),
            (Self::Wide, Resolution::Uhd4k) => (3840, 2160),
            (Self::Tall, Resolution::Sd720) => (720, 1280),
            (Self::Tall, Resolution::Hd1080) => (1080, 1920),
            (Self::Tall, Resolution::Uhd4k) => (2160, 3840),
            (Self::Square, Resolution::Sd720) => (720, 720),
            (Self::Square, Resolution::Hd1080) => (1080, 1080),
            (Self::Square, Resolution::Uhd4k) => (2160, 2160),
            (Self::Portrait, Resolution::Sd720) => (720, 900),
            (Self::Portrait, Resolution::Hd1080) => (1080, 1350),
            (Self::Portrait, Resolution::Uhd4k) => (2160, 2700),
        }
    }
    pub fn size(self, hd: bool) -> (u32, u32) {
        self.size_for(if hd { Resolution::Hd1080 } else { Resolution::Sd720 })
    }
    pub fn next(self) -> Aspect { match self { Self::Wide => Self::Tall, Self::Tall => Self::Square, Self::Square => Self::Portrait, Self::Portrait => Self::Wide } }
}

pub struct Project {
    pub media: Vec<Media>,
    pub track: Track,
    pub history: History,
    next_id: u32,
    /// Goes up with every change, so that others can tell that there was one.
    pub revision: u64,
    /// Goes up with those changes that the player has to know of.
    pub played: u64,
    /// Frame aspect ratio. `None`: automatic from the first clip (16:9 or 9:16).
    pub frame: Option<Aspect>,
    /// As a file was read: the ids of media, and where they are from its folder.
    pub beside: Vec<(u32, String)>,
}

impl Project {
    pub fn new() -> Project {
        Project { media: Vec::new(), track: Track::new(), history: History::new(), next_id: 1, revision: 0, played: 0, frame: None, beside: Vec::new() }
    }
    pub fn id(&mut self) -> u32 { self.next_id += 1; self.next_id - 1 }
    pub fn find(&self, id: u32) -> Option<&Media> { self.media.iter().find(|m| m.id == id) }

    /// Adds a file, or finds it if it is there already.
    pub fn add_media(&mut self, path: &str, duration: i64, w: u32, h: u32, audio: bool) -> u32 { self.add(path, duration, w, h, audio, false) }
    pub fn add_picture(&mut self, path: &str, w: u32, h: u32) -> u32 { self.add(path, STILL, w, h, false, true) }
    fn add(&mut self, path: &str, duration: i64, w: u32, h: u32, audio: bool, still: bool) -> u32 {
        for m in self.media.iter() { if m.path.as_str() == path { return m.id; } }
        let id = self.id();
        self.media.push(Media { id, path: String::from(path), duration, w, h, audio, still, missing: false });
        self.revision += 1;
        id
    }
    /// Runs an edit that stays inside its media.
    pub fn run(&mut self, edit: Edit) -> bool {
        if !self.fits(&edit) { return false; }
        let titles = edit.light();
        let done = self.history.run(&mut self.track, edit);
        self.changed(done, titles)
    }
    fn changed(&mut self, done: bool, titles: bool) -> bool {
        if done { self.revision += 1; if !titles { self.played += 1; } }
        done
    }
    pub fn aspect(&self) -> Aspect {
        match (self.frame, self.track.clips.first()) {
            (Some(a), _) => a,
            (_, Some(c)) => match self.find(c.media) { Some(m) if m.h > m.w => Aspect::Tall, _ => Aspect::Wide },
            _ => Aspect::Wide,
        }
    }
    pub fn set_aspect(&mut self, a: Aspect) { if self.frame != Some(a) { self.frame = Some(a); self.revision += 1; } }
    pub fn tall(&self) -> bool { matches!(self.aspect(), Aspect::Tall | Aspect::Portrait) }
    fn fits(&self, edit: &Edit) -> bool {
        match edit {
            Edit::Insert { clip, .. } => self.shown(clip),
            Edit::AddLayer { layer } | Edit::SetLayer { layer } => layer.start <= LONGEST && self.shown(&layer.clip),
            Edit::AddSound { sound } | Edit::SetSound { sound } => self.heard(sound.media) && self.inside(sound.media, sound.from, sound.len),
            Edit::Trim { at, from, len } => *at < self.track.clips.len() && self.shown(&Clip { from: *from, len: *len, ..self.track.clips[*at].clone() }),
            Edit::SetSpeed { at, speed, len } => *at < self.track.clips.len() && self.shown(&Clip { speed: *speed, len: *len, ..self.track.clips[*at].clone() }),
            Edit::Batch(all) => !all.is_empty() && all.iter().all(|e| self.fits(e)),
            _ => true,
        }
    }
    /// Whether there is that much of its file to see. The length is checked first, which keeps the rest from overflow.
    fn shown(&self, c: &Clip) -> bool {
        if c.len < MIN_LEN || c.len > LONGEST || c.speed < MIN_SPEED || c.speed > MAX_SPEED || c.from < 0 { return false; }
        match self.find(c.media) { Some(m) => m.w > 0 && (!m.still || c.speed == 100) && c.span() <= m.duration && c.from <= m.duration - c.span(), None => false }
    }
    fn heard(&self, media: u32) -> bool { match self.find(media) { Some(m) => m.audio, None => false } }
    fn inside(&self, media: u32, from: i64, len: i64) -> bool {
        match self.find(media) { Some(m) => from >= 0 && len >= MIN_LEN && len <= m.duration && from <= m.duration - len, None => false }
    }
    /// The whole of a file, or some seconds of a picture, put in at `at`.
    pub fn insert_media(&mut self, id: u32, at: usize) -> bool {
        match self.whole(id) { Some(clip) => self.run(Edit::Insert { at, clip }), None => false }
    }
    fn whole(&mut self, media: u32) -> Option<Clip> {
        let m = self.find(media)?;
        let (from, len) = if m.still { ((STILL - STILL_LEN) / 2, STILL_LEN) } else { (0, m.duration) };
        Some(Clip { id: self.id(), media, from, len, muted: false, volume: 100, speed: 100, join: None, view: View::PLAIN })
    }
    /// As much of a file as there is room for over the clips, half as large as the frame. It goes on `lane` if that is free at
    /// `time` for a second or to the end, or else on another one that is; if none is, after what is on then.
    pub fn insert_layer(&mut self, media: u32, time: i64, lane: u32) -> Option<u32> {
        let last = self.track.duration();
        let clip = self.whole(media)?;
        let mut to = (lane, gap(&self.track.layer_lane(lane), time, last));
        for l in (0..LAYERS).rev().filter(|l| *l != lane).chain([lane]) {
            let (start, end) = gap(&self.track.layer_lane(l), time, last);
            if start == time && end - start >= TICKS.min(last - time) { to = (l, (start, end)); }
        }
        let (lane, (start, end)) = to;
        let clip = Clip { len: clip.len.min(end - start), view: View { pose: Pose { scale: 50, ..Pose::PLAIN }, ..View::PLAIN }, ..clip };
        let id = clip.id;
        if self.run(Edit::AddLayer { layer: Layer { start, lane, clip } }) { Some(id) } else { None }
    }
    pub fn split_layer(&mut self, id: u32, time: i64) -> Option<u32> {
        let offset = time - self.track.layers[self.track.layer(id)?].start;
        let new = self.id();
        if self.run(Edit::SplitLayer { id, offset, new }) { Some(new) } else { None }
    }
    /// Places audio on the first free lane at `time` (0..SOUNDS), or after what is on lane 0.
    pub fn insert_music(&mut self, media: u32, time: i64) -> Option<u32> {
        let duration = self.find(media)?.duration;
        let last = self.track.duration();
        let mut to = (0u32, gap(&self.track.sound_lane(0), time, last));
        for lane in (0..SOUNDS as u32).rev() {
            let (s, e) = gap(&self.track.sound_lane(lane), time, last);
            if s == time && e - s >= TICKS.min(last - time) { to = (lane, (s, e)); }
        }
        let (lane, (start, end)) = to;
        let len = if duration < end - start { duration } else { end - start };
        let id = self.id();
        if self.run(Edit::AddSound { sound: Sound { id, media, start, from: 0, len, muted: false, volume: 100, rise: 0, fade: 0, lane, beats: false } }) { Some(id) } else { None }
    }
    /// A title of 3 s, or as long as there is room for, on the first lane that is free at `time` for a second or to the
    /// end; if none is, after what is on then.
    pub fn insert_title(&mut self, text: &str, time: i64) -> Option<u32> {
        let last = self.track.duration();
        let mut to = (0, gap(&self.track.lane(0), time, last));
        for lane in (0..LANES).rev() {
            let (start, end) = gap(&self.track.lane(lane), time, last);
            if start == time && end - start >= TICKS.min(last - time) { to = (lane, (start, end)); }
        }
        let (lane, (start, end)) = to;
        let len = if end - start < TICKS * 3 { end - start } else { TICKS * 3 };
        let id = self.id();
        let title = Title::plain(id, start, len, String::from(text), 90, 0xFF_FFFF, WHOLE / 2, WHOLE * 8 / 10, lane, false);
        if self.run(Edit::AddTitle { title }) { Some(id) } else { None }
    }
    /// Captions near the bottom, as one step, each on the first lane that is free then. Returns how many there was room for.
    /// With `replace` they take the place of the captions that are there, if there are any new ones at all.
    pub fn insert_captions(&mut self, lines: &Vec<Line>, replace: bool) -> usize {
        let (tall, last) = (self.tall(), self.track.duration());
        let (gone, stay): (Vec<Title>, Vec<Title>) = self.track.titles.iter().cloned().partition(|t| replace && t.caption);
        let mut titles: Vec<Title> = Vec::new();
        for l in lines.iter() {
            let (start, end) = (to_grid(l.start), to_grid(l.end).min(last));
            if end - start < MIN_LEN { continue; }
            let free = (0..LANES).find(|lane| !stay.iter().any(|t| t.lane == *lane && t.start < end && t.end() > start));
            if let Some(lane) = free {
                let y = WHOLE * if tall { 78 } else { 88 } / 100;
                let mut t = Title::plain(self.id(), start, end - start, l.text.clone(), 60, 0xFF_FFFF, WHOLE / 2, y, lane, true);
                t.words = l.words.iter().map(|w| Word { start: (to_grid(w.start) - start).max(0), end: (to_grid(w.end) - start).max(0), text: w.text.clone() }).collect();
                if !t.words.is_empty() { t.highlight = Some(0xFF_D60A); }
                titles.push(t);
            }
        }
        let n = titles.len();
        if n > 0 && self.run(Edit::SwapTitles { gone: gone.iter().map(|t| t.id).collect(), titles }) { n } else { 0 }
    }
    pub fn captions(&self) -> usize { self.track.titles.iter().filter(|t| t.caption).count() }
    pub fn split_sound(&mut self, id: u32, time: i64) -> Option<u32> {
        let offset = time - self.track.music[self.track.sound(id)?].start;
        let new = self.id();
        if self.run(Edit::SplitSound { id, offset, new }) { Some(new) } else { None }
    }
    pub fn split(&mut self, time: i64) -> bool {
        match self.track.find(time) {
            Some((at, offset)) => { let id = self.id(); self.run(Edit::Split { at, offset, id }) }
            None => false,
        }
    }
    /// Shows the same part of the file, faster or slower.
    pub fn set_speed(&mut self, at: usize, speed: u32) -> bool {
        if at >= self.track.clips.len() || speed < MIN_SPEED || speed > MAX_SPEED { return false; }
        let len = lasting(self.track.clips[at].span(), speed);
        self.run(Edit::SetSpeed { at, speed, len })
    }
    /// The same for a layer, unless it would then reach into the next one.
    pub fn set_layer_speed(&mut self, id: u32, speed: u32) -> bool {
        let l = match self.track.layer(id) { Some(at) => self.track.layers[at].clone(), None => return false };
        if speed < MIN_SPEED || speed > MAX_SPEED { return false; }
        self.run(Edit::SetLayer { layer: Layer { clip: Clip { speed, len: lasting(l.clip.span(), speed), ..l.clip }, start: l.start, lane: l.lane } })
    }
    pub fn undo(&mut self) -> bool {
        let titles = match self.history.next(true) { Some(e) => e.light(), None => false };
        let done = self.history.undo(&mut self.track);
        self.changed(done, titles)
    }
    pub fn redo(&mut self) -> bool {
        let titles = match self.history.next(false) { Some(e) => e.light(), None => false };
        let done = self.history.redo(&mut self.track);
        self.changed(done, titles)
    }

    /// `folder` is where the file will be, with a `\\` at its end, or empty.
    pub fn write(&self, folder: &str) -> String {
        let mut s = format!("{{\n  \"version\": 17,\n  \"frame\": \"{}\",\n  \"media\": [", match self.frame { None => "auto", Some(a) => a.id() });
        for (i, m) in self.media.iter().enumerate() {
            s.push_str(if i == 0 { "\n    " } else { ",\n    " });
            s.push_str(&format!("{{\"id\": {}, \"path\": ", m.id));
            json::quote(&m.path, &mut s);
            if let Some(r) = relative(folder, &m.path) { s.push_str(", \"relative\": "); json::quote(&r, &mut s); }
            s.push_str(&format!(", \"duration\": {}, \"width\": {}, \"height\": {}, \"audio\": {}{}}}", m.duration, m.w, m.h, m.audio, if m.still { ", \"still\": true" } else { "" }));
        }
        s.push_str("\n  ],\n  \"clips\": [");
        for (i, c) in self.track.clips.iter().enumerate() {
            s.push_str(if i == 0 { "\n    {" } else { ",\n    {" });
            write_clip(c, &mut s);
        }
        s.push_str("\n  ],\n  \"layers\": [");
        for (i, l) in self.track.layers.iter().enumerate() {
            s.push_str(if i == 0 { "\n    {" } else { ",\n    {" });
            s.push_str(&format!("\"start\": {}, \"lane\": {}, ", l.start, l.lane));
            write_clip(&l.clip, &mut s);
        }
        s.push_str("\n  ],\n  \"music\": [");
        for (i, c) in self.track.music.iter().enumerate() {
            s.push_str(if i == 0 { "\n    " } else { ",\n    " });
            s.push_str(&format!("{{\"id\": {}, \"media\": {}, \"start\": {}, \"from\": {}, \"length\": {}, \"muted\": {}, \"volume\": {}, \"fade\": {}",
                c.id, c.media, c.start, c.from, c.len, c.muted, c.volume, c.fade));
            if c.rise > 0 { s.push_str(&format!(", \"rise\": {}", c.rise)); }
            if c.lane > 0 { s.push_str(&format!(", \"lane\": {}", c.lane)); }
            if c.beats { s.push_str(", \"beats\": true"); }
            s.push('}');
        }
        s.push_str("\n  ],\n  \"titles\": [");
        for (i, c) in self.track.titles.iter().enumerate() {
            s.push_str(if i == 0 { "\n    " } else { ",\n    " });
            s.push_str(&format!("{{\"id\": {}, \"start\": {}, \"length\": {}, \"text\": ", c.id, c.start, c.len));
            json::quote(&c.text, &mut s);
            s.push_str(&format!(", \"size\": {}, \"color\": {}, \"x\": {}, \"y\": {}, \"lane\": {}", c.size, c.color, c.x, c.y, c.lane));
            if c.caption { s.push_str(", \"caption\": true"); }
            if !c.font.is_empty() { s.push_str(", \"font\": "); json::quote(&c.font, &mut s); }
            if !c.bold { s.push_str(", \"bold\": false"); }
            if c.italic { s.push_str(", \"italic\": true"); }
            if c.align != 0 { s.push_str(&format!(", \"align\": {}", c.align)); }
            if c.stroke_color != STROKE_AUTO { s.push_str(&format!(", \"stroke_color\": {}", c.stroke_color)); }
            if c.stroke_width != DEFAULT_STROKE { s.push_str(&format!(", \"stroke_width\": {}", c.stroke_width)); }
            if c.shadow != 0 { s.push_str(&format!(", \"shadow\": {}", c.shadow)); }
            if c.bg_color != 0 { s.push_str(&format!(", \"bg_color\": {}", c.bg_color)); }
            if c.bg_alpha != 0 { s.push_str(&format!(", \"bg_alpha\": {}", c.bg_alpha)); }
            if let Some(a) = c.enter { s.push_str(&format!(", \"enter\": {{\"kind\": \"{}\", \"length\": {}}}", a.kind.id(), a.len)); }
            if let Some(a) = c.leave { s.push_str(&format!(", \"leave\": {{\"kind\": \"{}\", \"length\": {}}}", a.kind.id(), a.len)); }
            if let Some(a) = c.loop_ { s.push_str(&format!(", \"loop\": {{\"kind\": \"{}\", \"length\": {}}}", a.kind.id(), a.len)); }
            if let Some(h) = c.highlight { s.push_str(&format!(", \"highlight\": {}", h)); }
            if !c.words.is_empty() {
                s.push_str(", \"words\": [");
                for (wi, w) in c.words.iter().enumerate() {
                    if wi > 0 { s.push_str(", "); }
                    s.push_str(&format!("{{\"s\": {}, \"e\": {}, \"t\": ", w.start, w.end));
                    json::quote(&w.text, &mut s);
                    s.push('}');
                }
                s.push(']');
            }
            s.push('}');
        }
        s.push_str("\n  ]\n}\n");
        s
    }

    /// Everything in the file is checked, since anything may have written it.
    pub fn read(text: &str) -> Result<Project, &'static str> {
        let root = match json::parse(text) { Some(j) => j, None => return Err(tr("File project bị hỏng", "The project file is damaged")) };
        match root.get("version").int() {
            Some(1..=17) => {}
            Some(_) => return Err(tr("File project thuộc phiên bản mới hơn của FlickyCut", "The project file is from a newer version of FlickyCut")),
            None => return Err(tr("Đây không phải file project của FlickyCut", "This is not a FlickyCut project file")),
        }
        match Project::build(&root) { Some(p) => Ok(p), None => Err(tr("File project có dữ liệu không hợp lệ", "The project file has data that is not valid")) }
    }
    fn build(root: &Json) -> Option<Project> {
        let mut p = Project::new();
        let mut top = 0u32;
        for m in root.get("media").list()?.iter() {
            let id = small(m.get("id"))?;
            let duration = m.get("duration").int()?;
            if p.find(id).is_some() || duration < MIN_LEN || duration > LONGEST { return None; }
            p.media.push(Media {
                id, path: String::from(m.get("path").text()?), duration,
                w: small(m.get("width"))?, h: small(m.get("height"))?, audio: m.get("audio").flag()?, still: m.get("still").flag().unwrap_or(false), missing: false,
            });
            if let Some(r) = m.get("relative").text() { p.beside.push((id, String::from(r))); }
            if id > top { top = id; }
        }
        let version = root.get("version").int()?;
        let clips = root.get("clips").list()?;
        if clips.len() > 10_000 { return None; }
        for c in clips.iter() {
            let clip = read_clip(c, version)?;
            if !p.shown(&clip) || !clip.view.valid() { return None; }
            if clip.id > top { top = clip.id; }
            p.track.clips.push(clip);
        }
        // i64 holds 400 years of ticks, so only a file made to do so can overflow the total.
        let mut total = 0i64;
        for c in p.track.clips.iter() { total = total.checked_add(c.len)?; }
        if version >= 9 {
            let layers = root.get("layers").list()?;
            if layers.len() > 10_000 { return None; }
            for c in layers.iter() {
                let layer = Layer { start: c.get("start").int()?, lane: small(c.get("lane"))?, clip: read_clip(c, version)? };
                let id = layer.clip.id;
                let edit = Edit::AddLayer { layer };
                if !p.fits(&edit) || p.track.clips.iter().any(|c| c.id == id) { return None; }
                p.track.apply(edit)?;
                if id > top { top = id; }
            }
        }
        if version >= 2 {
            let music = root.get("music").list()?;
            if music.len() > 10_000 { return None; }
            for c in music.iter() {
                let sound = Sound {
                    id: small(c.get("id"))?, media: small(c.get("media"))?, start: c.get("start").int()?,
                    from: c.get("from").int()?, len: c.get("length").int()?, muted: c.get("muted").flag()?, volume: volume(c.get("volume"))?,
                    fade: if version >= 3 { c.get("fade").int()? } else { 0 },
                    rise: c.get("rise").int().unwrap_or(0),
                    lane: c.get("lane").int().map(|v| v as u32).unwrap_or(0),
                    beats: c.get("beats").flag().unwrap_or(false),
                };
                if sound.start > LONGEST || !p.fits(&Edit::AddSound { sound }) { return None; }
                p.track.apply(Edit::AddSound { sound })?;
                if sound.id > top { top = sound.id; }
            }
        }
        if version >= 3 {
            p.frame = match root.get("frame").text()? { "auto" => None, s => Some(Aspect::from_id(s)?) };
            let titles = root.get("titles").list()?;
            if titles.len() > 10_000 { return None; }
            for c in titles.iter() {
                let mut title = Title::plain(
                    small(c.get("id"))?, c.get("start").int()?, c.get("length").int()?, String::from(c.get("text").text()?),
                    small(c.get("size"))?, small(c.get("color"))?, small(c.get("x"))? as i32, small(c.get("y"))? as i32,
                    if version >= 7 { small(c.get("lane"))? } else { 0 },
                    c.get("caption").flag().unwrap_or(false),
                );
                if let Some(f) = c.get("font").text() { title.font = String::from(f); }
                if let Some(b) = c.get("bold").flag() { title.bold = b; }
                if let Some(it) = c.get("italic").flag() { title.italic = it; }
                if let Some(al) = c.get("align").int() { if (0..=2).contains(&al) { title.align = al as u8; } else { return None; } }
                if let Some(sc) = c.get("stroke_color").int() { if sc >= 0 && sc <= 0xFF_FFFF { title.stroke_color = sc as u32; } else { return None; } }
                if let Some(sw) = c.get("stroke_width").int() { if (0..=100).contains(&sw) { title.stroke_width = sw as u8; } else { return None; } }
                if let Some(sh) = c.get("shadow").int() { if (0..=100).contains(&sh) { title.shadow = sh as u8; } else { return None; } }
                if let Some(bc) = c.get("bg_color").int() { if bc >= 0 && bc <= 0xFF_FFFF { title.bg_color = bc as u32; } else { return None; } }
                if let Some(ba) = c.get("bg_alpha").int() { if (0..=100).contains(&ba) { title.bg_alpha = ba as u8; } else { return None; } }
                for (key, dst) in [("enter", &mut title.enter), ("leave", &mut title.leave), ("loop", &mut title.loop_)] {
                    let j = c.get(key);
                    if !matches!(j, Json::Null) {
                        let kind = AnimKind::from_id(j.get("kind").text()?)?;
                        let len = j.get("length").int()?;
                        *dst = Some(Anim { kind, len });
                    }
                }
                if let Some(h) = c.get("highlight").int() { if h >= 0 && h <= 0xFF_FFFF { title.highlight = Some(h as u32); } else { return None; } }
                let jw = c.get("words");
                if let Some(list) = jw.list() {
                    if list.len() > 200 { return None; }
                    for w in list.iter() {
                        title.words.push(Word { start: w.get("s").int()?, end: w.get("e").int()?, text: String::from(w.get("t").text()?) });
                    }
                } else if !matches!(jw, Json::Null) { return None; }
                if title.start > LONGEST || title.len > LONGEST { return None; }
                if title.id > top { top = title.id; }
                p.track.apply(Edit::AddTitle { title })?;
            }
        }
        p.next_id = top + 1;
        Some(p)
    }
}
/// All but the brace before it.
fn write_clip(c: &Clip, s: &mut String) {
    s.push_str(&format!("\"id\": {}, \"media\": {}, \"from\": {}, \"length\": {}, \"muted\": {}, \"volume\": {}, \"speed\": {}", c.id, c.media, c.from, c.len, c.muted, c.volume, c.speed));
    if let Some(j) = c.join { s.push_str(&format!(", \"join\": \"{}\", \"join_length\": {}", j.kind.id(), j.len)); }
    let View { look, pose: p, keys, enter, leave, loop_, blur, effects } = &c.view;
    if *look != PLAIN { s.push_str(&format!(", \"look\": [{}, {}, {}, {}]", look[0], look[1], look[2], look[3])); }
    if *p != Pose::PLAIN {
        s.push_str(&format!(", \"pose\": {{\"x\": {}, \"y\": {}, \"scale\": {}, \"angle\": {}, \"opacity\": {}, \"crop\": [{}, {}, {}, {}], \"flip\": [{}, {}]}}",
            p.x, p.y, p.scale, p.angle, p.opacity, p.crop[0], p.crop[1], p.crop[2], p.crop[3], p.flip[0], p.flip[1]));
    }
    for (i, k) in keys.iter().enumerate() {
        s.push_str(&format!("{}{{\"of\": \"{}\", \"at\": {}, \"value\": {}", if i == 0 { ", \"keys\": [" } else { ", " }, NAMES[k.prop], k.at, k.value));
        match k.ease {
            Ease::STRAIGHT => {}
            Ease::Curve(c) => s.push_str(&format!(", \"ease\": [{}, {}, {}, {}]", c[0], c[1], c[2], c[3])),
            Ease::Hold => s.push_str(", \"ease\": \"hold\""),
            Ease::Spring => s.push_str(", \"ease\": \"spring\""),
            Ease::Bounce => s.push_str(", \"ease\": \"bounce\""),
        }
        s.push('}');
    }
    if !keys.is_empty() { s.push(']'); }
    for (name, a) in [("enter", enter), ("leave", leave), ("loop", loop_)] {
        if let Some(a) = a { s.push_str(&format!(", \"{}\": {{\"kind\": \"{}\", \"length\": {}}}", name, a.kind.id(), a.len)); }
    }
    if *blur > 0 { s.push_str(&format!(", \"blur\": {}", blur)); }
    for (i, e) in effects.iter().enumerate() {
        s.push_str(&format!("{}{{\"kind\": \"{}\", \"strength\": {}}}", if i == 0 { ", \"effects\": [" } else { ", " }, e.kind.id(), e.strength));
    }
    if !effects.is_empty() { s.push(']'); }
    s.push('}');
}
/// What a key is of, in the order of `motion::Values`.
const NAMES: [&str; crate::motion::PROPS] = ["x", "y", "scale", "angle", "opacity", "brightness", "contrast", "saturation", "warmth"];
/// None from before version 10. That they make sense together is seen to where all of the view is.
fn keys(j: &Json) -> Option<Vec<Key>> {
    if let Json::Null = j { return Some(Vec::new()); }
    let number = |j: &Json| i32::try_from(j.int()?).ok();
    j.list()?.iter().map(|k| {
        let name = k.get("of").text()?;
        let ease = match k.get("ease") {
            Json::Null => Ease::STRAIGHT,
            Json::Text(t) => match t.as_str() { "hold" => Ease::Hold, "spring" => Ease::Spring, "bounce" => Ease::Bounce, _ => return None },
            e => { let c = e.list()?; if c.len() != 4 { return None; } Ease::Curve([number(&c[0])?, number(&c[1])?, number(&c[2])?, number(&c[3])?]) }
        };
        let at = k.get("at").int()?;
        if at > LONGEST { return None; }
        Some(Key { prop: NAMES.iter().position(|n| *n == name)?, at, value: number(k.get("value"))?, ease })
    }).collect()
}
/// None from before version 11.
fn anim(j: &Json) -> Option<Option<Anim>> {
    if let Json::Null = j { return Some(None); }
    let kind = AnimKind::from_id(j.get("kind").text()?)?;
    let len = j.get("length").int()?;
    if len > LONGEST { return None; }
    Some(Some(Anim { kind, len }))
}
/// 0 from before version 11.
fn blur(j: &Json) -> Option<u8> {
    if let Json::Null = j { return Some(0); }
    let n = j.int()?;
    if n >= 0 && n <= 100 { Some(n as u8) } else { None }
}
/// Empty from before version 12.
fn effects(j: &Json) -> Option<Vec<Effect>> {
    if let Json::Null = j { return Some(Vec::new()); }
    j.list()?.iter().map(|e| {
        let kind = FxKind::from_id(e.get("kind").text()?)?;
        let s = e.get("strength").int()?;
        if s < 1 || s > 100 { return None; }
        Some(Effect { kind, strength: s as u8 })
    }).collect()
}
fn read_clip(c: &Json, version: i64) -> Option<Clip> {
    Some(Clip {
        id: small(c.get("id"))?, media: small(c.get("media"))?,
        from: c.get("from").int()?, len: c.get("length").int()?, muted: c.get("muted").flag()?,
        volume: volume(c.get("volume"))?, speed: if version >= 4 { small(c.get("speed"))? } else { 100 }, join: join(c)?,
        view: View { look: look(c.get("look"))?, pose: pose(c.get("pose"))?, keys: keys(c.get("keys"))?,
            enter: anim(c.get("enter"))?, leave: anim(c.get("leave"))?, loop_: anim(c.get("loop"))?, blur: blur(c.get("blur"))?, effects: effects(c.get("effects"))? },
    })
}
/// The way from a folder to a file, or `None` if they have no drive or share in common.
pub fn relative(folder: &str, path: &str) -> Option<String> {
    let from: Vec<&str> = folder.trim_end_matches('\\').split('\\').collect();
    let to: Vec<&str> = path.split('\\').collect();
    let mut same = 0;
    while same < from.len() && same + 1 < to.len() && from[same].to_lowercase() == to[same].to_lowercase() { same += 1; }
    // D:\... or \\server\share\...
    let least = if folder.starts_with("\\\\") { 4 } else { 1 };
    if folder.is_empty() || same < least { return None; }
    let mut s = String::new();
    for _ in same..from.len() { s.push_str("..\\"); }
    s.push_str(&to[same..].join("\\"));
    Some(s)
}
/// The path that `relative` came from.
pub fn joined(folder: &str, relative: &str) -> Option<String> {
    if folder.is_empty() || relative.is_empty() || relative.starts_with('\\') || relative.contains(':') { return None; }
    let mut all: Vec<&str> = folder.trim_end_matches('\\').split('\\').collect();
    let least = if folder.starts_with("\\\\") { 4 } else { 1 };
    for part in relative.split('\\') {
        if part == ".." { if all.len() <= least { return None; } all.pop(); } else { all.push(part); }
    }
    Some(all.join("\\"))
}
/// None from before version 6.
fn look(j: &Json) -> Option<Look> {
    if let Json::Null = j { return Some(PLAIN); }
    let all = j.list()?;
    if all.len() != 4 { return None; }
    let mut look = PLAIN;
    for i in 0..4 { let x = all[i].int()?; if x < -100 || x > 100 { return None; } look[i] = x as i32; }
    Some(look)
}
/// None from before version 8.
fn pose(j: &Json) -> Option<Pose> {
    if let Json::Null = j { return Some(Pose::PLAIN); }
    let number = |j: &Json| i32::try_from(j.int()?).ok();
    let (crop, flip) = (j.get("crop").list()?, j.get("flip").list()?);
    if crop.len() != 4 || flip.len() != 2 { return None; }
    let p = Pose {
        x: number(j.get("x"))?, y: number(j.get("y"))?, scale: number(j.get("scale"))?, angle: number(j.get("angle"))?, opacity: number(j.get("opacity"))?,
        crop: [number(&crop[0])?, number(&crop[1])?, number(&crop[2])?, number(&crop[3])?], flip: [flip[0].flag()?, flip[1].flag()?],
    };
    if p.valid() { Some(p) } else { None }
}
/// None from before version 5.
fn join(c: &Json) -> Option<Option<Join>> {
    let kind = match c.get("join") { Json::Null => return Some(None), k => Kind::from_id(k.text()?)? };
    let j = Join { kind, len: c.get("join_length").int()? };
    if j.valid() { Some(Some(j)) } else { None }
}
/// Version 1 had none.
fn volume(j: &Json) -> Option<u32> {
    if let Json::Null = j { return Some(100); }
    let v = small(j)?;
    if v <= MAX_VOLUME { Some(v) } else { None }
}
fn small(j: &Json) -> Option<u32> {
    let n = j.int()?;
    if n >= 0 && n < 1_000_000_000 { Some(n as u32) } else { None }
}
