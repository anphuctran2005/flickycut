//! The editor: what is open, what the mouse is doing, and the layout. `frame` runs once for each event, and once more
//! for the picture.

use crate::cache::Cache;
use crate::canvas::*;
use crate::caption;
use crate::caption::Captions;
use crate::export::{AudioFormat, Export, ExportMode, ExportOpts, Outcome, Size, VideoCodec};
use crate::fonts;
use crate::fonts::FontFetch;
use crate::lang;
use crate::lang::tr;
use crate::light::Lights;
use crate::loader::{Answer, Job, Loader, PEAKS};
use crate::motion::{Anim, AnimGroup, AnimKind, Ease, FxGroup, FxKind, Values, View, COLORS as COLOR, DEFAULT_ANIM, DEFAULT_LOOP, MAX_ANIM, MIN_ANIM, PLACE, POSE, TURNS};
use crate::platform;
use crate::platform::{Event, Lines, Quad};
use crate::player::{Player, SECOND};
use crate::project::{joined, Aspect, BlendMode, ChromaKey, ClipPro, Mask, MaskKind, Project, Resolution};
use crate::ramp::{RampPoint, SpeedRamp};
use crate::recent;
use crate::recent::Recent;
use crate::reverse;
use crate::reverse::Reverse;
use crate::sequence::{captions, empty_music, look, music, placed, plan, Plan};
use crate::srt;
use crate::stickers;
use crate::stickers::StickerFetch;
use crate::timeline::*;
use crate::title::Titles;
use crate::words::{even_words, lines};
use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Clone)]
enum Drag {
    None,
    Seek,
    /// `grab` is how far into the clip it was taken, in pixels.
    Clip { at: usize, grab: f32, x: f32, moved: bool },
    /// `old` is the clip as it was, `x` where the mouse went down, `mark` where the playhead was.
    Trim { at: usize, old: Clip, left: bool, x: f32, mark: i64 },
    Media { id: u32, x: f32, y: f32, moved: bool },
    /// `now` is where the sound would go if it were let go of.
    Sound { old: Sound, now: Sound, part: Part, x: f32 },
    Volume { now: u32, line: (f32, f32) },
    /// `line` is where the slider begins and how long it is, before the display's scale.
    Speed { now: u32, line: (f32, f32) },
    /// `now` is where a layer would go. While an edge is pulled it is there already, to be seen. `mark` is where the playhead was.
    Layer { old: Layer, now: Layer, part: Part, x: f32, y: f32, mark: i64, sideways: bool },
    /// A title on its lane: when it was, and when and on which lane it would be. `sideways` until it has gone up or down.
    Title { id: u32, was: (i64, i64), now: (i64, i64), part: Part, x: f32, y: f32, lane: u32, sideways: bool },
    /// A title on the picture: `now` is its middle, and `dx`, `dy` are from the mouse to it.
    Place { id: u32, now: (i32, i32), dx: f32, dy: f32, x: f32, y: f32, moved: bool, again: bool },
    Size { now: u32 },
    /// Title style slider: 0 = stroke_width, 1 = shadow, 2 = bg_alpha.
    TitleSlider { which: u8, now: u8 },
    /// Duration of a title animation.
    TitleAnimLen { group: AnimGroup, now: i64 },
    /// One of the four numbers of a clip's colors, and all of them as they were and as they would be.
    Look { which: usize, old: Look, now: Look },
    /// How a clip's picture lies: as it was, and as it would be. `x`, `y` is where the mouse went down.
    Pose { how: How, old: Pose, now: Pose, x: f32, y: f32, moved: bool },
    /// How long a transition takes.
    Length { now: i64 },
    /// The keys of a moment, in the file's time: when they were, and when they would be.
    Key { at: i64, now: i64, x: f32, moved: bool },
    /// One of the two handles of the curve after a moment.
    Bend { at: i64, which: usize, now: [i32; 4] },
    /// Duration of a clip animation.
    AnimLen { group: AnimGroup, now: i64 },
    /// Strength of motion blur.
    Blur { now: u8 },
    /// Strength of a visual effect.
    FxStrength { kind: FxKind, now: u8 },
    /// Pro inspector slider: 0 = feather, 1 = chroma similarity, 2 = smoothness, 3 = spill, 4 = LUT strength.
    ProSlider { which: u8, now: i32 },
}
/// What is done to a clip's picture. A slider's number is its place in the panel; `Crop` has the edges that move: 1 the left
/// one, 2 the top, 4 the right, 8 the bottom, and all of them to move what is left over the picture.
#[derive(Clone, Copy, PartialEq)]
enum How { Move, Scale, Turn, Slider(usize), Crop(u32) }
/// What is in place of the files while a clip is selected.
#[derive(Clone, Copy, PartialEq)]
enum Side { Files, Colors, Picture, Crop, Curve, Motion, Effects, Pro, Stickers }
#[derive(Clone, Copy, PartialEq)]
enum StickerTab { Builtin, More }
#[derive(Clone, Copy, PartialEq)]
enum TitleTab { Style, Decor, Motion, Fonts }
#[derive(Clone, Copy, PartialEq)]
enum FontTab { Quick, System, More }
/// A picture on the stage: its middle, half its size before it is turned, and the sine and cosine of its angle.
struct Shape { x: f32, y: f32, w: f32, h: f32, sin: f32, cos: f32 }
impl Shape {
    /// A point that is given from the middle of the picture as it was before it was turned.
    fn point(&self, x: f32, y: f32) -> (f32, f32) { (self.x + x * self.cos - y * self.sin, self.y + x * self.sin + y * self.cos) }
    fn has(&self, x: f32, y: f32) -> bool {
        let (dx, dy) = (x - self.x, y - self.y);
        (dx * self.cos + dy * self.sin).abs() <= self.w && (dy * self.cos - dx * self.sin).abs() <= self.h
    }
    fn corners(&self) -> [(f32, f32); 4] { [self.point(-self.w, -self.h), self.point(self.w, -self.h), self.point(self.w, self.h), self.point(-self.w, self.h)] }
    /// The handle to turn it with: inside of it, or below if it is small.
    fn handle(&self, k: f32) -> (f32, f32) { self.point(0.0, if self.h > 60.0 * k { self.h - 24.0 * k } else { self.h + 20.0 * k }) }
}
/// Shapes to crop to: width, height.
const SHAPES: [(&str, i32, i32); 4] = [("9:16", 9, 16), ("16:9", 16, 9), ("1:1", 1, 1), ("4:5", 4, 5)];
/// How much below 0 and above 1 the graph of a curve shows, and where 0 and 1 are in it.
struct Graph { low: f32, high: f32 }
const GRAPH: Graph = Graph { low: -0.6, high: 1.6 };
impl Graph {
    fn on(&self, g: Rect) -> Rect { let one = g.h / (self.high - self.low); let side = g.w * 0.08; Rect::new(g.x + side, g.y + (self.high - 1.0) * one, g.w - side * 2.0, one) }
}
/// How large a still picture is in the preview: see `sequence::FULL`.
const SEEN: u32 = 2560;
/// A title's text while it is being written. It becomes one step of the history at the end.
struct Typing {
    id: u32,
    text: String,
    /// In bytes.
    caret: usize,
    /// All of it is selected, so that the next letter replaces it.
    all: bool,
    /// The first half of a letter that comes as two.
    half: u32,
}
const COLORS: [u32; 8] = [0xFF_FFFF, 0x10_1010, 0xFF_D60A, 0xFF_3B30, 0xFF_6FB5, 0x32_ADE6, 0x34_C759, 0xFF_9500];
/// Ready-made colors.
const FILTERS: [(&str, &str, Look); 4] = [("Đen trắng", "B&W", [0, 10, -100, 0]), ("Ấm", "Warm", [5, 0, 10, 45]), ("Lạnh", "Cool", [0, 5, 0, -45]), ("Rực", "Vivid", [5, 20, 45, 0])];
/// Where the sliders of the panels for a clip begin, and how long they are, before the display's scale.
const BAR: (f32, f32) = (92.0, 118.0);
/// Ready-made curves.
const CURVES: [(&str, &str, Ease); 10] = [("Đều", "Even", Ease::STRAIGHT), ("Mượt", "Smooth", Ease::Curve([65, 0, 35, 100])), ("Chậm đầu", "Slow start", Ease::Curve([32, 0, 67, 0])),
    ("Chậm cuối", "Slow end", Ease::Curve([33, 100, 68, 100])), ("Gắt", "Sharp", Ease::Curve([87, 0, 13, 100])), ("Vọt quá", "Overshoot", Ease::Curve([34, 156, 64, 100])),
    ("Lấy đà", "Wind up", Ease::Curve([36, 0, 66, -56])), ("Lò xo", "Spring", Ease::Spring), ("Nảy", "Bounce", Ease::Bounce), ("Giữ", "Hold", Ease::Hold)];
/// The speeds that the slider stops at, the usual one in the middle.
const SPEEDS: [u32; 19] = [25, 30, 40, 50, 60, 70, 75, 80, 90, 100, 110, 125, 150, 175, 200, 250, 300, 350, 400];
#[derive(Clone, Copy, PartialEq)]
enum Part { Left, Middle, Right }
#[derive(Clone, Copy, PartialEq)]
enum Screen { Intro, Home, Editor }
#[derive(Clone, Copy, PartialEq)]
enum Pick { Clip(u32), Layer(u32), Sound(u32), Title(u32) }
#[derive(Clone)]
enum Copied { Clip(Clip), Layer(Layer), Sound(Sound), Title(Title) }
#[derive(Clone, Copy, PartialEq)]
enum Dialog { None, Options, Exporting, ExportDone, Captions, Reversing }
/// What to do with a file once it has been looked into.
#[derive(Clone, Copy)]
/// A file with only sound goes under the clips at `time`, others before clip `at`.
enum After { Keep, Insert { at: usize, time: i64 }, Layer { time: i64, lane: u32 }, Music { time: i64 }, Relink { id: u32 } }

struct Pictures { media: u32, all: Vec<u64> }
struct Wave { media: u32, peaks: Vec<u8>, beats: Vec<i64> }
const MAX_PICTURES: usize = 400;
/// The timeline's parts, from its top while it has one lane of titles: that lane, the clips, and the music. Layers go
/// between the first two, and more titles on top. They make it higher, so that nothing else moves: see `foot`.
const FOOT: f32 = 238.0;
const LANE: f32 = 30.0;
const LAYER: f32 = 44.0;
/// Where the lanes above the clips end.
const ABOVE: f32 = 100.0;
/// The top bar, and what the panel on the left needs. Where there is less, the lanes are lower.
const ROOM: f32 = 342.0;
const CLIPS: f32 = 106.0;
const MUSIC: f32 = 180.0;
const MUSIC_H: f32 = 44.0;

pub struct Editor {
    pub canvas: Canvas,
    pub project: Project,
    pub player: Player,
    loader: Loader,
    cache: Option<Cache>,
    /// Makes light copies, but not while exporting or measuring.
    lights: Option<Lights>,
    measuring: bool,
    /// The paths that were asked for, and those of the copies that are there.
    asked: Vec<String>,
    light: Vec<(String, String)>,
    percent: Option<u32>,
    path: Option<String>,
    saved: u64,
    /// The revision that the player has.
    loaded: u64,
    selected: Option<usize>,
    /// The id of the layer that is selected. Never at the same time as a clip, but it can do what that can.
    layer: Option<u32>,
    /// The id of the sound that is selected. Never at the same time as a clip.
    sound: Option<u32>,
    /// The id of the title that is selected, alone too.
    title: Option<u32>,
    /// Extra items selected with Ctrl+Click for batch delete/copy/paste.
    multi: Vec<Pick>,
    /// Internal clipboard for Ctrl+C / Ctrl+V / Ctrl+D.
    copied: Vec<Copied>,
    /// The id of the clip whose transition is selected, alone too.
    join: Option<u32>,
    /// The moment of the selected clip whose keys are selected, in the file's time.
    key: Option<i64>,
    side: Side,
    anim_tab: AnimGroup,
    fx_tab: FxGroup,
    title_tab: TitleTab,
    font_tab: FontTab,
    font_scroll: f32,
    sys_fonts: Vec<String>,
    font_fetch: Option<FontFetch>,
    screen: Screen,
    intro_start: Instant,
    logo_tex: u64,
    recents: Vec<Recent>,
    home_scroll: f32,
    sticker_tab: StickerTab,
    sticker_scroll: f32,
    sticker_tex: [u64; 16],
    sticker_fetch: Option<StickerFetch>,
    /// Active microphone recording: `(wav_path, timeline_start_ticks, started_instant)`.
    recording: Option<(String, i64, Instant)>,
    /// Temporary effect textures rendered for the current frame, freed at the next frame.
    fx_temps: Vec<u64>,
    /// How the clips look, as the player has it.
    views: Vec<(u32, View)>,
    typing: Option<Typing>,
    titles: Titles,
    /// Where the frame and the text field are in the window.
    stage: Rect,
    field: Rect,
    drag: Drag,
    /// Pixels for a second, before the display's scale; and pixels scrolled.
    zoom: f32,
    scroll: f32,
    media_scroll: f32,
    pictures: Vec<Pictures>,
    waves: Vec<Wave>,
    waiting: Vec<(u64, After)>,
    next_tag: u64,
    dialog: Dialog,
    size: Size,
    export_opts: ExportOpts,
    export_caps: u32,
    export_bit_drag: bool,
    export_done: Option<(String, u64, bool)>,
    export: Option<Export>,
    captions: Option<Captions>,
    /// Active background video reverse job: `(clip_index, clip_id, worker)`.
    reversing: Option<(usize, u32, Reverse)>,
    /// Whether the new captions take the place of those that are there.
    replacing: bool,
    /// FlickyCut's own.
    folder: Option<String>,
    toast: Option<(String, Instant)>,
    recovery: Option<String>,
    recovery_lock: Arc<Mutex<()>>,
    recovery_gen: Arc<AtomicU64>,
    /// The file that holds the language: `en` or `vi`.
    language: Option<String>,
    changed: Option<Instant>,
    recovered: u64,
    heading: String,
    last_click: Option<(Instant, f32, f32)>,
    shortcuts: bool,
    markers: crate::markers::MarkerList,
    ctx_menu: Option<(f32, f32)>,
    pub quit: bool,
}

impl Editor {
    pub fn new() -> Editor {
        let dir = match std::env::var("LOCALAPPDATA") { Ok(d) => Some(format!("{}\\FlickyCut", d)), Err(_) => None };
        let cache = match &dir { Some(d) => Cache::open(&format!("{}\\cache", d)), None => None };
        let language = match &dir { Some(d) => Some(format!("{}\\language", d)), None => None };
        let chosen = match &language { Some(p) => std::fs::read_to_string(p).unwrap_or_default(), None => String::new() };
        lang::choose(match chosen.trim() { "en" => true, "vi" => false, _ => !platform::speaks_vietnamese() });
        if let Some(d) = &dir { fonts::load_local(d); }
        let recents = match &dir { Some(d) => recent::load(d), None => Vec::new() };
        let recovery = match &dir { Some(d) if platform::only_copy() => Some(format!("{}\\recovery.flicky", d)), _ => None };
        Editor {
            canvas: Canvas::new(), project: Project::new(), player: Player::new(), loader: Loader::new(cache.clone()), cache, lights: None, measuring: false, asked: Vec::new(), light: Vec::new(), percent: None, path: None, saved: 0,
            loaded: 0, selected: None, layer: None, sound: None, title: None, multi: Vec::new(), copied: Vec::new(), join: None, key: None, side: Side::Files, anim_tab: AnimGroup::Enter, fx_tab: FxGroup::Light,
            title_tab: TitleTab::Style, font_tab: FontTab::Quick, font_scroll: 0.0, sys_fonts: Vec::new(), font_fetch: None,
            screen: Screen::Intro, intro_start: Instant::now(), logo_tex: 0, recents, home_scroll: 0.0,
            sticker_tab: StickerTab::Builtin, sticker_scroll: 0.0, sticker_tex: [0; 16], sticker_fetch: None, recording: None, fx_temps: Vec::new(), views: Vec::new(), typing: None, titles: Titles::new(),
            stage: Rect::new(0.0, 0.0, 0.0, 0.0), field: Rect::new(0.0, 0.0, 0.0, 0.0), drag: Drag::None, zoom: 40.0, scroll: 0.0, media_scroll: 0.0, pictures: Vec::new(), waves: Vec::new(),
            waiting: Vec::new(), next_tag: 1, dialog: Dialog::None, size: Size { w: 1920, h: 1080, fps: 30 }, export_opts: ExportOpts::DEFAULT, export_caps: 0, export_bit_drag: false, export_done: None, export: None, captions: None, reversing: None, replacing: false, folder: dir,
            toast: None, recovery, recovery_lock: Arc::new(Mutex::new(())), recovery_gen: Arc::new(AtomicU64::new(0)), language, changed: None, recovered: 0, heading: String::new(), last_click: None, shortcuts: false, markers: crate::markers::MarkerList::default(), ctx_menu: None, quit: false,
        }
    }
    /// What the user may have there to recover is left alone, and nothing is done on the side.
    pub fn measure(&mut self) { self.recovery = None; self.measuring = true; }
    /// Skips Intro and Home (used when files are passed on the CLI or during benchmarks).
    pub fn start_editor(&mut self) { self.screen = Screen::Editor; }
    /// Whether smooth UI animations or the startup intro need continuous 60 fps redraws.
    pub fn animating(&self) -> bool { self.screen == Screen::Intro || self.recording.is_some() || self.canvas.animating() }
    fn remember_recent(&mut self, path: &str) {
        let item = Recent {
            path: String::from(path), name: self.name(), aspect: String::from(self.project.aspect().id()),
            duration: self.project.track.duration(), clips: self.project.track.clips.len() as u32, opened: recent::now_secs(),
        };
        recent::push(&mut self.recents, item);
        if let Some(d) = &self.folder { recent::save(d, &self.recents); }
    }
    fn new_project(&mut self, aspect: Aspect) {
        let mut p = Project::new();
        p.set_aspect(aspect);
        self.take(p, None);
        self.screen = Screen::Editor;
    }
    pub fn offer_recovery(&mut self) {
        let path = match &self.recovery { Some(p) => p.clone(), None => return };
        if let Ok(text) = std::fs::read_to_string(&path) {
            if platform::ask(tr("Lần trước FlickyCut đóng đột ngột. Khôi phục phần chưa lưu?", "FlickyCut closed unexpectedly last time. Recover the unsaved work?")) {
                match Project::read(&text) { Ok(p) => { self.take(p, None); self.saved = u64::MAX; self.screen = Screen::Editor; } Err(e) => platform::tell(e) }
            } else { let _ = std::fs::remove_file(&path); }
        }
    }

    // ---- Files

    fn unsaved(&self) -> bool { self.project.revision != self.saved && !(self.path.is_none() && self.project.media.is_empty()) }
    /// Asks about work that isn't saved. Returns whether to go on.
    fn may_leave(&mut self) -> bool {
        if !self.unsaved() { return true; }
        match platform::ask_or_cancel(tr("Lưu thay đổi của project trước khi đóng?", "Save the changes to the project before closing it?")) {
            Some(true) => self.save(false),
            Some(false) => true,
            None => false,
        }
    }
    fn take(&mut self, project: Project, path: Option<String>) {
        self.project = project;
        self.path = path;
        // What was asked for the other project would come back with ids that mean something else in this one.
        self.waiting.clear();
        self.loader = Loader::new(self.cache.clone());
        self.stop_lights();
        self.light.clear();
        self.saved = self.project.revision;
        self.pick(None, None, None);
        self.typing = None;
        self.waves.clear();
        self.drag = Drag::None;
        self.scroll = 0.0;
        self.media_scroll = 0.0;
        self.drop_pictures();
        let folder = match &self.path { Some(p) => folder(p), None => String::new() };
        for i in 0..self.project.media.len() {
            // Beside the project first: if both were copied, the copy uses its own files.
            let id = self.project.media[i].id;
            let near = match self.project.beside.iter().find(|b| b.0 == id) { Some(b) => joined(&folder, &b.1), None => None };
            if let Some(p) = near { if std::fs::metadata(&p).is_ok() { self.project.media[i].path = p; } }
            if !self.project.media[i].path.starts_with("sticker:") && std::fs::metadata(&self.project.media[i].path).is_err() {
                // The project may have been moved together with its files.
                match moved_with(&folder, &self.project.media[i].path) {
                    Some(p) => self.project.media[i].path = p,
                    None => self.project.media[i].missing = true,
                }
            }
            self.ask_pictures(i);
        }
        self.reload(0);
        self.fit();
    }
    fn drop_pictures(&mut self) { while let Some(p) = self.pictures.pop() { for t in p.all.iter() { platform::free_texture(*t); } } }
    /// Begins again with another GPU device, after the old one was lost. If there is none, what isn't saved is kept for
    /// recovery, and the program can only end.
    pub fn restore(&mut self) -> bool {
        self.end_drag(false);
        let (now, playing) = (self.playhead(), self.player.playing());
        let exporting = self.export.take().is_some();
        let captioning = self.captions.take().is_some();
        let reading = !self.waiting.is_empty();
        self.stop_lights();
        self.dialog = Dialog::None;
        self.player = Player::new();
        self.waiting.clear();
        self.loader = Loader::new(self.cache.clone());
        self.drop_pictures();
        self.fx_temps.clear();
        self.canvas.forget();
        self.logo_tex = 0;
        self.sticker_tex = [0; 16];
        self.titles = Titles::new();
        self.waves.retain(|w| !w.peaks.is_empty()); // the others are asked for again
        let mut there = false;
        for _ in 0..20 { // a driver that is being replaced takes a while
            if platform::restore() { there = true; break; }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        if !there {
            if self.unsaved() {
                if let Some(p) = &self.recovery {
                    let text = self.project.write("");
                    let _guard = self.recovery_lock.lock().unwrap_or_else(|e| e.into_inner());
                    self.recovery_gen.fetch_add(1, Ordering::SeqCst);
                    let _ = write_whole(p, &text);
                }
            }
            platform::tell(tr("Mất kết nối với card đồ họa và không khôi phục được. FlickyCut sẽ đóng.", "The graphics card was lost and could not be used again. FlickyCut will close."));
            if self.may_leave() { self.clear_recovery(); }
            return false;
        }
        for i in 0..self.project.media.len() { self.ask_pictures(i); }
        self.reload(now);
        if playing { self.player.set_playing(true); }
        self.say(if exporting { tr("Card đồ họa vừa khởi động lại nên việc xuất đã dừng. Hãy xuất lại", "The graphics card restarted, so the export stopped. Please export again") }
            else if captioning { tr("Card đồ họa vừa khởi động lại nên phụ đề đã dừng. Hãy làm lại", "The graphics card restarted, so the captions stopped. Please make them again") }
            else if reading { tr("Card đồ họa vừa khởi động lại. Hãy thêm lại file đang đọc dở", "The graphics card restarted. Please add again the files that were being read") } else { tr("Card đồ họa vừa khởi động lại. Project vẫn còn nguyên", "The graphics card restarted. The project is unharmed") });
        true
    }
    pub fn open(&mut self, path: &str) {
        match std::fs::read_to_string(path) {
            Ok(text) => match Project::read(&text) {
                Ok(p) => { self.take(p, Some(String::from(path))); self.remember_recent(path); self.screen = Screen::Editor; }
                Err(e) => platform::tell(e),
            },
            Err(e) => platform::tell(&format!("{}: {}", tr("Không mở được project", "Could not open the project"), e)),
        }
    }
    fn save(&mut self, other: bool) -> bool {
        let path = match (&self.path, other) {
            (Some(p), false) => p.clone(),
            _ => match platform::save_dialog(platform::PROJECT, &format!("{}.flicky", self.name())) { Some(p) => p, None => return false },
        };
        if let Err(e) = write_whole(&path, &self.project.write(&folder(&path))) {
            platform::tell(&format!("{}: {}", tr("Không lưu được", "Could not save"), e));
            return false;
        }
        self.path = Some(path.clone());
        self.saved = self.project.revision;
        self.remember_recent(&path);
        self.clear_recovery();
        self.say(tr("Đã lưu", "Saved"));
        true
    }
    fn clear_recovery(&mut self) {
        self.changed = None;
        if let Some(p) = &self.recovery {
            let _guard = self.recovery_lock.lock().unwrap_or_else(|e| e.into_inner());
            self.recovery_gen.fetch_add(1, Ordering::SeqCst);
            let _ = std::fs::remove_file(p);
        }
    }
    fn name(&self) -> String {
        let p = match &self.path { Some(p) => p.as_str(), None => return String::from(tr("Project mới", "New project")) };
        let p = match p.rfind('\\') { Some(i) => &p[i + 1..], None => p };
        String::from(match p.rfind('.') { Some(i) => &p[..i], None => p })
    }
    pub fn import(&mut self, path: &str, at: Option<usize>, time: i64) {
        let after = match at { Some(at) => After::Insert { at, time }, None => After::Keep };
        self.look(path, after);
    }
    fn look(&mut self, path: &str, after: After) {
        let tag = self.next_tag;
        self.next_tag += 1;
        self.waiting.push((tag, after));
        self.loader.ask(Job::Look { path: String::from(path), tag });
    }
    /// Files that were chosen or dropped. On an empty timeline they go straight in, in their order.
    pub fn add_files(&mut self, paths: Vec<String>, at: Option<usize>, time: i64) {
        let at = if at.is_none() && self.project.track.clips.is_empty() { Some(0) } else { at };
        for (i, p) in paths.iter().enumerate() {
            let low = p.to_lowercase();
            if low.ends_with(".flicky") { if self.may_leave() { self.open(p); } return; }
            if low.ends_with(".srt") { self.import_srt(p); continue; }
            self.import(p, match at { Some(n) => Some(n + i), None => None }, time);
        }
    }
    fn ask_pictures(&self, i: usize) {
        let m = &self.project.media[i];
        if m.missing || m.w == 0 { return; }
        let mut have = 0;
        for p in self.pictures.iter() { have += p.all.len(); }
        let wanted = if m.still { 1 } else { (m.duration / (TICKS * 4)) as usize + 1 };
        let count = if have > MAX_PICTURES { 1 } else if wanted > 12 { 12 } else { wanted };
        self.loader.ask(Job::Pictures { media: m.id, path: m.path.clone(), duration: m.duration, count, still: m.still });
    }
    fn answers(&mut self) {
        for a in self.loader.answers() {
            match a {
                Answer::Wave { media, peaks, beats } => { for w in self.waves.iter_mut() { if w.media == media { w.peaks = peaks.clone(); w.beats = beats.clone(); } } }
                Answer::Picture { media, index, count, tex } => {
                    if self.project.find(media).is_none() { platform::free_texture(tex); continue; }
                    let mut at = self.pictures.len();
                    for (i, p) in self.pictures.iter().enumerate() { if p.media == media { at = i; } }
                    if at == self.pictures.len() { self.pictures.push(Pictures { media, all: vec![0; count] }); }
                    let all = &mut self.pictures[at].all;
                    if all.len() != count { for t in all.iter() { platform::free_texture(*t); } *all = vec![0; count]; }
                    if all[index] != 0 { platform::free_texture(all[index]); }
                    all[index] = tex;
                }
                Answer::Refused { path, tag, why } => {
                    self.waiting.retain(|w| w.0 != tag);
                    platform::tell(&format!("{} {}:\n{}", tr("Không thêm được", "Could not add"), path, why));
                }
                Answer::Found { path, tag, duration, w, h, audio, still } => {
                    let mut after = After::Keep;
                    for x in self.waiting.iter() { if x.0 == tag { after = x.1; } }
                    self.waiting.retain(|w| w.0 != tag);
                    if let After::Relink { id } = after { self.relink(id, &path, duration, w, h, audio, still); continue; }
                    let count = self.project.media.len();
                    let id = if still { self.project.add_picture(&path, w, h) } else { self.project.add_media(&path, duration, w, h, audio) };
                    if self.project.media.len() > count { self.ask_pictures(count); }
                    if w == 0 {
                        let into = match after { After::Insert { time, .. } | After::Layer { time, .. } | After::Music { time } if !self.project.track.clips.is_empty() => Some(time), _ => None };
                        match into { Some(t) => self.add_music(id, t), None => self.say(tr("Đã thêm nhạc vào Media. Bấm + để đặt tại đầu phát", "The music is in Media. Press + to put it at the playhead")) }
                        continue;
                    }
                    if let After::Layer { time, lane } = after { self.add_layer(id, time, lane); }
                    if let After::Insert { at, .. } = after {
                        let n = self.project.track.clips.len();
                        let first = n == 0;
                        self.project.insert_media(id, if at > n { n } else { at });
                        if first { self.reload(0); }
                        self.fit();
                    }
                }
            }
        }
    }
    fn relink(&mut self, id: u32, path: &str, duration: i64, w: u32, h: u32, audio: bool, still: bool) {
        if self.project.find(id).is_some_and(|m| m.still != still) {
            platform::tell(tr("Chỉ thay được ảnh bằng ảnh, và video hay nhạc bằng video hay nhạc.", "Only a picture can take the place of a picture, and only a video or music that of a video or music."));
            return;
        }
        for c in self.project.track.clips.iter().chain(self.project.track.layers.iter().map(|l| &l.clip)) {
            if c.media == id && c.from + c.span() > duration {
                platform::tell(tr("File này ngắn hơn đoạn đang dùng trên timeline, nên không thay được.", "This file is shorter than the part used on the timeline, so it cannot take its place."));
                return;
            }
            if c.media == id && w == 0 { platform::tell(tr("File này không có hình, nên không thay được.", "This file has no picture, so it cannot take its place.")); return; }
        }
        for s in self.project.track.music.iter() {
            if s.media == id && (s.from + s.len > duration || !audio) {
                platform::tell(tr("File này không đủ tiếng cho đoạn nhạc đang dùng trên timeline, nên không thay được.", "This file has too little sound for the music used on the timeline, so it cannot take its place."));
                return;
            }
        }
        self.waves.retain(|x| x.media != id);
        for i in 0..self.project.media.len() {
            if self.project.media[i].id == id {
                let m = &mut self.project.media[i];
                m.path = String::from(path); m.duration = duration; m.w = w; m.h = h; m.audio = audio; m.missing = false;
                self.project.revision += 1;
                self.project.played += 1;
                self.ask_pictures(i);
            }
        }
    }

    // ---- Editing

    fn playhead(&self) -> i64 { from_100ns(self.player.now()) }
    fn reload(&mut self, time: i64) {
        self.loaded = self.project.played;
        self.play(time);
    }
    fn play(&mut self, time: i64) {
        self.views = self.views_now();
        let all = self.plan();
        self.player.load(all, music(&self.project), to_100ns(time));
    }
    /// The id of the clip or layer that is selected.
    fn chosen(&self) -> Option<u32> { match self.selected { Some(at) => Some(self.project.track.clips.get(at)?.id), None => self.layer } }
    /// A clip by its id, also that of a layer.
    fn clip(&self, id: u32) -> Option<Clip> {
        self.project.track.clip(id).cloned()
    }
    fn chosen_clip(&self) -> Option<Clip> { self.clip(self.chosen()?) }
    fn clip_at(&self, id: u32) -> Option<usize> { self.project.track.clips.iter().position(|c| c.id == id) }
    /// When it is on: its start and its length.
    fn when(&self, id: u32) -> (i64, i64) {
        let t = &self.project.track;
        match (t.layer(id), self.clip_at(id)) { (Some(i), _) => (t.layers[i].start, t.layers[i].clip.len), (_, Some(i)) => (t.start(i), t.clips[i].len), _ => (0, 0) }
    }
    /// The file's time at the playhead, or at the end of the clip that is nearer to it.
    fn moment(&self, c: &Clip) -> i64 { c.at((self.playhead() - self.when(c.id).0).max(0).min(c.len - 1)) }
    /// The moment with keys that the playhead is at: in the frame that is seen, or as good as there.
    fn on_key(&self, c: &Clip) -> Option<i64> {
        let (at, near) = (self.moment(c), span(GRID / 2, c.speed));
        let (mut low, mut high) = (at - near, at + near);
        if !self.player.playing() {
            if let Some(p) = self.player.pic() {
                let start = self.when(c.id).0;
                if !p.still && p.until - p.at < SECOND / 5 && p.at <= self.player.now() + 1000 && self.player.now() < p.until {
                    low = low.min(c.at(from_100ns(p.at) - start));
                    high = high.max(c.at(from_100ns(p.until - 1000) - start));
                }
            }
        }
        c.view.moments().into_iter().filter(|t| *t >= low && *t <= high).min_by_key(|t| (*t - at).abs())
    }
    /// How a clip looks, with what is being done to it.
    fn view_now(&self, c: &Clip) -> View {
        if self.chosen() != Some(c.id) { return c.view.clone(); }
        let at = || self.on_key(c).unwrap_or_else(|| self.moment(c));
        match self.drag {
            Drag::Look { old, now, .. } => c.view.colored(at(), &old, &now),
            Drag::Pose { old, now, .. } => c.view.posed(at(), &old, &now),
            Drag::Key { at, now, .. } => c.view.moved(at, now),
            Drag::Bend { at, now, .. } => c.view.eased(Some(at), Ease::Curve(now)),
            Drag::AnimLen { group, now } => c.view.with_anim(group, c.view.anim(group).map(|a| Anim { len: now, ..a })),
            Drag::Blur { now } => View { blur: now, ..c.view.clone() },
            Drag::FxStrength { kind, now } => c.view.with_effect(kind, Some(now)).unwrap_or_else(|| c.view.clone()),
            _ => c.view.clone(),
        }
    }
    /// The same at the playhead, in the whole numbers that a panel shows.
    fn look_now(&self, c: &Clip) -> Look { match self.drag { Drag::Look { now, .. } if self.chosen() == Some(c.id) => now, _ => c.view.look_at(self.moment(c)) } }
    fn pose_now(&self, c: &Clip) -> Pose { match self.drag { Drag::Pose { now, .. } if self.chosen() == Some(c.id) => now, _ => c.view.pose_at(self.moment(c)) } }
    /// Goes to the keys that are nearly under the playhead, so that what is done to them is seen as it will be.
    fn settle(&mut self, c: &Clip) {
        if c.view.keys.is_empty() { return; }
        self.player.set_playing(false);
        if let Some(at) = self.on_key(c) { if at != self.moment(c) { self.go_to(c, at); } }
    }
    fn go_to(&mut self, c: &Clip, at: i64) { let t = self.when(c.id).0 + lasting(at - c.from, c.speed); self.player.seek(to_100ns(t) + 1); }
    fn set_view(&mut self, id: u32, view: View) -> bool { self.project.run(Edit::SetViews { views: vec![(id, view)] }) }
    /// Gives these a key at the playhead, or takes it away if they all have one.
    fn toggle_keys(&mut self, c: &Clip, props: &[usize]) {
        let ((start, len), now) = (self.when(c.id), self.playhead());
        if now < start || now >= start + len { self.say(tr("Đưa đầu phát vào clip để đặt keyframe", "Move the playhead over the clip to set a keyframe")); return; }
        self.player.set_playing(false);
        let at = self.on_key(c);
        let all = at.is_some_and(|t| props.iter().all(|p| c.view.has(*p, t)));
        let t = at.unwrap_or_else(|| self.moment(c));
        let view = if all { c.view.unkeyed(t, props) } else { c.view.keyed(t, props) };
        self.key = if view.moments().contains(&t) { Some(t) } else { None };
        if !self.set_view(c.id, view) && !all { self.say(tr("Clip này đã có quá nhiều keyframe", "This clip has too many keyframes")); }
    }
    /// While one is being cropped, all of its picture is seen, and no layer but itself.
    fn views_now(&self) -> Vec<(u32, View)> {
        let t = &self.project.track;
        let crops = if self.side == Side::Crop { self.chosen() } else { None };
        t.clips.iter().map(|c| (c, false)).chain(t.layers.iter().map(|l| (&l.clip, true))).map(|(c, over)| (c.id, match crops {
            Some(id) if id == c.id => View { pose: Pose::PLAIN, enter: None, leave: None, loop_: None, blur: 0, effects: Vec::new(), ..self.view_now(c).reset(&POSE) },
            Some(_) if over => View { pose: Pose { opacity: 0, ..c.view.pose }, ..View::PLAIN },
            _ => self.view_now(c),
        })).collect()
    }
    fn plan(&self) -> Plan {
        let mut all = plan(&self.project);
        if let Some(id) = self.chosen() {
            let views = self.views_now();
            for (i, r) in all.runs.iter_mut().enumerate() {
                for s in Arc::make_mut(r).iter_mut() {
                    if s.clip != id && (i < 2 || self.side != Side::Crop) { continue; }
                    if let Some(v) = views.iter().find(|v| v.0 == s.clip) { s.view = v.1.clone(); }
                }
            }
        }
        for r in all.runs.iter_mut() {
            for s in Arc::make_mut(r).iter_mut() { s.still = s.still.min(SEEN); if let Some(l) = self.light.iter().find(|l| l.0 == s.path) { s.light = Some(l.1.clone()); } }
        }
        all
    }
    /// Those that aren't ready are asked for again when it is started again.
    fn stop_lights(&mut self) {
        self.lights = None;
        self.asked.clear();
        self.percent = None;
    }
    /// Has light copies made, and shows those that are ready. Returns whether the picture is out of date.
    fn lighten(&mut self) -> bool {
        if self.measuring || self.export.is_some() { return false; }
        if self.lights.is_none() { if let Some(c) = &self.cache { self.lights = Some(Lights::new(c.clone())); } }
        let l = match &self.lights { Some(l) => l, None => return false };
        for m in self.project.media.iter() {
            if m.missing || m.w == 0 || m.still || self.asked.contains(&m.path) || self.light.iter().any(|l| l.0 == m.path) { continue; }
            self.asked.push(m.path.clone());
            l.want(&m.path);
        }
        let idle = if let Drag::None = self.drag { !self.player.playing() } else { false };
        l.hold(!idle);
        let percent = l.percent();
        let dirty = percent != self.percent;
        self.percent = percent;
        if !idle { return dirty; }
        let ready = l.ready();
        if ready.is_empty() { return dirty; }
        for r in ready { self.light.push(r); }
        let t = self.playhead();
        self.play(t);
        true
    }
    fn split(&mut self) {
        let t = to_grid(self.playhead());
        if let Some(id) = self.sound {
            match self.project.split_sound(id, t) { Some(new) => self.sound = Some(new), None => self.say(tr("Đưa đầu phát vào giữa đoạn nhạc để tách", "Move the playhead inside the music to split it")) }
        } else if let Some(id) = self.layer {
            match self.project.split_layer(id, t) { Some(new) => self.layer = Some(new), None => self.say(tr("Đưa đầu phát vào giữa lớp đè để tách", "Move the playhead inside the layer to split it")) }
        } else if self.project.split(t) {
            if let Some((i, _)) = self.project.track.find(t) { self.selected = Some(i); }
            self.reload(t);
        } else { self.say(tr("Đưa đầu phát vào giữa một clip để tách", "Move the playhead inside a clip to split it")); }
    }
    fn chosen_join(&self) -> Option<(usize, Join)> {
        let id = self.join?;
        let at = self.project.track.clips.iter().position(|c| c.id == id)?;
        if at == 0 { return None; }
        Some((at, self.project.track.clips[at].join?))
    }
    fn delete(&mut self) {
        if !self.multi.is_empty() {
            let items = std::mem::take(&mut self.multi);
            let mut edits: Vec<Edit> = Vec::new();
            let mut clip_idx: Vec<usize> = Vec::new();
            for p in items {
                match p {
                    Pick::Title(id) => if self.project.track.title(id).is_some() { edits.push(Edit::DeleteTitle { id }); }
                    Pick::Sound(id) => if self.project.track.sound(id).is_some() { edits.push(Edit::DeleteSound { id }); }
                    Pick::Layer(id) => if self.project.track.layer(id).is_some() { edits.push(Edit::DeleteLayer { id }); }
                    Pick::Clip(id) => if let Some(at) = self.clip_at(id) { clip_idx.push(at); }
                }
            }
            clip_idx.sort_unstable();
            clip_idx.dedup();
            for at in clip_idx.into_iter().rev() { edits.push(Edit::Delete { at }); }
            self.pick(None, None, None);
            if !edits.is_empty() && self.project.run(Edit::Batch(edits)) {
                let t = self.playhead().min(self.project.track.duration());
                self.reload(t);
            }
            return;
        }
        if let (Some(at), Some(c)) = (self.key.take(), self.chosen_clip()) {
            if c.view.moments().contains(&at) { self.drop_keys(&c, at); return; }
        }
        if let Some((at, _)) = self.chosen_join() { self.project.run(Edit::SetJoin { at, join: None }); }
        self.join = None;
        if let Some(id) = self.title.take() { self.project.run(Edit::DeleteTitle { id }); }
        if let Some(id) = self.sound.take() { self.project.run(Edit::DeleteSound { id }); }
        if let Some(id) = self.layer.take() { self.project.run(Edit::DeleteLayer { id }); self.side = Side::Files; }
        if let Some(at) = self.selected {
            let start = self.project.track.start(at);
            let now = self.playhead();
            let len = self.project.track.clips[at].len;
            if self.project.run(Edit::Delete { at }) {
                self.selected = None;
                // What was on the screen stays there if it still exists.
                self.reload(if now >= start + len { now - len } else if now > start { start } else { now });
            }
        }
    }
    fn drop_keys(&mut self, c: &Clip, at: i64) {
        self.key = None;
        let view = c.view.unkeyed(at, &[0, 1, 2, 3, 4, 5, 6, 7, 8]);
        if view.keys.is_empty() && self.side == Side::Curve { self.side = Side::Picture; }
        self.set_view(c.id, view);
    }
    fn chosen_sound(&self) -> Option<Sound> { let at = self.project.track.sound(self.sound?)?; Some(self.project.track.music[at]) }
    /// Freezes the frame at the playhead for the selected main clip (splits if needed, inserts 3 s still, 1 undo step).
    fn freeze_clip(&mut self) {
        let Some(at) = self.selected else { return };
        let Some(c) = self.project.track.clips.get(at).cloned() else { return };
        let Some(m) = self.project.find(c.media).cloned() else { return };
        if m.still || m.missing { return; }
        let Some(base) = &self.folder else { return };
        let dir = format!("{}\\freeze", base);
        let _ = std::fs::create_dir_all(&dir);
        let dst = format!("{}\\freeze_{}_{}.bmp", dir, c.id, recent::now_secs());
        let file_t = self.moment(&c);
        self.player.set_playing(false);
        let (w, h) = match reverse::freeze_frame(&m.path, file_t, &dst) {
            Ok(s) => s,
            Err(e) => { self.say(&e); return; }
        };
        let media = self.project.add_picture(&dst, w, h);
        self.ask_pictures(self.project.media.iter().position(|x| x.id == media).unwrap());
        let start = self.project.track.start(at);
        let off = to_grid(self.playhead() - start);
        let still_clip = Clip {
            id: self.project.id(), media, from: (STILL - STILL_LEN) / 2, len: STILL_LEN,
            muted: true, volume: 100, speed: 100, join: None,
            view: View { pose: c.view.pose_at(file_t), look: c.view.look_at(file_t), ..View::PLAIN },
        };
        let mut edits = Vec::new();
        let insert_at = if off >= MIN_LEN && c.len - off >= MIN_LEN {
            let split_id = self.project.id();
            edits.push(Edit::Split { at, offset: off, id: split_id });
            at + 1
        } else { at + 1 };
        edits.push(Edit::Insert { at: insert_at, clip: still_clip });
        let edit = if edits.len() == 1 { edits.pop().unwrap() } else { Edit::Batch(edits) };
        if self.project.run(edit) {
            self.pick(Some(insert_at), None, None);
            let t = self.project.track.start(insert_at);
            self.reload(t);
            self.say(tr("Đã tạo khung dừng hình 3 giây (Ctrl+Z hoàn tác)", "Created 3 s freeze frame (Ctrl+Z to undo)"));
        }
    }
    /// Starts reversing the selected main video clip on a background thread.
    fn start_reverse(&mut self) {
        let Some(at) = self.selected else { return };
        let Some(c) = self.project.track.clips.get(at).cloned() else { return };
        let Some(m) = self.project.find(c.media).cloned() else { return };
        if m.still || m.missing || self.reversing.is_some() { return; }
        let Some(base) = &self.folder else { return };
        let dir = format!("{}\\reverse", base);
        let _ = std::fs::create_dir_all(&dir);
        let dst = format!("{}\\rev_{}_{}.mp4", dir, c.id, recent::now_secs());
        self.player.set_playing(false);
        self.stop_lights();
        self.reversing = Some((at, c.id, Reverse::start(m.path, c.from, c.span(), dst)));
        self.dialog = Dialog::Reversing;
    }
    fn start_record(&mut self) {
        if self.project.track.clips.is_empty() { self.say(tr("Hãy thêm video vào timeline trước khi ghi âm", "Add a video to the timeline before recording")); return; }
        let Some(base) = &self.folder else { return };
        let dir = format!("{}\\recordings", base);
        let _ = std::fs::create_dir_all(&dir);
        let path = format!("{}\\rec_{}.wav", dir, recent::now_secs());
        self.player.set_playing(false);
        if platform::rec_start(&path) {
            self.recording = Some((path, to_grid(self.playhead()), Instant::now()));
        } else {
            self.say(&format!("{}: {}", tr("Không mở được micro", "Could not open microphone"), platform::last_error()));
        }
    }
    fn stop_record(&mut self) {
        let Some((path, at, _)) = self.recording.take() else { return };
        platform::rec_stop();
        if std::fs::metadata(&path).map(|m| m.len() > 44).unwrap_or(false) {
            self.look(&path, After::Music { time: at });
            self.say(tr("Đã ghi âm và chèn vào timeline", "Recorded voiceover added to timeline"));
        }
    }
    fn add_music(&mut self, media: u32, time: i64) {
        match self.project.insert_music(media, to_grid(time)) {
            Some(id) => { self.pick(None, Some(id), None); }
            None => self.say(if self.project.track.clips.is_empty() { tr("Thêm video trước, rồi đặt nhạc bên dưới", "Add a video first, then put music below it") } else { tr("Không còn chỗ cho nhạc ở đây", "There is no room for the music here") }),
        }
    }
    fn add_layer(&mut self, media: u32, time: i64, lane: u32) {
        match self.project.insert_layer(media, to_grid(time.max(0)), lane) {
            Some(id) => {
                self.pick_layer(id);
                self.player.set_playing(false);
                let ((start, len), now) = (self.when(id), self.playhead());
                self.reload(if now >= start && now < start + len { now } else { start });
            }
            None => self.say(tr("Không còn chỗ cho lớp đè ở đây", "There is no room for a layer here")),
        }
    }
    fn is_picked(&self, p: Pick) -> bool { self.multi.contains(&p) }
    fn toggle_pick(&mut self, p: Pick) {
        // Promote current primary selection into `multi` on first Ctrl+Click.
        if self.multi.is_empty() {
            if let Some(at) = self.selected { if let Some(c) = self.project.track.clips.get(at) { self.multi.push(Pick::Clip(c.id)); } }
            if let Some(id) = self.layer { self.multi.push(Pick::Layer(id)); }
            if let Some(id) = self.sound { self.multi.push(Pick::Sound(id)); }
            if let Some(id) = self.title { self.multi.push(Pick::Title(id)); }
        }
        if let Some(i) = self.multi.iter().position(|x| *x == p) { self.multi.remove(i); } else { self.multi.push(p); }
        let n = self.multi.len();
        if n > 1 { self.say(&format!("{} {}", n, tr("mục đã chọn (Delete xóa, Ctrl+C chép)", "items selected (Delete to remove, Ctrl+C to copy)"))); }
    }
    fn selected_items(&self) -> Vec<Copied> {
        let mut out = Vec::new();
        if !self.multi.is_empty() {
            for &p in self.multi.iter() {
                match p {
                    Pick::Clip(id) => if let Some(at) = self.clip_at(id) { out.push(Copied::Clip(self.project.track.clips[at].clone())); }
                    Pick::Layer(id) => if let Some(at) = self.project.track.layer(id) { out.push(Copied::Layer(self.project.track.layers[at].clone())); }
                    Pick::Sound(id) => if let Some(at) = self.project.track.sound(id) { out.push(Copied::Sound(self.project.track.music[at])); }
                    Pick::Title(id) => if let Some(at) = self.project.track.title(id) { out.push(Copied::Title(self.project.track.titles[at].clone())); }
                }
            }
            return out;
        }
        if let Some(at) = self.selected { if let Some(c) = self.project.track.clips.get(at) { out.push(Copied::Clip(c.clone())); } }
        else if let Some(l) = self.chosen_layer() { out.push(Copied::Layer(l)); }
        else if let Some(s) = self.chosen_sound() { out.push(Copied::Sound(s)); }
        else if let Some(t) = self.chosen_title() { out.push(Copied::Title(t)); }
        out
    }
    fn copy(&mut self) {
        let items = self.selected_items();
        if items.is_empty() { return; }
        let n = items.len();
        self.copied = items;
        self.say(&format!("{} {} {}", tr("Đã chép", "Copied"), n, tr("mục (Ctrl+V để dán)", "item(s) (Ctrl+V to paste)")));
    }
    fn paste(&mut self) {
        if self.copied.is_empty() { return; }
        let items = self.copied.clone();
        self.paste_items(&items, to_grid(self.playhead()), false);
    }
    fn duplicate(&mut self) {
        let items = self.selected_items();
        if items.is_empty() { return; }
        let t = to_grid(self.playhead());
        self.paste_items(&items, t, true);
    }
    fn paste_items(&mut self, items: &[Copied], at_time: i64, dup: bool) {
        let mut edits: Vec<Edit> = Vec::new();
        let mut slot = if dup && items.len() == 1 {
            match &items[0] { Copied::Clip(c) => self.clip_at(c.id).map(|i| i + 1).unwrap_or_else(|| self.project.track.clips.len()), _ => self.project.track.slot(at_time) }
        } else { self.project.track.slot(at_time) };
        let mut temp_layers = self.project.track.layers.clone();
        let mut temp_titles = self.project.track.titles.clone();
        let mut temp_music = self.project.track.music.clone();
        let mut last_clip: Option<usize> = None;
        let mut last_layer: Option<u32> = None;
        let mut last_sound: Option<u32> = None;
        let mut last_title: Option<u32> = None;
        for item in items {
            match item {
                Copied::Clip(c) => {
                    let mut nc = c.clone();
                    nc.id = self.project.id();
                    nc.join = None;
                    edits.push(Edit::Insert { at: slot, clip: nc });
                    last_clip = Some(slot);
                    slot += 1;
                }
                Copied::Layer(l) => {
                    let mut nl = l.clone();
                    nl.clip.id = self.project.id();
                    let want = if dup { l.end() } else { at_time };
                    let lane_items: Vec<Layer> = temp_layers.iter().filter(|x| x.lane == nl.lane).cloned().collect();
                    nl.start = room(&lane_items, want, nl.clip.len, 0);
                    temp_layers.push(nl.clone());
                    last_layer = Some(nl.clip.id);
                    edits.push(Edit::AddLayer { layer: nl });
                }
                Copied::Sound(s) => {
                    let mut ns = *s;
                    ns.id = self.project.id();
                    let want = if dup { s.end() } else { at_time };
                    let lane_items: Vec<Sound> = temp_music.iter().filter(|x| x.lane == ns.lane).copied().collect();
                    ns.start = room(&lane_items, want, ns.len, 0);
                    temp_music.push(ns);
                    last_sound = Some(ns.id);
                    edits.push(Edit::AddSound { sound: ns });
                }
                Copied::Title(t) => {
                    let mut nt = t.clone();
                    nt.id = self.project.id();
                    let want = if dup { t.end() } else { at_time };
                    let lane_items: Vec<Title> = temp_titles.iter().filter(|x| x.lane == nt.lane).cloned().collect();
                    nt.start = room(&lane_items, want, nt.len, 0);
                    temp_titles.push(nt.clone());
                    last_title = Some(nt.id);
                    edits.push(Edit::AddTitle { title: nt });
                }
            }
        }
        if edits.is_empty() { return; }
        let edit = if edits.len() == 1 { edits.pop().unwrap() } else { Edit::Batch(edits) };
        if self.project.run(edit) {
            if let Some(i) = last_clip { self.pick(Some(i), None, None); }
            else if let Some(id) = last_layer { self.pick_layer(id); }
            else if let Some(id) = last_sound { self.pick(None, Some(id), None); }
            else if let Some(id) = last_title { self.pick(None, None, Some(id)); }
            self.say(if dup { tr("Đã nhân đôi", "Duplicated") } else { tr("Đã dán", "Pasted") });
        }
    }
    fn pick_layer(&mut self, id: u32) {
        let side = if self.side == Side::Crop || self.side == Side::Curve { Side::Picture } else { self.side };
        self.pick(None, None, None);
        self.layer = Some(id);
        self.side = side;
    }
    fn pick(&mut self, clip: Option<usize>, sound: Option<u32>, title: Option<u32>) { self.selected = clip; self.layer = None; self.sound = sound; self.title = title; self.multi.clear(); self.join = None; self.key = None; self.side = match (clip, self.side) { (None, _) => Side::Files, (_, Side::Crop | Side::Curve) => Side::Picture, (_, s) => s }; }
    fn chosen_title(&self) -> Option<Title> { Some(self.title_now(self.project.track.title(self.title?)?)) }
    /// A title as it is to be shown, with what is being done to it.
    fn title_now(&self, at: usize) -> Title {
        let mut t = self.project.track.titles[at].clone();
        if let Some(y) = &self.typing { if y.id == t.id { t.text = y.text.clone(); } }
        match self.drag {
            Drag::Title { id, now, lane, .. } if id == t.id => { t.start = now.0; t.len = now.1; t.lane = lane; }
            Drag::Place { id, now, .. } if id == t.id => { t.x = now.0; t.y = now.1; }
            Drag::Size { now } if self.title == Some(t.id) => t.size = now,
            Drag::TitleSlider { which, now } if self.title == Some(t.id) => match which { 0 => t.stroke_width = now, 1 => t.shadow = now, _ => t.bg_alpha = now },
            Drag::TitleAnimLen { group, now } if self.title == Some(t.id) => {
                if let Some(a) = t.anim(group) { t = t.with_anim(group, Some(Anim { len: now, ..a })); }
            }
            _ => {}
        }
        t
    }
    /// How many lanes of titles are shown: those in use, and one more while a title goes up or down.
    fn lanes(&self) -> u32 {
        let used = match self.project.track.titles.last() { Some(t) => t.lane + 1, None => 1 };
        match self.drag { Drag::Title { sideways: false, .. } if used < LANES => used + 1, _ => used }
    }
    /// How many audio lanes are shown (at least 1, up to SOUNDS).
    fn sound_lanes(&self) -> u32 {
        self.project.track.music.iter().map(|s| s.lane + 1).max().unwrap_or(1)
    }
    /// How high the timeline is, before the display's scale.
    fn foot(&self) -> f32 {
        let (t, l) = self.steps();
        let extra_s = (self.sound_lanes() - 1) as f32 * 36.0;
        FOOT - LANE + self.lanes() as f32 * t + self.layer_lanes() as f32 * l + extra_s
    }
    /// From one lane of titles to the next, and of layers.
    fn steps(&self) -> (f32, f32) {
        let roomy = ROOM + FOOT + (self.lanes() - 1) as f32 * LANE + self.layer_lanes() as f32 * LAYER;
        if self.canvas.h / self.canvas.k >= roomy { (LANE, LAYER) } else { (22.0, 28.0) }
    }
    /// How many lanes of layers are shown: those in use, and one more while something may go there.
    fn layer_lanes(&self) -> u32 {
        let t = &self.project.track;
        let used = match t.layers.last() { Some(l) => l.lane + 1, None => 0 };
        let more = match self.drag {
            Drag::Layer { sideways: false, .. } => true,
            Drag::Media { id, moved: true, .. } => !t.clips.is_empty() && self.project.find(id).is_some_and(|m| m.w > 0),
            _ => false,
        };
        if more && used < LAYERS { used + 1 } else { used }
    }
    fn layer_row(&self, lane: u32) -> Rect {
        let (k, step) = (self.canvas.k, self.steps().1);
        Rect::new(0.0, self.canvas.h - (FOOT - ABOVE + step - 6.0 + lane as f32 * step) * k, self.canvas.w, (step - 6.0) * k)
    }
    fn title_row(&self, lane: u32) -> Rect {
        let (k, (step, layer)) = (self.canvas.k, self.steps());
        Rect::new(0.0, self.canvas.h - (FOOT - ABOVE + step - 2.0 + lane as f32 * step + self.layer_lanes() as f32 * layer) * k, self.canvas.w, (step - 2.0) * k)
    }
    /// The lane of layers that the mouse is on, or the highest if it is over that.
    fn over_lane(&self) -> Option<u32> {
        let (n, k) = (self.layer_lanes(), self.canvas.k);
        let up = self.canvas.h - (FOOT - ABOVE - 3.0) * k - self.canvas.my;
        if n == 0 || up < 0.0 || self.canvas.my < self.canvas.h - self.foot() * k { return None; }
        Some(((up / (self.steps().1 * k)) as u32).min(n - 1))
    }
    /// A layer as it would be, with what is being done to it.
    fn layer_now(&self, at: usize) -> Layer {
        let l = &self.project.track.layers[at];
        match &self.drag { Drag::Layer { now, .. } if now.clip.id == l.clip.id => now.clone(), _ => l.clone() }
    }
    fn add_title(&mut self) {
        let t = to_grid(self.playhead());
        match self.project.insert_title(tr("Nhập chữ", "Your title"), t) {
            Some(id) => {
                self.pick(None, None, Some(id));
                self.player.set_playing(false);
                // Cuts are on a grid, and it may have gone after the one that is on now.
                let start = self.project.track.titles[self.project.track.title(id).unwrap()].start;
                self.player.seek(to_100ns(start));
                self.type_into(id);
                if let Some(y) = &mut self.typing { y.all = true; }
            }
            None => self.say(if self.project.track.clips.is_empty() { tr("Thêm video trước, rồi đặt chữ lên", "Add a video first, then put a title on it") } else { tr("Không còn chỗ cho chữ ở đây", "There is no room for a title here") }),
        }
    }
    fn type_into(&mut self, id: u32) {
        if let Some(at) = self.project.track.title(id) {
            let text = self.project.track.titles[at].text.clone();
            self.typing = Some(Typing { id, caret: text.len(), text, all: false, half: 0 });
        }
    }
    fn end_typing(&mut self) {
        let y = match self.typing.take() { Some(y) => y, None => return };
        let at = match self.project.track.title(y.id) { Some(i) => i, None => return };
        let old = self.project.track.titles[at].clone();
        if !y.text.trim().is_empty() { self.project.run(Edit::SetTitle { title: Title { text: y.text, ..old } }); }
        else { self.project.run(Edit::DeleteTitle { id: y.id }); self.title = None; }
    }
    /// A letter from the keyboard or an input method, which also sends its backspaces this way.
    fn letter(&mut self, code: u32) {
        let y = match &mut self.typing { Some(y) => y, None => return };
        if code == 8 {
            if y.all { y.text.clear(); y.caret = 0; y.all = false; }
            else if let Some(c) = y.text[..y.caret].chars().next_back() { y.caret -= c.len_utf8(); y.text.remove(y.caret); }
            return;
        }
        if code >= 0xD800 && code < 0xDC00 { y.half = code; return; }
        let code = if code >= 0xDC00 && code < 0xE000 && y.half != 0 { 0x1_0000 + ((y.half - 0xD800) << 10) + (code - 0xDC00) } else { code };
        y.half = 0;
        if code == 13 { self.write("\n"); }
        else if code >= 32 && code != 127 { if let Some(c) = char::from_u32(code) { let mut s = String::new(); s.push(c); self.write(&s); } }
    }
    fn write(&mut self, s: &str) {
        let y = match &mut self.typing { Some(y) => y, None => return };
        if y.all { y.text.clear(); y.caret = 0; y.all = false; }
        for c in s.chars() {
            if (c as u32) < 32 && c != '\n' || y.text.len() + c.len_utf8() > MAX_TITLE { continue; }
            y.text.insert(y.caret, c);
            y.caret += c.len_utf8();
        }
    }
    /// Keys that mean something else while writing. Returns whether this was one.
    fn typing_key(&mut self, code: u32, ctrl: bool, shift: bool) -> bool {
        if ctrl && code == 0x56 || shift && code == 0x2D { let s = platform::clipboard(); self.write(&s); return true; }
        let lines = self.field_lines();
        let y = match &mut self.typing { Some(y) => y, None => return false };
        if ctrl && code == 0x41 { y.all = true; return true; }
        if ctrl && code != 0x11 || code == 0x1B { self.end_typing(); return code == 0x1B; }
        let end = y.text.len();
        if code == 0x2E && !y.all && y.caret < end { y.text.remove(y.caret); return true; }
        if code == 0x2E && y.all { y.text.clear(); y.caret = 0; }
        let to = match code {
            0x25 => { let n = match y.text[..y.caret].chars().next_back() { Some(c) => c.len_utf8(), None => 0 }; if y.all { 0 } else { y.caret - n } }
            0x27 => { let n = match y.text[y.caret..].chars().next() { Some(c) => c.len_utf8(), None => 0 }; if y.all { end } else { y.caret + n } }
            0x24 => 0,
            0x23 => end,
            0x26 | 0x28 => { let (x, top, h) = lines.caret(y.caret); lines.index(x, if code == 0x26 { top - h / 2.0 } else { top + h * 1.5 }) }
            _ => return true,
        };
        y.caret = to;
        y.all = false;
        true
    }
    fn mute(&mut self) {
        if let Some(s) = self.chosen_sound() { self.project.run(Edit::SetSound { sound: Sound { muted: !s.muted, ..s } }); }
        if let Some(at) = self.selected {
            let muted = !self.project.track.clips[at].muted;
            self.project.run(Edit::SetMuted { at, muted });
        }
        if let Some(l) = self.chosen_layer() { self.project.run(Edit::SetLayer { layer: Layer { clip: Clip { muted: !l.clip.muted, ..l.clip }, start: l.start, lane: l.lane } }); }
    }
    fn history(&mut self, back: bool) {
        self.end_drag(false);
        let label = self.project.history.next(back).map(|e| edit_name(e, back));
        let done = if back { self.project.undo() } else { self.project.redo() };
        if !done { return; }
        // The clip that is being worked on stays selected, if it is still there; it may have another place.
        let (id, side) = (self.chosen(), self.side);
        self.pick(None, None, None);
        if let Some(name) = label {
            self.say(&format!("{}: {}", if back { tr("Đã hoàn tác", "Undone") } else { tr("Đã làm lại", "Redone") }, name));
        } else {
            self.toast = None;
        }
        if let Some(id) = id {
            if let Some(at) = self.clip_at(id) { self.selected = Some(at); self.side = side; } else if self.project.track.layer(id).is_some() { self.layer = Some(id); self.side = side; }
        }
    }
    fn select_all(&mut self) {
        if self.project.track.clips.is_empty() { return; }
        self.pick(None, None, None);
        self.multi = self.project.track.clips.iter().map(|c| Pick::Clip(c.id)).collect();
        self.selected = Some(0);
        let n = self.multi.len();
        self.say(&format!("{} {} clip", tr("Đã chọn", "Selected"), n));
    }
    fn jump_cut(&mut self, forward: bool) {
        let mut cuts = Vec::with_capacity(self.project.track.clips.len() + 1);
        let mut edge = 0i64;
        cuts.push(0);
        for c in self.project.track.clips.iter() { edge += c.len; cuts.push(edge); }
        let now = self.playhead();
        let eps = GRID / 2;
        let target = if forward {
            cuts.into_iter().find(|&t| t > now + eps)
        } else {
            cuts.into_iter().rev().find(|&t| t < now - eps)
        };
        if let Some(t) = target { self.player.seek(to_100ns(t)); }
    }
    fn add_marker(&mut self) {
        let now_100ns = self.player.now();
        let next_n = self.markers.items().len() + 1;
        let label = format!("{} #{}", tr("Mốc", "Marker"), next_n);
        if let Some(_id) = self.markers.add(now_100ns, ACCENT, label) {
            self.say(&format!("{} #{}", tr("Đã thêm mốc", "Added marker"), next_n));
        } else {
            self.say(tr("Đã đạt giới hạn mốc thời gian", "Maximum number of markers reached"));
        }
    }
    fn export_chapters_toast(&mut self) {
        let text = self.markers.export_chapters();
        if text.is_empty() {
            self.say(tr("Chưa có mốc thời gian (nhấn M)", "No markers yet (press M)"));
            return;
        }
        let count = text.lines().count();
        let first = text.lines().next().unwrap_or("");
        self.say(&format!("{} {}: {}", tr("Xuất chương", "Chapters"), count, first));
    }
    fn reset_pro(&mut self) {
        if let Some(c) = self.chosen_clip() {
            if self.project.clip_pro(c.id).is_some_and(|p| !p.is_default()) {
                self.project.set_clip_pro(c.id, ClipPro::default());
                self.say(tr("Đã đặt lại thiết lập Pro", "Reset Pro settings"));
            }
        }
    }
    fn set_speed(&mut self, at: usize, speed: u32) {
        let (now, start) = (self.playhead(), self.project.track.start(at));
        let old = self.project.track.clips[at].clone();
        if old.speed == speed { return; }
        if self.still(&old) { return; }
        if !self.project.set_speed(at, speed) { self.say(tr("Clip này quá ngắn để chạy nhanh như vậy", "This clip is too short to run that fast")); return; }
        let len = self.project.track.clips[at].len;
        // The picture on the screen stays.
        self.reload(if now <= start { now } else if now >= start + old.len { now - old.len + len }
            else { start + lasting(span(now - start, old.speed), speed) });
    }
    fn chosen_layer(&self) -> Option<Layer> { let at = self.project.track.layer(self.layer?)?; Some(self.project.track.layers[at].clone()) }
    /// Whether a clip is of a picture, which has neither a speed nor a sound.
    fn still(&self, c: &Clip) -> bool { self.project.find(c.media).is_some_and(|m| m.still) }
    fn say(&mut self, s: &str) { self.toast = Some((String::from(s), Instant::now())); }
    fn fit(&mut self) {
        let seconds = self.project.track.duration() as f32 / TICKS as f32;
        let (w, _, k) = platform::window_size();
        if seconds > 0.0 { self.zoom = limit((w / k - 48.0) / seconds, 0.2, 200.0); }
        self.scroll = 0.0;
    }

    // ---- Events

    /// Whether the program should keep running without waiting for an event, and otherwise how long to wait.
    pub fn wait(&self) -> u32 {
        if self.player.playing() { 0 } else if self.export.is_some() || self.captions.is_some() || self.reversing.is_some() || self.toast.is_some() { 100 } else if self.changed.is_some() { 500 } else { 60_000 }
    }
    pub fn event(&mut self, e: &Event) {
        self.canvas.ctrl = e.mods & 1 == 1;
        self.canvas.alt = e.mods & 4 == 4;
        self.canvas.double_click = false;
        if e.kind == platform::DOWN {
            let now = Instant::now();
            if let Some((t, lx, ly)) = self.last_click {
                if now.duration_since(t).as_millis() < 350 && (e.x as f32 - lx).abs() < 6.0 * self.canvas.k && (e.y as f32 - ly).abs() < 6.0 * self.canvas.k {
                    self.canvas.double_click = true;
                    self.last_click = None;
                } else {
                    self.last_click = Some((now, e.x as f32, e.y as f32));
                }
            } else {
                self.last_click = Some((now, e.x as f32, e.y as f32));
            }
        }
        if e.kind == platform::CLOSE {
            if self.export.is_some() && !platform::ask(tr("Đang xuất video. Dừng xuất và thoát?", "A video is being exported. Stop it and quit?")) { return; }
            self.export = None;
            if self.captions.take().is_some() { self.dialog = Dialog::None; }
            self.end_typing();
            if self.may_leave() { self.clear_recovery(); self.quit = true; }
            return;
        }
        if e.kind == platform::MOVE || e.kind == platform::DOWN || e.kind == platform::UP || e.kind == platform::WHEEL || e.kind == platform::DROP || e.kind == platform::RDOWN {
            self.canvas.mx = e.x as f32;
            self.canvas.my = e.y as f32;
        }
        if e.kind == platform::RDOWN && self.screen == Screen::Editor && self.dialog == Dialog::None {
            self.shortcuts = false;
            self.end_typing();
            self.ctx_menu = Some((e.x as f32, e.y as f32));
            self.frame();
            return;
        }
        if e.kind == platform::DROP {
            let mut all = Vec::new();
            while let Some(p) = platform::take_drop() { all.push(p); }
            if self.screen != Screen::Editor {
                if !all.is_empty() { self.screen = Screen::Editor; self.add_files(all, None, 0); }
                return;
            }
            if self.dialog == Dialog::None {
                let time = self.time_at(self.canvas.mx);
                let at = if self.canvas.my > self.canvas.h - self.foot() * self.canvas.k { Some(self.project.track.slot(time)) } else { None };
                match self.over_lane() {
                    Some(lane) if !all.iter().any(|p| p.to_lowercase().ends_with(".flicky")) => { for p in all.iter() { self.look(p, After::Layer { time, lane }); } }
                    _ => self.add_files(all, at, time),
                }
            }
        }
        if self.screen == Screen::Intro {
            if e.kind == platform::DOWN || e.kind == platform::KEY { self.screen = Screen::Home; }
            return;
        }
        if self.screen == Screen::Home {
            if e.kind == platform::KEY && self.canvas.ctrl && e.code == 0x4F { self.choose_project(); return; }
            self.canvas.pressed = e.kind == platform::DOWN;
            self.canvas.released = e.kind == platform::UP;
            if self.canvas.pressed { self.canvas.held = true; }
            if self.canvas.released { self.canvas.held = false; }
            self.canvas.wheel = if e.kind == platform::WHEEL { e.wheel } else { 0.0 };
            self.frame();
            self.canvas.pressed = false;
            self.canvas.released = false;
            self.canvas.wheel = 0.0;
            return;
        }
        if e.kind == platform::DOWN && !self.field.has(self.canvas.mx, self.canvas.my) { self.end_typing(); }
        if e.kind == platform::KEY { self.key(e.code, e.mods); }
        if e.kind == platform::CHAR && (e.mods & 1 == 0 || e.mods & 4 == 4) { self.letter(e.code); } // some layouts write with Ctrl+Alt
        self.canvas.pressed = e.kind == platform::DOWN;
        self.canvas.released = e.kind == platform::UP;
        if self.canvas.pressed { self.canvas.held = true; }
        if self.canvas.released { self.canvas.held = false; }
        self.canvas.wheel = if e.kind == platform::WHEEL { e.wheel } else { 0.0 };
        self.frame();
        self.canvas.pressed = false;
        self.canvas.released = false;
        self.canvas.wheel = 0.0;
    }
    fn key(&mut self, code: u32, mods: u32) {
        let ctrl = mods & 1 == 1;
        let shift = mods & 2 == 2;
        if self.typing.is_some() && self.typing_key(code, ctrl && mods & 4 == 0, shift) { return; }
        if self.ctx_menu.is_some() {
            if code == 0x1B { self.ctx_menu = None; return; }
        }
        if self.shortcuts {
            if code == 0x1B || code == 0x70 || (code == 0xBF && shift) { self.shortcuts = false; }
            return;
        }
        if self.dialog != Dialog::None {
            if code == 0x1B && self.dialog == Dialog::Options { self.dialog = Dialog::None; self.export_bit_drag = false; }
            if (code == 0x1B || code == 0x0D) && self.dialog == Dialog::ExportDone { self.dialog = Dialog::None; self.export_done = None; }
            if code == 0x1B { if let Some(c) = &self.captions { c.cancel(); } }
            return;
        }
        if let Drag::None = self.drag {} else if code != 0x1B { return; } // finish the drag first
        match (ctrl, code) {
            (false, 0x1B) => self.end_drag(false),
            (false, 0x20) => self.player.toggle(),
            (false, 0x25) => self.player.step(false),
            (false, 0x27) => self.player.step(true),
            (false, 0x24) => self.player.seek(0),
            (false, 0x23) => self.player.seek(self.player.duration()),
            (false, 0x2E) | (false, 0x08) => self.delete(),
            (false, 0x4D) if shift => self.mute(),
            (false, 0x4D) => self.add_marker(),
            (false, 0x46) => self.fit(),
            (false, 0xBB) | (false, 0x6B) => self.zoom_at(self.canvas.w / 2.0, 1.4),
            (false, 0xBD) | (false, 0x6D) => self.zoom_at(self.canvas.w / 2.0, 1.0 / 1.4),
            (false, 0xDB) => self.jump_cut(false),
            (false, 0xDD) => self.jump_cut(true),
            (false, 0x70) => self.shortcuts = true,
            (false, 0xBF) if shift => self.shortcuts = true,
            (true, 0x41) => self.select_all(),
            (true, 0x42) => self.split(),
            (true, 0x43) => self.copy(),
            (true, 0x56) => self.paste(),
            (true, 0x44) => self.duplicate(),
            (true, 0x5A) => self.history(!shift),
            (true, 0x59) => self.history(false),
            (true, 0x53) => { self.save(shift); }
            (true, 0x4F) => self.choose_project(),
            (true, 0x4E) => { if self.may_leave() { self.take(Project::new(), None); self.clear_recovery(); } }
            (true, 0x49) => { let all = platform::open_videos(); self.add_files(all, None, 0); }
            (true, 0x45) => self.options(),
            _ => {}
        }
    }
    fn choose_project(&mut self) { if self.may_leave() { if let Some(p) = platform::open_project() { self.open(&p); } } }
    fn options(&mut self) {
        if self.project.track.clips.is_empty() { self.say(tr("Timeline đang trống", "The timeline is empty")); return; }
        for c in self.project.track.clips.iter() {
            if let Some(m) = self.project.find(c.media) { if m.missing { self.say(tr("Có clip bị thiếu file. Hãy tìm lại file trước khi xuất", "The file of a clip is missing. Find it before you export")); return; } }
        }
        for c in self.project.track.music.iter() {
            if let Some(m) = self.project.find(c.media) { if m.missing { self.say(tr("Có đoạn nhạc bị thiếu file. Hãy tìm lại file trước khi xuất", "The file of some music is missing. Find it before you export")); return; } }
        }
        self.player.set_playing(false);
        self.export_caps = platform::export_caps();
        self.export_bit_drag = false;
        self.export_done = None;
        let hevc_ok = (self.export_caps & (platform::CAP_HEVC_HW | platform::CAP_HEVC_SW)) != 0;
        if !hevc_ok && matches!(self.export_opts.mode, ExportMode::Video(VideoCodec::Hevc)) {
            self.export_opts.mode = ExportMode::Video(VideoCodec::H264);
        }
        let mp3_ok = (self.export_caps & platform::CAP_MP3_ENC) != 0;
        if !mp3_ok && matches!(self.export_opts.mode, ExportMode::AudioOnly(AudioFormat::Mp3)) {
            self.export_opts.mode = ExportMode::AudioOnly(AudioFormat::M4a);
        }
        self.shape();
        self.dialog = Dialog::Options;
    }
    /// Turns the exported picture the way the project's frame is, preserving 720p/1080p/4K tier.
    fn shape(&mut self) {
        let res = size_res(self.size);
        let (w, h) = self.project.aspect().size_for(res);
        self.size.w = w;
        self.size.h = h;
    }
    fn start_export(&mut self) {
        let ext = export_ext(self.export_opts.mode);
        let mut path = match platform::save_dialog(platform::MP4, &format!("{}.{}", self.name(), ext)) { Some(p) => p, None => return };
        if !matches!(self.export_opts.mode, ExportMode::Video(_)) {
            let lower = path.to_lowercase();
            let want = format!(".{}", ext);
            if !lower.ends_with(&want) {
                if lower.ends_with(".mp4") { path.truncate(path.len() - 4); }
                path.push_str(&want);
            }
        }
        for m in self.project.media.iter() {
            if m.path.to_lowercase() == path.to_lowercase() { platform::tell(tr("Đây là một file đang dùng trong project. Hãy chọn tên khác.", "The project uses this file. Please choose another name.")); return; }
        }
        self.export_bit_drag = false;
        self.export_to(&path);
    }
    pub fn export_to(&mut self, path: &str) {
        self.shape();
        self.stop_lights(); // there is only one encoder
        self.export_done = None;
        self.export = Some(Export::start_pro(plan(&self.project), music(&self.project), captions(&self.project), path, self.size, self.export_opts));
        self.dialog = Dialog::Exporting;
    }
    /// Makes captions from what the clips say, or if they are silent, from what the music does: it may be a voice.
    fn caption(&mut self) {
        let folder = match &self.folder { Some(f) => f.clone(), None => return };
        let all = plan(&self.project);
        let heard = |s: &Vec<crate::sequence::Segment>| s.iter().any(|s| s.sound && s.gain > 0.0);
        let clips = all.runs.iter().any(|r| heard(r));
        let music = music(&self.project);
        if !clips && !music.iter().any(|m| heard(m)) { self.say(tr("Timeline không có tiếng nào để nghe", "The timeline has no sound to listen to")); return; }
        let old = self.project.captions();
        self.replacing = old > 0 && match platform::ask_or_cancel(&if crate::lang::is_english() {
            format!("The timeline already has {} automatic captions. Replace them with new ones?\n\nYes: replace them, also those that you have edited.\nNo: keep them and add the new ones on another lane.\n\nTitles that you added yourself are always kept.", old)
        } else {
            format!("Timeline đã có {} dòng phụ đề tự động. Thay bằng bộ mới?\n\nCó (Yes): thay bộ cũ, kể cả những dòng bạn đã sửa.\nKhông (No): giữ bộ cũ, thêm bộ mới ở đường chữ khác.\n\nChữ bạn tự thêm luôn được giữ.", old)
        }) { Some(yes) => yes, None => return };
        if !caption::there(&folder) {
            let s = format!("{} {} MB {}", tr("Phụ đề tự động nghe tiếng Việt ngay trên máy này, không gửi âm thanh đi đâu.\n\nLần đầu cần tải", "Automatic captions are for Vietnamese speech. It is recognized on this PC, and no sound is sent anywhere.\n\nThe first time,"), caption::SIZE,
                tr("bộ nhận dạng giọng nói từ GitHub. Tải bây giờ?", "of speech recognition must be downloaded from GitHub. Download it now?"));
            if !platform::ask(&s) { return; }
        }
        self.player.set_playing(false);
        self.captions = Some(Captions::start(&folder, all, if clips { empty_music() } else { music }, self.project.track.duration()));
        self.dialog = Dialog::Captions;
    }
    pub fn captioning(&self) -> bool { self.captions.is_some() }
    pub fn exporting(&self) -> bool { self.export.is_some() }
    pub fn loading(&self) -> bool { self.loader.busy() || !self.waiting.is_empty() }

    /// What time has to do with: answers from other threads, saving for recovery, the export's end. Returns whether
    /// the picture is out of date.
    pub fn tick(&mut self) -> bool {
        let mut dirty = false;
        // An answer may insert a clip, and a drag holds the index of one.
        if let Drag::None = self.drag { if self.loader.busy() { self.answers(); dirty = true; } }
        if self.project.played != self.loaded {
            if let Drag::Trim { .. } | Drag::Layer { .. } = self.drag {} else { let t = self.playhead(); self.reload(t); dirty = true; }
        }
        if self.lighten() { dirty = true; }
        for s in self.project.track.music.iter() {
            let id = s.media;
            if self.waves.iter().any(|w| w.media == id) { continue; }
            self.waves.push(Wave { media: id, peaks: Vec::new(), beats: Vec::new() });
            if let Some(m) = self.project.find(id) { if !m.missing { self.loader.ask(Job::Wave { media: id, path: m.path.clone() }); } }
        }
        if self.project.revision != self.recovered {
            self.recovered = self.project.revision;
            self.changed = Some(Instant::now());
        }
        if let Some(t) = self.changed {
            if t.elapsed().as_secs() >= 2 {
                self.changed = None;
                if self.unsaved() {
                    if let Some(p) = &self.recovery {
                        let (path, text) = (p.clone(), self.project.write(""));
                        let lock = self.recovery_lock.clone();
                        let seq = self.recovery_gen.clone();
                        let mine = seq.fetch_add(1, Ordering::SeqCst) + 1;
                        std::thread::spawn(move || {
                            let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
                            if seq.load(Ordering::SeqCst) == mine {
                                let _ = write_whole(&path, &text);
                            }
                        });
                    }
                }
            }
        }
        if let Some((s, t)) = &self.toast { if t.elapsed().as_millis() > 2500.max(s.chars().count() as u128 * 70) { self.toast = None; dirty = true; } }
        let outcome = match &self.export { Some(e) => { dirty = true; e.outcome() } None => Outcome::Running };
        if outcome != Outcome::Running {
            let done_info = self.export.as_ref().map(|e| (e.out_path(), e.elapsed_ms(), e.codec_fallback()));
            self.export = None;
            match outcome {
                Outcome::Done => {
                    if let Some(info) = done_info {
                        self.export_done = Some(info);
                        self.dialog = Dialog::ExportDone;
                    } else {
                        self.dialog = Dialog::None;
                    }
                    self.say(tr("Đã xuất xong", "Export complete"));
                }
                Outcome::Cancelled => {
                    self.dialog = Dialog::None;
                    self.say(tr("Đã hủy xuất", "The export was cancelled"));
                }
                Outcome::Failed(why) => {
                    self.dialog = Dialog::None;
                    platform::tell(&format!("{}: {}", tr("Xuất không thành công", "The export failed"), why));
                }
                Outcome::Running => {}
            }
        }
        let outcome = match &self.captions { Some(c) => { dirty = true; c.outcome() } None => caption::Outcome::Running };
        if outcome != caption::Outcome::Running {
            self.captions = None;
            self.dialog = Dialog::None;
            match outcome {
                caption::Outcome::Done(words) => {
                    let n = self.project.insert_captions(&lines(&words, if self.project.tall() { 28 } else { 42 }), self.replacing);
                    let s = if n == 0 && !words.is_empty() { String::from(tr("Không còn đường chữ nào trống cho phụ đề", "There is no free lane for the captions")) }
                        else if n == 0 { String::from(tr("Không nghe thấy lời nói tiếng Việt nào", "No Vietnamese speech was heard")) }
                        else if self.replacing { format!("{} {}", n, tr("dòng phụ đề mới thay bộ cũ. Hãy đọc lại, máy có thể nghe nhầm. Ctrl+Z để lấy lại bộ cũ", "new captions replaced the old ones. Please read them, some words may be wrong. Ctrl+Z brings the old ones back")) }
                        else { format!("{} {}", n, tr("dòng phụ đề. Hãy đọc lại, máy có thể nghe nhầm. Ctrl+Z để bỏ hết", "captions. Please read them, some words may be wrong. Ctrl+Z removes them all")) };
                    self.say(&s);
                }
                caption::Outcome::Failed(why) => platform::tell(&format!("{}:\n{}", tr("Không làm được phụ đề", "Could not make captions"), why)),
                _ => self.say(tr("Đã hủy phụ đề", "The captions were cancelled")),
            }
        }
        let font_out = match &self.font_fetch { Some(f) => { dirty = true; f.outcome() } None => fonts::Outcome::Running };
        if font_out != fonts::Outcome::Running {
            self.font_fetch = None;
            match font_out {
                fonts::Outcome::Done(name) => {
                    if let Some(d) = &self.folder { fonts::load_local(d); }
                    self.sys_fonts.clear();
                    self.titles.clear();
                    if let Some(t) = self.chosen_title() { self.project.run(Edit::SetTitle { title: Title { font: name.clone(), ..t } }); }
                    self.say(&format!("{}: {}", tr("Đã tải phông", "Downloaded font"), name));
                }
                fonts::Outcome::Failed(why) => self.say(&why),
                fonts::Outcome::Running => {}
            }
        }
        let rev_out = match &self.reversing { Some((_, _, r)) => { dirty = true; r.outcome() } None => reverse::Outcome::Running };
        if rev_out != reverse::Outcome::Running {
            let (at, cid, _) = self.reversing.take().unwrap();
            self.dialog = Dialog::None;
            match rev_out {
                reverse::Outcome::Done { path, w, h, duration, audio } => {
                    if let Some(old) = self.project.track.clips.get(at).filter(|c| c.id == cid).cloned() {
                        let media = self.project.add_media(&path, duration, w, h, audio);
                        self.ask_pictures(self.project.media.iter().position(|x| x.id == media).unwrap());
                        let len = lasting(duration, old.speed).max(MIN_LEN);
                        let rev_clip = Clip { id: self.project.id(), media, from: 0, len, ..old };
                        if self.project.run(Edit::Batch(vec![Edit::Delete { at }, Edit::Insert { at, clip: rev_clip }])) {
                            self.pick(Some(at), None, None);
                            let t = self.project.track.start(at);
                            self.reload(t);
                            self.say(tr("Đã tạo clip tua ngược (Ctrl+Z về clip gốc)", "Created reversed clip (Ctrl+Z for original)"));
                        }
                    }
                }
                reverse::Outcome::Cancelled => self.say(tr("Đã hủy tua ngược", "Reverse cancelled")),
                reverse::Outcome::Failed(why) => platform::tell(&format!("{}: {}", tr("Không tua ngược được", "Could not reverse clip"), why)),
                reverse::Outcome::Running => {}
            }
        }
        let st_out = match &self.sticker_fetch { Some(f) => { dirty = true; f.outcome() } None => stickers::Outcome::Running };
        if st_out != stickers::Outcome::Running {
            self.sticker_fetch = None;
            match st_out {
                stickers::Outcome::Done(path) => { self.place_sticker_file(&path); }
                stickers::Outcome::Failed(why) => self.say(&why),
                stickers::Outcome::Running => {}
            }
        }
        let title = format!("{}{} - FlickyCut", self.name(), if self.unsaved() { "*" } else { "" });
        if title != self.heading { platform::set_title(&title); self.heading = title; }
        dirty
    }

    // ---- Layout

    fn x_of(&self, t: i64) -> f32 { (24.0 + (t as f64 / TICKS as f64) as f32 * self.zoom - self.scroll) * self.canvas.k }
    fn time_at(&self, x: f32) -> i64 { (((x / self.canvas.k - 24.0 + self.scroll) / self.zoom) as f64 * TICKS as f64) as i64 }

    pub fn frame(&mut self) {
        for t in self.fx_temps.drain(..) { platform::free_texture(t); }
        if self.logo_tex == 0 { self.logo_tex = platform::logo(256).unwrap_or(0); }
        self.canvas.begin();
        let (w, h, k) = (self.canvas.w, self.canvas.h, self.canvas.k);
        if w < 1.0 || h < 1.0 { return; }
        if self.screen == Screen::Intro { self.intro_screen(); self.canvas.end(); return; }
        if self.screen == Screen::Home { self.home_screen(); self.canvas.end(); return; }
        self.canvas.live = self.dialog == Dialog::None && !self.shortcuts && self.ctx_menu.is_none();
        self.canvas.quiet = self.typing.is_some();
        let bar = 44.0 * k;
        let foot = self.foot() * k;
        let side = 292.0 * k;
        self.preview(Rect::new(side, bar, w - side, h - bar - foot));
        self.field = Rect::new(0.0, 0.0, 0.0, 0.0);
        let panel = Rect::new(0.0, bar, side, h - bar - foot);
        if self.title.is_some() { self.title_panel(panel); } else if self.chosen_join().is_some() { self.join_panel(panel); } else if self.side == Side::Stickers { self.sticker_panel(panel); } else { match (self.chosen_clip(), self.side) { (Some(c), Side::Colors) => self.color_panel(panel, c), (Some(c), Side::Picture) => self.pose_panel(panel, c), (Some(c), Side::Crop) => self.crop_panel(panel, c), (Some(c), Side::Curve) => self.curve_panel(panel, c), (Some(c), Side::Motion) => self.motion_panel(panel, c), (Some(c), Side::Effects) => self.fx_panel(panel, c), (Some(c), Side::Pro) => self.pro_panel(panel, c), _ => self.media(panel) } }
        self.timeline(Rect::new(0.0, h - foot, w, foot));
        self.top(Rect::new(0.0, 0.0, w, bar));
        self.dragged();
        if self.dialog != Dialog::None { self.toast = None; self.ctx_menu = None; self.dialogs(); }
        else if self.shortcuts { self.toast = None; self.ctx_menu = None; self.shortcuts_overlay(); }
        else if let Some((mx, my)) = self.ctx_menu { self.draw_ctx_menu(mx, my); }
        if let Some((s, started)) = &self.toast {
            let s = s.clone();
            let dur_ms = 2500.max(s.chars().count() as u128 * 70) as f32;
            let age_ms = started.elapsed().as_secs_f32() * 1000.0;
            let enter = self.canvas.anim_from(id_hash(&s, 0.0, 0.0) ^ 0x9911, 0.0, 1.0, 16.0);
            let exit = if age_ms > dur_ms - 260.0 { ((dur_ms - age_ms) / 260.0).clamp(0.0, 1.0) } else { 1.0 };
            let a = (enter * exit).clamp(0.0, 1.0);
            let tw = (self.canvas.width(&s, 13.5) + 34.0 * k).min(w - 32.0 * k);
            let slide = (1.0 - enter) * 10.0 * k + (1.0 - exit) * 6.0 * k;
            let r = Rect::new((w - tw) / 2.0, h - foot - 96.0 * k + slide, tw, 36.0 * k);
            self.canvas.toast_card(r, &s, 13.5, a, false);
        }
        // Subtle fade-in when entering the editor from Home.
        let fade = self.canvas.anim_from(0xED17_0001, 1.0, 0.0, 14.0);
        if fade > 0.01 { self.canvas.rect(Rect::new(0.0, 0.0, w, h), with_alpha(BACK, fade), 0.0); }
        self.canvas.end();
    }

    /// Fast, non-blocking 680 ms brand logo reveal; click or press any key to skip immediately.
    fn intro_screen(&mut self) {
        let (w, h, k) = (self.canvas.w, self.canvas.h, self.canvas.k);
        let t = self.intro_start.elapsed().as_secs_f32();
        let dur = 0.68f32;
        if t >= dur { self.screen = Screen::Home; self.home_screen(); return; }
        let p = ease_out((t / 0.42).min(1.0));
        let out = if t > 0.52 { 1.0 - (t - 0.52) / (dur - 0.52) } else { 1.0 };
        let alpha = (p * out).clamp(0.0, 1.0);
        let size = (86.0 + 18.0 * p) * k;
        let cx = w / 2.0;
        let cy = h / 2.0 - 26.0 * k;
        let glow = size * 1.48;
        self.canvas.rect(Rect::new(cx - glow / 2.0, cy - glow / 2.0, glow, glow), with_alpha(ACCENT, 0.10 * alpha), glow * 0.34);
        self.canvas.sprite(self.logo_tex, Rect::new(cx - size / 2.0, cy - size / 2.0, size, size), alpha);
        let title_a = ease_out(((t - 0.08) / 0.30).clamp(0.0, 1.0)) * out;
        let slide = (1.0 - ease_out(((t - 0.08) / 0.30).clamp(0.0, 1.0))) * 10.0 * k;
        self.canvas.centered("FlickyCut", 26.0, Rect::new(0.0, cy + size / 2.0 + 18.0 * k + slide, w, 34.0 * k), with_alpha(TEXT, title_a));
        self.canvas.centered(tr("Nhanh · Nhẹ · Mượt", "Fast · Light · Smooth"), 13.0, Rect::new(0.0, cy + size / 2.0 + 52.0 * k + slide, w, 20.0 * k), with_alpha(DIM, title_a * 0.85));
        let bar_w = 132.0 * k;
        let bar_y = cy + size / 2.0 + 84.0 * k;
        self.canvas.rect(Rect::new(cx - bar_w / 2.0, bar_y, bar_w, 3.0 * k), with_alpha(RAISED, out), 1.5 * k);
        self.canvas.rect(Rect::new(cx - bar_w / 2.0, bar_y, bar_w * (t / dur).clamp(0.0, 1.0), 3.0 * k), with_alpha(ACCENT, out), 1.5 * k);
    }

    /// Start Hub: create a new project (16:9, 9:16, import media, open .flicky) or resume recent projects.
    fn home_screen(&mut self) {
        let (w, h, k) = (self.canvas.w, self.canvas.h, self.canvas.k);
        let enter = self.canvas.anim_from(0x404E_0001, 0.0, 1.0, 12.0);
        let shift = (1.0 - enter) * 14.0 * k;
        let top_h = 56.0 * k;
        self.canvas.rect(Rect::new(0.0, 0.0, w, top_h), PANEL, 0.0);
        self.canvas.rect(Rect::new(0.0, top_h - 1.0, w, 1.0), BORDER, 0.0);
        self.canvas.sprite(self.logo_tex, Rect::new(20.0 * k, 12.0 * k, 32.0 * k, 32.0 * k), enter);
        self.canvas.label("FlickyCut", 18.0, 62.0 * k, top_h / 2.0, 160.0 * k, with_alpha(TEXT, enter));
        self.canvas.label(tr("Dựng video nhẹ & mượt", "Fast & lightweight video editor"), 12.0, 162.0 * k, top_h / 2.0 + 1.0 * k, 240.0 * k, with_alpha(DIM, enter));
        if self.canvas.button(Rect::new(w - 56.0 * k, 14.0 * k, 40.0 * k, 28.0 * k), tr("EN", "VI"), tr("Switch to English", "Chuyển sang tiếng Việt"), true, false) {
            lang::choose(!lang::is_english());
            if let Some(p) = &self.language { let _ = write_whole(p, tr("vi", "en")); }
        }

        let max_w = (w - 48.0 * k).min(920.0 * k);
        let ox = ((w - max_w) / 2.0).floor();
        let mut y = top_h + 28.0 * k + shift;

        self.canvas.label(tr("Bắt đầu công việc mới", "Start something new"), 16.0, ox, y, max_w, with_alpha(TEXT, enter));
        y += 22.0 * k;

        let cols = 3;
        let gap = 12.0 * k;
        let cw = (max_w - gap * (cols - 1) as f32) / cols as f32;
        let ch = if max_w >= 760.0 * k { 92.0 * k } else { 82.0 * k };
        let actions: [(&str, &str, &str, &str, &str, &str, Option<u32>); 6] = [
            ("new169", "16:9", "Video ngang", "Wide video", "YouTube · 1080p", "YouTube · 1080p", Some(TRACK_VIDEO)),
            ("new916", "9:16", "Video dọc", "Tall video", "TikTok · Reels · Shorts", "TikTok · Reels · Shorts", Some(ACCENT)),
            ("new11", "1:1", "Video vuông", "Square video", "Instagram · Feed", "Instagram · Feed", Some(TRACK_LAYER)),
            ("new45", "4:5", "Chân dung", "Portrait video", "Instagram · Facebook", "Instagram · Facebook", Some(TRACK_TITLE)),
            ("import", "+", "Nhập file ngay", "Import media", "Video · Ảnh · Nhạc", "Video · Photo · Audio", None),
            ("open", "↗", "Mở dự án", "Open project", "File .flicky", ".flicky project", None),
        ];
        for (i, &(tag, badge, vn, en, sub_vn, sub_en, accent_col)) in actions.iter().enumerate() {
            let cx = ox + (i % cols) as f32 * (cw + gap);
            let cy = y + (i / cols) as f32 * (ch + gap);
            let card = Rect::new(cx, cy, cw, ch);
            let (clicked, hv) = self.canvas.card(tag, card, 10.0 * k, false);
            let lift = -hv * 2.0 * k;
            if let Some(col) = accent_col {
                // Subtle semantic frame & crisp top hairline so each aspect card reads distinctly
                self.canvas.box_border(
                    Rect::new(cx, cy + lift, cw, ch),
                    with_alpha(col, 0.04 + hv * 0.06),
                    with_alpha(col, 0.24 + hv * 0.42),
                    10.0 * k,
                );
                self.canvas.rect(
                    Rect::new(cx + 12.0 * k, cy + lift + 1.0, cw - 24.0 * k, 2.0 * k),
                    with_alpha(col, 0.65 + hv * 0.35),
                    1.0 * k,
                );
            }
            let b_rect = Rect::new(cx + 14.0 * k, cy + 14.0 * k + lift, 44.0 * k, 24.0 * k);
            let b_fill = match accent_col {
                Some(col) => lerp_color(col, TEXT, hv * 0.14),
                None => lerp_color(RAISED, HOVER, hv),
            };
            self.canvas.rect(b_rect, b_fill, 6.0 * k);
            self.canvas.centered(badge, 12.0, b_rect, if accent_col.is_some() { INK } else { TEXT });
            self.canvas.label(tr(vn, en), 14.0, cx + 14.0 * k, cy + ch - 34.0 * k + lift, cw - 28.0 * k, TEXT);
            self.canvas.label(tr(sub_vn, sub_en), 11.5, cx + 14.0 * k, cy + ch - 16.0 * k + lift, cw - 28.0 * k, DIM);
            if clicked {
                match i {
                    0 => { self.new_project(Aspect::Wide); return; }
                    1 => { self.new_project(Aspect::Tall); return; }
                    2 => { self.new_project(Aspect::Square); return; }
                    3 => { self.new_project(Aspect::Portrait); return; }
                    4 => {
                        let files = platform::open_videos();
                        if !files.is_empty() { self.new_project(Aspect::Wide); self.add_files(files, None, 0); return; }
                    }
                    _ => { self.choose_project(); if self.screen == Screen::Editor { return; } }
                }
            }
        }
        let rows = (actions.len() + cols - 1) / cols;
        y += rows as f32 * (ch + gap) + 18.0 * k;

        self.canvas.label(tr("Dự án gần đây", "Recent projects"), 16.0, ox, y, max_w, with_alpha(TEXT, enter));
        y += 22.0 * k;
        let list_h = (h - y - 24.0 * k).max(80.0 * k);
        let list_r = Rect::new(ox, y, max_w, list_h);
        if self.recents.is_empty() {
            let mid = Rect::new(ox, y, max_w, list_h.min(130.0 * k));
            self.canvas.box_border(mid, PANEL, BORDER, 10.0 * k);
            self.canvas.centered(tr("Chưa có dự án gần đây", "No recent projects yet"), 14.0, Rect::new(mid.x, mid.y + mid.h / 2.0 - 22.0 * k, mid.w, 22.0 * k), TEXT);
            self.canvas.centered(tr("Kéo thả video hoặc file .flicky vào cửa sổ này để bắt đầu ngay", "Drop a video or .flicky file onto this window to start right away"), 12.0, Rect::new(mid.x, mid.y + mid.h / 2.0 + 4.0 * k, mid.w, 20.0 * k), DIM);
        } else {
            let row_h = 56.0 * k;
            let total = self.recents.len() as f32 * (row_h + 8.0 * k);
            let max_s = (total - list_h).max(0.0);
            if self.canvas.over(list_r) && self.canvas.wheel != 0.0 { self.home_scroll = limit(self.home_scroll - self.canvas.wheel * 48.0 * k, 0.0, max_s); }
            let now = recent::now_secs();
            let mut open_path: Option<String> = None;
            let mut remove_path: Option<String> = None;
            for i in 0..self.recents.len() {
                let ry = y + i as f32 * (row_h + 8.0 * k) - self.home_scroll;
                if ry + row_h < y || ry > y + list_h { continue; }
                let r_card = Rect::new(ox, ry, max_w, row_h);
                let del_r = Rect::new(ox + max_w - 38.0 * k, ry + (row_h - 24.0 * k) / 2.0, 24.0 * k, 24.0 * k);
                let over_del = self.canvas.over(del_r);
                let (clicked, hv) = self.canvas.card(&self.recents[i].path.clone(), r_card, 8.0 * k, false);
                let lift = -hv * 2.0 * k;
                let rec = &self.recents[i];
                let badge = Rect::new(ox + 12.0 * k, ry + 15.0 * k + lift, 42.0 * k, 26.0 * k);
                self.canvas.rect(badge, RAISED, 5.0 * k);
                self.canvas.centered(&rec.aspect, 11.5, badge, ACCENT);
                self.canvas.label(&rec.name.clone(), 14.0, ox + 66.0 * k, ry + 20.0 * k + lift, max_w - 220.0 * k, TEXT);
                let meta = format!("{} clip · {} · {}", rec.clips, time(rec.duration), recent::ago(rec.opened, now));
                self.canvas.label(&meta, 11.5, ox + 66.0 * k, ry + 39.0 * k + lift, max_w - 220.0 * k, DIM);
                if self.canvas.button(Rect::new(del_r.x, del_r.y + lift, del_r.w, del_r.h), "×", tr("Gỡ khỏi danh sách gần đây", "Remove from recent"), true, false) { remove_path = Some(self.recents[i].path.clone()); }
                else if clicked && !over_del { open_path = Some(self.recents[i].path.clone()); }
            }
            self.canvas.scrollbar(Rect::new(ox + max_w + 4.0 * k, y, 6.0 * k, list_h), self.home_scroll, list_h, total, false);
            if let Some(p) = remove_path {
                recent::remove(&mut self.recents, &p);
                if let Some(d) = &self.folder { recent::save(d, &self.recents); }
            } else if let Some(p) = open_path {
                if std::fs::metadata(&p).is_ok() { self.open(&p); }
                else {
                    recent::remove(&mut self.recents, &p);
                    if let Some(d) = &self.folder { recent::save(d, &self.recents); }
                    self.say(tr("File dự án không còn tồn tại trên máy", "The project file is no longer on disk"));
                }
            }
        }
        if let Some((s, started)) = &self.toast {
            let s = s.clone();
            let dur_ms = 2500.max(s.chars().count() as u128 * 70) as f32;
            let age_ms = started.elapsed().as_secs_f32() * 1000.0;
            let enter = self.canvas.anim_from(id_hash(&s, 1.0, 1.0) ^ 0x9922, 0.0, 1.0, 16.0);
            let exit = if age_ms > dur_ms - 260.0 { ((dur_ms - age_ms) / 260.0).clamp(0.0, 1.0) } else { 1.0 };
            let a = (enter * exit).clamp(0.0, 1.0);
            let tw = (self.canvas.width(&s, 13.5) + 34.0 * k).min(w - 32.0 * k);
            let slide = (1.0 - enter) * 10.0 * k + (1.0 - exit) * 6.0 * k;
            let r = Rect::new((w - tw) / 2.0, h - 56.0 * k + slide, tw, 36.0 * k);
            self.canvas.toast_card(r, &s, 13.5, a, false);
        }
    }

    fn top(&mut self, r: Rect) {
        let k = self.canvas.k;
        self.canvas.rect(r, PANEL, 0.0);
        self.canvas.rect(Rect::new(0.0, r.h - 1.0, r.w, 1.0), BORDER, 0.0);
        let b = |x: f32, w: f32| Rect::new(x * k, 8.0 * k, w * k, 28.0 * k);
        let home_r = b(10.0, 30.0);
        let over_home = self.canvas.over(home_r);
        let hv = self.canvas.anim(0x404E_B777, if over_home { 1.0 } else { 0.0 }, 18.0);
        if hv > 0.01 { self.canvas.rect(home_r, with_alpha(HOVER, hv * 0.8), 6.0 * k); }
        self.canvas.sprite(self.logo_tex, Rect::new(home_r.x + 3.0 * k, home_r.y + 2.0 * k, 24.0 * k, 24.0 * k), 1.0);
        self.canvas.tip(home_r, tr("Về trang chủ", "Back to Home"));
        if over_home { self.canvas.cursor = 2; }
        if self.canvas.click(home_r) && self.may_leave() {
            self.player.set_playing(false);
            self.end_typing();
            self.screen = Screen::Home;
            return;
        }
        if self.canvas.button(b(46.0, 52.0), tr("Mở", "Open"), tr("Mở project (Ctrl+O)", "Open a project (Ctrl+O)"), true, false) { self.choose_project(); }
        if self.canvas.button(b(104.0, 52.0), tr("Lưu", "Save"), tr("Lưu project (Ctrl+S)", "Save the project (Ctrl+S)"), true, false) { self.save(false); }
        let name = format!("{}{}", self.name(), if self.unsaved() { " *" } else { "" });
        let room = r.w - 620.0 * k;
        self.canvas.label(&name, 13.0, 168.0 * k, r.h / 2.0, room, DIM);
        if let Some(p) = self.percent {
            let used = self.canvas.width(&name, 13.0) + 24.0 * k;
            self.canvas.label(&format!("{} {}%", tr("Đang tạo bản xem nhẹ", "Making a light copy"), p), 12.0, 168.0 * k + used, r.h / 2.0, room - used, DIM);
        }
        let right = r.w / k;
        let some = !self.project.track.clips.is_empty();
        let mut row = Row::new((right - 438.0) * k, 8.0 * k, 28.0 * k, 6.0 * k);
        if self.canvas.button(row.take(80.0 * k), tr("Phụ đề", "Captions"), tr("Tự động làm phụ đề từ lời nói tiếng Việt", "Make captions from Vietnamese speech"), some, false) { self.caption(); }
        // Named in the other language, for who doesn't read this one.
        if self.canvas.button(row.take(36.0 * k), tr("EN", "VI"), tr("Switch to English", "Chuyển sang tiếng Việt"), true, false) {
            lang::choose(!lang::is_english());
            if let Some(p) = &self.language { let _ = write_whole(p, tr("vi", "en")); }
        }
        if self.canvas.button(row.take(28.0 * k), "?", tr("Phím tắt (F1 / ?)", "Keyboard shortcuts (F1 / ?)"), true, self.shortcuts) {
            self.shortcuts = !self.shortcuts;
        }
        row.skip(2.0 * k);
        let (undo, redo) = (self.project.history.can_undo(), self.project.history.can_redo());
        let undo_tip = match self.project.history.next(true) {
            Some(e) => format!("{}: {} (Ctrl+Z)", tr("Hoàn tác", "Undo"), edit_name(e, true)),
            None => String::from(tr("Hoàn tác (Ctrl+Z)", "Undo (Ctrl+Z)")),
        };
        let redo_tip = match self.project.history.next(false) {
            Some(e) => format!("{}: {} (Ctrl+Y)", tr("Làm lại", "Redo"), edit_name(e, false)),
            None => String::from(tr("Làm lại (Ctrl+Y)", "Redo (Ctrl+Y)")),
        };
        if self.canvas.button(row.take(80.0 * k), tr("Hoàn tác", "Undo"), &undo_tip, undo, false) { self.history(true); }
        if self.canvas.button(row.take(74.0 * k), tr("Làm lại", "Redo"), &redo_tip, redo, false) { self.history(false); }
        row.skip(10.0 * k);
        if self.canvas.button(row.take(84.0 * k), tr("Xuất", "Export"), tr("Xuất video MP4 (Ctrl+E)", "Export to MP4 (Ctrl+E)"), some, true) { self.options(); }
    }

    fn preview(&mut self, r: Rect) {
        let k = self.canvas.k;
        let foot = 44.0 * k;
        let view = Rect::new(r.x + 8.0 * k, r.y + 8.0 * k, r.w - 16.0 * k, r.h - foot - 12.0 * k);
        if self.project.track.clips.is_empty() {
            let card = Rect::new(view.x + view.w / 2.0 - 190.0 * k, view.y + view.h / 2.0 - 60.0 * k, 380.0 * k, 120.0 * k);
            let over = self.canvas.over(card);
            self.canvas.rect(card, if over { RAISED } else { PANEL }, 12.0 * k);
            if over { self.canvas.cursor = 2; }
            let half = card.h / 2.0;
            self.canvas.centered(tr("Kéo video hoặc ảnh vào đây", "Drag videos or pictures here"), 18.0, Rect::new(card.x, card.y + 12.0 * k, card.w, half - 8.0 * k), TEXT);
            self.canvas.centered(tr("hoặc bấm để chọn file", "or click to choose files"), 13.0, Rect::new(card.x, card.y + half, card.w, half - 20.0 * k), DIM);
            if self.canvas.click(card) { let all = platform::open_videos(); self.add_files(all, None, 0); }
        } else {
            let (fw, fh) = self.project.aspect().ratio();
            let s = if view.w / fw < view.h / fh { view.w / fw } else { view.h / fh };
            let stage = Rect::new((view.x + (view.w - fw * s) / 2.0).floor(), (view.y + (view.h - fh * s) / 2.0).floor(), (fw * s).floor(), (fh * s).floor());
            self.stage = stage;
            self.canvas.rect(stage, 0xFF00_0000, 0.0);
            if self.project.played == self.loaded && self.views != self.views_now() { // no more than how it looks
                self.views = self.views_now();
                let all = self.plan();
                self.player.recolor(all);
            }
            if !self.player.draw(&mut self.canvas.quads, &mut self.fx_temps, stage.x, stage.y, stage.w, stage.h) { self.canvas.centered(tr("Thiếu file", "Missing file"), 16.0, stage, WARN); }
            if self.side == Side::Crop && self.chosen().is_some() { self.stage_crop(); } else {
                let grip = self.grip(r);
                let taken = self.stage_titles(r, grip.is_none());
                self.stage_clip(r, grip, taken);
            }
        }
        let y = r.y + r.h - foot + 6.0 * k;
        if !self.project.track.clips.is_empty() {
            let asp = self.project.aspect();
            if self.canvas.button(Rect::new(r.x + 8.0 * k, y, 42.0 * k, 30.0 * k), asp.id(), tr("Đổi tỉ lệ khung hình (16:9 / 9:16 / 1:1 / 4:5)", "Cycle frame aspect ratio (16:9 / 9:16 / 1:1 / 4:5)"), true, false) {
                self.project.set_aspect(asp.next());
            }
        }
        if let Some(c) = self.chosen_clip() {
            let on = self.side == Side::Colors || c.view.look != PLAIN || c.view.moves(&COLOR);
            if self.canvas.button(Rect::new(r.x + 49.0 * k, y, 40.0 * k, 30.0 * k), tr("Màu", "Color"), tr("Chỉnh màu của clip đã chọn", "Change the colors of the selected clip"), true, on) { self.side = if self.side == Side::Colors { Side::Files } else { Side::Colors }; }
            let on = self.side == Side::Picture || self.side == Side::Crop || self.side == Side::Curve || c.view.pose != Pose::PLAIN || c.view.moves(&POSE);
            if self.canvas.button(Rect::new(r.x + 92.0 * k, y, 46.0 * k, 30.0 * k), tr("Hình", "Picture"), tr("Phóng, dời, xoay, cắt khung clip đã chọn", "Scale, move, turn or crop the selected clip"), true, on) {
                self.side = if self.side == Side::Picture { Side::Files } else { Side::Picture };
            }
            let on = self.side == Side::Motion || c.view.has_anim() || c.view.blur > 0;
            if self.canvas.button(Rect::new(r.x + 141.0 * k, y, 46.0 * k, 30.0 * k), tr("Động", "Motion"), tr("Clip động và nhòe chuyển động", "Clip animations and motion blur"), true, on) {
                self.side = if self.side == Side::Motion { Side::Files } else { Side::Motion };
            }
            let on = self.side == Side::Effects || c.view.has_fx();
            if self.canvas.button(Rect::new(r.x + 190.0 * k, y, 44.0 * k, 30.0 * k), tr("H.ứng", "FX"), tr("Hiệu ứng ánh sáng, quang học và phong cách", "Light, lens and style effects"), true, on) {
                self.side = if self.side == Side::Effects { Side::Files } else { Side::Effects };
            }
            let on = self.side == Side::Pro || self.project.clip_pro(c.id).is_some_and(|p| !p.is_default());
            if self.canvas.button(Rect::new(r.x + 237.0 * k, y, 34.0 * k, 30.0 * k), tr("Pro", "Pro"), tr("Hòa trộn, mặt nạ, tách phông, LUT và speed ramp", "Blend mode, mask, chroma key, LUT, and speed ramp"), true, on) {
                self.side = if self.side == Side::Pro { Side::Files } else { Side::Pro };
            }
            let props: &[usize] = if self.side == Side::Colors { &COLOR } else { &POSE };
            let b = Rect::new(r.x + 274.0 * k, y, 24.0 * k, 30.0 * k);
            let on = self.on_key(&c).is_some_and(|t| props.iter().all(|p| c.view.has(*p, t)));
            let tip = if on { tr("Bỏ keyframe tại đầu phát", "Remove the keyframe at the playhead") } else if self.side == Side::Colors { tr("Đặt keyframe màu tại đầu phát", "Set a keyframe for the colors at the playhead") }
                else { tr("Đặt keyframe tại đầu phát: hình sẽ chuyển động giữa các keyframe", "Set a keyframe at the playhead: the picture moves from one to the next") };
            let pressed = self.canvas.button(b, "", tip, true, false);
            self.canvas.diamond(b.x + b.w / 2.0, y + b.h / 2.0, 11.0 * k, if on { ACCENT } else { TEXT }, on, RAISED);
            if pressed { self.toggle_keys(&c, props); }
        }
        let playing = self.player.playing();
        let some = self.player.duration() > 0;
        let mid = if self.chosen().is_some() { (r.x + r.w / 2.0).max(r.x + 334.0 * k) } else { r.x + r.w / 2.0 };
        if self.canvas.button(Rect::new(mid - 30.0 * k, y, 60.0 * k, 30.0 * k), if playing { tr("Dừng", "Pause") } else { tr("Phát", "Play") }, tr("Phát hoặc dừng (Space)", "Play or pause (Space)"), some, false) { self.player.toggle(); }
        let now = time(self.playhead());
        self.canvas.label(&now, 14.0, mid + 36.0 * k, y + 15.0 * k, 58.0 * k, TEXT);
        let all = format!("/ {}", time(self.project.track.duration()));
        self.canvas.label(&all, 14.0, mid + 92.0 * k, y + 15.0 * k, 80.0 * k, DIM);
    }

    /// The titles over the picture, and moving them, if the mouse is `free` to. Returns whether it is over one.
    fn stage_titles(&mut self, r: Rect, free: bool) -> bool {
        let k = self.canvas.k;
        let stage = self.stage;
        // In the player's units, as the export does: turned into ticks, the start of a title could seem to be before it.
        let last = self.player.duration() - 1;
        let now = self.player.now();
        let now = if now > last { last } else { now };
        let mut on = None;
        for i in 0..self.project.track.titles.len() * LANES as usize {
            let n = self.project.track.titles.len();
            let t = self.title_now(i % n);
            if t.lane as usize != i / n { continue; } // the one being dragged may be on another by now
            if now < to_100ns(t.start) || now >= to_100ns(t.end()) { continue; }
            if let Some(b) = self.titles.draw(&mut self.canvas.quads, &t, from_100ns(now), stage.x, stage.y, stage.w, stage.h) { on = Some((t, Rect::new(b.0, b.1, b.2, b.3))); }
        }
        // What hangs over the frame's edges won't be exported.
        let (right, below) = (stage.x + stage.w, stage.y + stage.h);
        for m in [Rect::new(r.x, r.y, stage.x - r.x, r.h), Rect::new(right, r.y, r.x + r.w - right, r.h),
            Rect::new(stage.x, r.y, stage.w, stage.y - r.y), Rect::new(stage.x, below, stage.w, r.y + r.h - below)] { self.canvas.rect(m, BACK, 0.0); }
        let middle = match self.drag { Drag::Place { now, moved: true, .. } => Some(now), Drag::Pose { how: How::Move, now, moved: true, .. } => Some((now.x, now.y)), _ => None };
        if let Some(now) = middle { // lines through the middle
            if now.0 == WHOLE / 2 { self.canvas.rect(Rect::new((stage.x + stage.w / 2.0).floor(), stage.y, k, stage.h), ACCENT, 0.0); }
            if now.1 == WHOLE / 2 { self.canvas.rect(Rect::new(stage.x, (stage.y + stage.h / 2.0).floor(), stage.w, k), ACCENT, 0.0); }
        }
        let over_stage = free && self.canvas.over(stage);
        if let Some((t, b)) = on {
            let chosen = self.title == Some(t.id) || self.is_picked(Pick::Title(t.id));
            let over = over_stage && b.has(self.canvas.mx, self.canvas.my);
            if chosen || over {
                let line = if k > 1.5 { 2.0 } else { 1.0 };
                let color = if chosen { ACCENT } else { DIM };
                for e in [Rect::new(b.x, b.y, b.w, line), Rect::new(b.x, b.y + b.h - line, b.w, line), Rect::new(b.x, b.y, line, b.h), Rect::new(b.x + b.w - line, b.y, line, b.h)] {
                    self.canvas.rect(e, color, 0.0);
                }
            }
            if over {
                self.canvas.cursor = 2;
                if self.canvas.pressed {
                    let (mx, my) = (self.canvas.mx, self.canvas.my);
                    self.pick(None, None, Some(t.id));
                    self.player.set_playing(false);
                    let (cx, cy) = (stage.x + stage.w * t.x as f32 / WHOLE as f32, stage.y + stage.h * t.y as f32 / WHOLE as f32);
                    self.drag = Drag::Place { id: t.id, now: (t.x, t.y), dx: cx - mx, dy: cy - my, x: mx, y: my, moved: false, again: chosen };
                }
                return true;
            }
        }
        if free && self.canvas.click(stage) { self.title = None; }
        false
    }
    /// What is on, from the top down, unless it plays: only what stands still can be taken hold of.
    fn on(&self) -> Vec<Clip> {
        if self.player.playing() { return Vec::new(); }
        let t = &self.project.track;
        // In the player's units: turned into ticks, the start of a layer could seem to be before it.
        let now = self.player.now().min(self.player.duration() - 1);
        let mut on: Vec<Clip> = t.layers.iter().rev().filter(|l| to_100ns(l.start) <= now && now < to_100ns(l.end())).map(|l| l.clip.clone()).collect();
        if let Some((i, _)) = t.find(self.playhead().min(t.duration() - 1)) { on.push(t.clips[i].clone()); }
        on
    }
    /// Where the picture of a clip is at the playhead, including any active clip animation.
    fn shape_now(&self, c: &Clip) -> Option<Shape> {
        let v = self.view_now(c);
        let (start, len) = self.when(c.id);
        self.outline(c, &v.pose, &v.shown(self.moment(c), self.playhead() - start, len))
    }
    fn outline(&self, c: &Clip, pose: &Pose, v: &Values) -> Option<Shape> {
        let m = self.project.find(c.media)?;
        if m.w == 0 || m.h == 0 { return None; }
        let s = self.stage;
        let (x, y, w, h) = placed(pose, v, (m.w as f32, m.h as f32), s.x, s.y, s.w, s.h);
        let (sin, cos) = v[3].to_radians().sin_cos();
        Some(Shape { x: x + w / 2.0, y: y + h / 2.0, w: w / 2.0, h: h / 2.0, sin, cos })
    }
    /// The handle of the selected clip that the mouse is on.
    fn grip(&self, view: Rect) -> Option<How> {
        if !self.canvas.over(view) { return None; }
        let id = self.chosen()?;
        let c = self.on().into_iter().find(|c| c.id == id)?;
        let k = self.canvas.k;
        let s = self.shape_now(&c)?;
        let near = |p: (f32, f32)| (p.0 - self.canvas.mx).abs() < 10.0 * k && (p.1 - self.canvas.my).abs() < 10.0 * k;
        if near(s.handle(k)) { return Some(How::Turn); }
        if s.corners().iter().any(|p| near(*p)) { Some(How::Scale) } else { None }
    }
    /// Selecting what is on by its picture, and moving, scaling and turning it there. `taken`: the mouse is over a title.
    fn stage_clip(&mut self, view: Rect, grip: Option<How>, taken: bool) {
        let on = self.on();
        let k = self.canvas.k;
        let chosen = self.chosen().and_then(|id| on.iter().find(|c| c.id == id).cloned());
        if let Some(s) = chosen.as_ref().and_then(|c| self.shape_now(c)) {
            let c = s.corners();
            let thick = if k > 1.5 { 2.0 } else { 1.0 };
            for i in 0..4 { self.canvas.line(c[i], c[(i + 1) % 4], thick, ACCENT); }
            let mut dot = |p: (f32, f32), size: f32, round: f32| {
                if !view.has(p.0, p.1) { return; }
                let b = Rect::new(p.0 - size / 2.0, p.1 - size / 2.0, size, size);
                self.canvas.rect(b.inset(-1.5 * k), 0xFF17_1513, round + 1.5 * k);
                self.canvas.rect(b, ACCENT, round);
            };
            for p in c { dot(p, 9.0 * k, 2.0 * k); }
            dot(s.handle(k), 12.0 * k, 6.0 * k);
        }
        let under = if grip.is_some() { chosen } else if taken || !self.canvas.over(self.stage) { None }
            else { on.into_iter().find(|c| self.shape_now(c).is_some_and(|s| s.has(self.canvas.mx, self.canvas.my))) };
        let c = match under { Some(c) => c, None => return };
        let chosen = self.chosen() == Some(c.id);
        if chosen { self.canvas.cursor = 2; }
        if !self.canvas.pressed { return; }
        if !chosen { match self.clip_at(c.id) { Some(at) => self.pick(Some(at), None, None), None => self.pick_layer(c.id) } }
        self.settle(&c);
        let pose = self.pose_now(&c);
        self.drag = Drag::Pose { how: grip.unwrap_or(How::Move), old: pose, now: pose, x: self.canvas.mx, y: self.canvas.my, moved: false };
    }
    /// All of the picture of the clip that is being cropped, darker where it is cut off, and the edges to pull.
    fn stage_crop(&mut self) {
        let k = self.canvas.k;
        let c = match self.chosen().and_then(|id| self.on().into_iter().find(|c| c.id == id)) { Some(c) => c, None => return };
        let on = self.pose_now(&c);
        let s = match self.outline(&c, &Pose::PLAIN, &View::PLAIN.values(0)) { Some(s) => s, None => return };
        let whole = Rect::new(s.x - s.w, s.y - s.h, s.w * 2.0, s.h * 2.0);
        let part = |x: i32| x as f32 / WHOLE as f32;
        let c = on.crop;
        let left = Rect::new(whole.x + whole.w * part(c[0]), whole.y + whole.h * part(c[1]), whole.w * part(WHOLE - c[0] - c[2]), whole.h * part(WHOLE - c[1] - c[3]));
        let (right, below) = (left.x + left.w, left.y + left.h);
        for d in [Rect::new(whole.x, whole.y, whole.w, left.y - whole.y), Rect::new(whole.x, below, whole.w, whole.y + whole.h - below),
            Rect::new(whole.x, left.y, left.x - whole.x, left.h), Rect::new(right, left.y, whole.x + whole.w - right, left.h)] { self.canvas.rect(d, 0xB000_0000, 0.0); }
        let t = if k > 1.5 { 2.0 } else { 1.0 };
        for e in [Rect::new(left.x, left.y, left.w, t), Rect::new(left.x, below - t, left.w, t), Rect::new(left.x, left.y, t, left.h), Rect::new(right - t, left.y, t, left.h)] { self.canvas.rect(e, ACCENT, 0.0); }
        // Short bars in the middle of the edges, and squares at the corners.
        let (mx, my) = (left.x + left.w / 2.0, left.y + left.h / 2.0);
        for (x, y, w, h) in [(left.x, my, 4.0, 22.0), (right, my, 4.0, 22.0), (mx, left.y, 22.0, 4.0), (mx, below, 22.0, 4.0),
            (left.x, left.y, 9.0, 9.0), (right, left.y, 9.0, 9.0), (left.x, below, 9.0, 9.0), (right, below, 9.0, 9.0)] {
            self.canvas.rect(Rect::new(x - w * k / 2.0, y - h * k / 2.0, w * k, h * k), ACCENT, 2.0 * k);
        }
        if !self.canvas.over(left.inset(-10.0 * k)) { return; }
        let near = |a: f32, b: f32| (a - b).abs() < 10.0 * k;
        let (x, y) = (self.canvas.mx, self.canvas.my);
        // Of two edges that are close to each other, the nearer one.
        let across = if near(x, left.x) && x < mx { 1 } else if near(x, right) { 4 } else { 0 };
        let down = if near(y, left.y) && y < my { 2 } else if near(y, below) { 8 } else { 0 };
        let edges = if across + down == 0 { 15 } else { across + down };
        self.canvas.cursor = if edges == 1 || edges == 4 { 1 } else { 2 };
        if self.canvas.pressed { self.drag = Drag::Pose { how: How::Crop(edges), old: on, now: on, x, y, moved: false }; }
    }
    fn field_lines(&self) -> Lines {
        let k = self.canvas.k;
        let text = match (&self.typing, self.chosen_title()) { (Some(y), _) => y.text.clone(), (_, Some(t)) => t.text, _ => String::new() };
        Lines::plain(text, 15.0 * k, 250.0 * k)
    }
    /// In place of the files while a title is selected: text, style, decor and fonts.
    fn title_panel(&mut self, r: Rect) {
        let k = self.canvas.k;
        let t = match self.chosen_title() { Some(t) => t, None => { self.title = None; return; } };
        self.canvas.rect(r, PANEL, 0.0);
        self.canvas.label(tr("Chữ", "Title"), 14.0, r.x + 12.0 * k, r.y + 24.0 * k, 60.0 * k, TEXT);
        if self.canvas.button(Rect::new(r.x + r.w - 160.0 * k, r.y + 10.0 * k, 72.0 * k, 28.0 * k), tr("+ Chữ", "+ Title"), tr("Thêm chữ tại đầu phát", "Add a title at the playhead"), true, false) { self.add_title(); return; }
        if self.canvas.button(Rect::new(r.x + r.w - 80.0 * k, r.y + 10.0 * k, 68.0 * k, 28.0 * k), tr("Xong", "Done"), tr("Trở lại các file", "Back to the files"), true, true) { self.title = None; return; }

        let field = Rect::new(r.x + 12.0 * k, r.y + 44.0 * k, r.w - 24.0 * k, 50.0 * k);
        self.field = field;
        let writing = self.typing.is_some();
        if writing { self.canvas.rect(field.inset(-1.5 * k), ACCENT, 7.0 * k); }
        self.canvas.rect(field, BACK, 6.0 * k);
        let inner = Rect::new(field.x + 6.0 * k, field.y + 5.0 * k, field.w - 12.0 * k, field.h - 10.0 * k);
        let lines = self.field_lines();
        let (caret, all) = match &self.typing { Some(y) => (y.caret, y.all), None => (0, false) };
        let (cx, cy, ch) = lines.caret(caret);
        let scroll = if cy + ch > inner.h { (cy + ch - inner.h).ceil() } else { 0.0 };
        if let Some((tex, w, h)) = self.titles.raster(&lines) {
            let shown = if h - scroll < inner.h { h - scroll } else { inner.h };
            if all { self.canvas.rect(Rect::new(inner.x, inner.y, w, shown), 0x80E0_B43A, 2.0 * k); }
            if shown > 0.0 {
                self.canvas.quads.push(Quad { x: inner.x.floor(), y: inner.y.floor(), w, h: shown, u: 0.0, v: scroll / h, uw: 1.0, vh: shown / h,
                    color: TEXT, radius: 0.0, kind: 1, turns: 0, tex, look: [0; 4], angle: 0.0, blur: [0.0; 5] });
            }
        }
        if writing && !all { self.canvas.rect(Rect::new((inner.x + cx).floor(), inner.y + cy - scroll, if k > 1.5 { 2.0 } else { 1.0 }, ch), TEXT, 0.0); }
        if self.canvas.over(field) { self.canvas.cursor = 2; }
        if self.canvas.click(field) {
            let at = lines.index(self.canvas.mx - inner.x, self.canvas.my - inner.y + scroll);
            if !writing { self.type_into(t.id); }
            if let Some(y) = &mut self.typing { y.caret = at; y.all = false; }
        }

        let b = |i: usize, of: usize, y: f32, h: f32| {
            let w = (r.w - 24.0 * k - 4.0 * k * (of - 1) as f32) / of as f32;
            Rect::new(r.x + 12.0 * k + i as f32 * (w + 4.0 * k), r.y + y * k, w, h * k)
        };
        for (i, (tab, vn, en)) in [(TitleTab::Style, "Kiểu", "Style"), (TitleTab::Decor, "Trang trí", "Decor"), (TitleTab::Motion, "Động", "Motion"), (TitleTab::Fonts, "Phông", "Fonts")].iter().enumerate() {
            if self.canvas.button(b(i, 4, 100.0, 24.0), tr(vn, en), "", true, self.title_tab == *tab) { self.title_tab = *tab; }
        }

        match self.title_tab {
            TitleTab::Style => {
                let font_name = if t.font.is_empty() { "Segoe UI" } else { t.font.as_str() };
                if self.canvas.button(Rect::new(r.x + 12.0 * k, r.y + 130.0 * k, 140.0 * k, 26.0 * k), font_name, tr("Chọn phông chữ", "Choose font"), true, false) {
                    self.title_tab = TitleTab::Fonts;
                }
                if self.canvas.button(Rect::new(r.x + 156.0 * k, r.y + 130.0 * k, 26.0 * k, 26.0 * k), "B", tr("In đậm", "Bold"), true, t.bold) {
                    self.project.run(Edit::SetTitle { title: Title { bold: !t.bold, ..t.clone() } });
                }
                if self.canvas.button(Rect::new(r.x + 186.0 * k, r.y + 130.0 * k, 26.0 * k, 26.0 * k), "I", tr("In nghiêng", "Italic"), true, t.italic) {
                    self.project.run(Edit::SetTitle { title: Title { italic: !t.italic, ..t.clone() } });
                }
                let align_lbl = match t.align { 1 => tr("Trái", "Left"), 2 => tr("Phải", "Right"), _ => tr("Giữa", "Center") };
                if self.canvas.button(Rect::new(r.x + 216.0 * k, r.y + 130.0 * k, 64.0 * k, 26.0 * k), align_lbl, tr("Đổi canh lề", "Cycle alignment"), true, t.align != 0) {
                    self.project.run(Edit::SetTitle { title: Title { align: (t.align + 1) % 3, ..t.clone() } });
                }

                let y = r.y + 174.0 * k;
                self.canvas.label(tr("Cỡ chữ", "Size"), 12.0, r.x + 12.0 * k, y, 58.0 * k, DIM);
                let part = (t.size - MIN_SIZE) as f32 / (MAX_SIZE - MIN_SIZE) as f32;
                let line = Rect::new(r.x + 72.0 * k, y - 2.0 * k, 160.0 * k, 4.0 * k);
                self.canvas.rect(line, RAISED, 2.0 * k);
                self.canvas.rect(Rect::new(line.x, line.y, line.w * part, line.h), ACCENT, 2.0 * k);
                self.canvas.rect(Rect::new(line.x + line.w * part - 6.0 * k, y - 6.0 * k, 12.0 * k, 12.0 * k), TEXT, 6.0 * k);
                self.canvas.label(&format!("{}", t.size), 12.0, line.x + line.w + 14.0 * k, y, 40.0 * k, TEXT);
                let grip = Rect::new(line.x - 8.0 * k, y - 14.0 * k, line.w + 16.0 * k, 28.0 * k);
                self.canvas.tip(grip, tr("Kéo, lăn chuột hoặc nhấp đúp để đặt lại", "Drag, scroll, or double-click to reset"));
                if self.canvas.over(grip) { self.canvas.cursor = 2; }
                if self.canvas.over(grip) && self.canvas.wheel != 0.0 {
                    let step = if self.canvas.wheel > 0.0 { 5i32 } else { -5i32 };
                    let size = (t.size as i32 + step).clamp(MIN_SIZE as i32, MAX_SIZE as i32) as u32;
                    if size != t.size { self.project.run(Edit::SetTitle { title: Title { size, ..t.clone() } }); }
                } else if self.canvas.click(grip) {
                    if self.canvas.double_click {
                        let def = if t.caption { 60 } else { 90 };
                        if t.size != def { self.project.run(Edit::SetTitle { title: Title { size: def, ..t.clone() } }); }
                    } else {
                        self.drag = Drag::Size { now: t.size };
                    }
                }

                let y = r.y + 190.0 * k;
                for (i, c) in COLORS.iter().enumerate() {
                    let sw = Rect::new(r.x + (12.0 + i as f32 * 34.0) * k, y, 26.0 * k, 24.0 * k);
                    if t.color == *c { self.canvas.rect(sw.inset(-3.0 * k), ACCENT, 9.0 * k); self.canvas.rect(sw.inset(-1.0 * k), PANEL, 7.0 * k); }
                    self.canvas.rect(sw, 0xFF00_0000 | (*c & 255) << 16 | (*c & 0xFF00) | *c >> 16, 6.0 * k);
                    if self.canvas.over(sw) { self.canvas.cursor = 2; }
                    if self.canvas.click(sw) { let color = *c; self.project.run(Edit::SetTitle { title: Title { color, ..t.clone() } }); }
                }

                // 6 CapCut-style title presets (2x3 grid) from `crate::title::PRESETS`.
                for (i, preset) in crate::title::PRESETS.iter().enumerate() {
                    let on = preset.matches(&t);
                    let cell = b(i % 3, 3, 220.0 + (i / 3) as f32 * 28.0, 24.0);
                    if self.canvas.button(cell, tr(preset.vi, preset.en), tr("Áp dụng mẫu chữ nhanh", "Apply quick text preset"), true, on) {
                        let mut next = t.clone();
                        crate::title::apply_preset(&mut next, preset);
                        self.project.run(Edit::SetTitle { title: next });
                        self.say(&format!("{}: {}", tr("Đã áp dụng mẫu", "Applied preset"), tr(preset.vi, preset.en)));
                    }
                }
                if self.canvas.button(b(0, 2, 278.0, 24.0), tr("Nhập SRT…", "Import SRT…"), tr("Nhập phụ đề từ file .srt (hoặc kéo thả .srt vào cửa sổ)", "Import subtitles from a .srt file (or drag & drop .srt)"), !self.project.track.clips.is_empty(), false) {
                    if let Some(p) = platform::open_srt() { self.import_srt(&p); }
                }
                if self.canvas.button(b(1, 2, 278.0, 24.0), tr("Xuất SRT…", "Export SRT…"), tr("Xuất toàn bộ chữ và phụ đề ra file .srt", "Export all titles and captions to a .srt file"), !self.project.track.titles.is_empty(), false) {
                    self.export_srt();
                }
            }
            TitleTab::Decor => {
                // Outline width slider + 6 color dots.
                let sliders = [(0u8, tr("Viền", "Outline"), t.stroke_width, 144.0f32), (1, tr("Bóng", "Shadow"), t.shadow, 202.0), (2, tr("Nền", "Box"), t.bg_alpha, 232.0)];
                for (which, name, val, row_y) in sliders {
                    let y = r.y + row_y * k;
                    self.canvas.label(name, 12.0, r.x + 12.0 * k, y, 56.0 * k, DIM);
                    let line = Rect::new(r.x + 72.0 * k, y - 2.0 * k, 158.0 * k, 4.0 * k);
                    let part = val as f32 / 100.0;
                    self.canvas.rect(line, RAISED, 2.0 * k);
                    self.canvas.rect(Rect::new(line.x, line.y, line.w * part, line.h), ACCENT, 2.0 * k);
                    self.canvas.rect(Rect::new(line.x + line.w * part - 5.0 * k, y - 5.0 * k, 10.0 * k, 10.0 * k), TEXT, 5.0 * k);
                    self.canvas.label(&format!("{}%", val), 11.0, line.x + line.w + 10.0 * k, y, 42.0 * k, TEXT);
                    let grip = Rect::new(line.x - 8.0 * k, y - 12.0 * k, line.w + 16.0 * k, 24.0 * k);
                    self.canvas.tip(grip, tr("Kéo, lăn chuột hoặc nhấp đúp để đặt lại", "Drag, scroll, or double-click to reset"));
                    if self.canvas.over(grip) { self.canvas.cursor = 2; }
                    let apply = |this: &mut Self, v: u8| {
                        let next = match which {
                            0 => Title { stroke_width: v, ..t.clone() },
                            1 => Title { shadow: v, ..t.clone() },
                            _ => Title { bg_alpha: v, ..t.clone() },
                        };
                        this.project.run(Edit::SetTitle { title: next });
                    };
                    if self.canvas.over(grip) && self.canvas.wheel != 0.0 {
                        let step = if self.canvas.wheel > 0.0 { 5i32 } else { -5i32 };
                        let next_v = (val as i32 + step).clamp(0, 100) as u8;
                        if next_v != val { apply(self, next_v); }
                    } else if self.canvas.click(grip) {
                        if self.canvas.double_click {
                            let def = if which == 0 { DEFAULT_STROKE } else { 0 };
                            if val != def { apply(self, def); }
                        } else {
                            self.drag = Drag::TitleSlider { which, now: val };
                        }
                    }
                }
                let stroke_cols: [u32; 6] = [STROKE_AUTO, 0x00_0000, 0xFF_FFFF, 0xFF_D60A, 0xFF_3B30, 0x32_ADE6];
                for (i, &c) in stroke_cols.iter().enumerate() {
                    let sw = Rect::new(r.x + (72.0 + i as f32 * 30.0) * k, r.y + 162.0 * k, 22.0 * k, 20.0 * k);
                    if t.stroke_color == c { self.canvas.rect(sw.inset(-2.5 * k), ACCENT, 6.0 * k); }
                    if c == STROKE_AUTO {
                        self.canvas.rect(sw, RAISED, 4.0 * k);
                        self.canvas.centered("A", 11.0, sw, TEXT);
                        self.canvas.tip(sw, tr("Tự động tương phản", "Auto contrast"));
                    } else {
                        self.canvas.rect(sw, 0xFF00_0000 | (c & 255) << 16 | (c & 0xFF00) | c >> 16, 4.0 * k);
                    }
                    if self.canvas.over(sw) { self.canvas.cursor = 2; }
                    if self.canvas.click(sw) { self.project.run(Edit::SetTitle { title: Title { stroke_color: c, ..t.clone() } }); }
                }
                let bg_cols: [u32; 6] = [0x00_0000, 0xFF_FFFF, 0xFF_D60A, 0xFF_3B30, 0x32_ADE6, 0x34_C759];
                for (i, &c) in bg_cols.iter().enumerate() {
                    let sw = Rect::new(r.x + (72.0 + i as f32 * 30.0) * k, r.y + 250.0 * k, 22.0 * k, 20.0 * k);
                    if t.bg_color == c && t.bg_alpha > 0 { self.canvas.rect(sw.inset(-2.5 * k), ACCENT, 6.0 * k); }
                    self.canvas.rect(sw, 0xFF00_0000 | (c & 255) << 16 | (c & 0xFF00) | c >> 16, 4.0 * k);
                    if self.canvas.over(sw) { self.canvas.cursor = 2; }
                    if self.canvas.click(sw) {
                        let bg_alpha = if t.bg_alpha == 0 { 75 } else { t.bg_alpha };
                        self.project.run(Edit::SetTitle { title: Title { bg_color: c, bg_alpha, ..t.clone() } });
                    }
                }
            }
            TitleTab::Motion => {
                for (i, (g, vn, en)) in [(AnimGroup::Enter, "Vào", "In"), (AnimGroup::Leave, "Ra", "Out"), (AnimGroup::Loop, "Lặp", "Loop")].iter().enumerate() {
                    let name = if t.anim(*g).is_some() { format!("• {}", tr(vn, en)) } else { String::from(tr(vn, en)) };
                    if self.canvas.button(b(i, 3, 130.0, 22.0), &name, "", true, self.anim_tab == *g) { self.anim_tab = *g; }
                }
                let tab = self.anim_tab;
                let cur = t.anim(tab);
                let list: &[AnimKind] = match tab { AnimGroup::Enter => &AnimKind::TEXT_ENTER, AnimGroup::Leave => &AnimKind::TEXT_LEAVE, AnimGroup::Loop => &AnimKind::LOOP };
                for (i, &kind) in list.iter().enumerate() {
                    let cell = b(i % 3, 3, 156.0 + (i / 3) as f32 * 28.0, 25.0);
                    let (vn, en) = kind.label();
                    let on = cur.is_some_and(|a| a.kind == kind);
                    if self.canvas.button(cell, tr(vn, en), "", true, on) {
                        let next = if on { None } else { Some(Anim { kind, len: cur.map_or(if tab == AnimGroup::Loop { DEFAULT_LOOP } else { DEFAULT_ANIM }, |a| a.len) }) };
                        self.project.run(Edit::SetTitle { title: t.with_anim(tab, next) });
                    }
                }
                let y = r.y + 248.0 * k;
                if let Some(a) = cur {
                    let lbl = if tab == AnimGroup::Loop { tr("Chu kỳ", "Cycle") } else { tr("T.lượng", "Length") };
                    self.canvas.label(lbl, 11.5, r.x + 12.0 * k, y, 56.0 * k, DIM);
                    let part = (a.len - MIN_ANIM) as f32 / (MAX_ANIM - MIN_ANIM) as f32;
                    let line = Rect::new(r.x + 72.0 * k, y - 2.0 * k, 146.0 * k, 4.0 * k);
                    self.canvas.rect(line, RAISED, 2.0 * k);
                    self.canvas.rect(Rect::new(line.x, line.y, line.w * part, line.h), ACCENT, 2.0 * k);
                    self.canvas.rect(Rect::new(line.x + line.w * part - 5.0 * k, y - 5.0 * k, 10.0 * k, 10.0 * k), TEXT, 5.0 * k);
                    self.canvas.label(&seconds(a.len), 11.5, line.x + line.w + 8.0 * k, y, 54.0 * k, TEXT);
                    let grip = Rect::new(line.x - 6.0 * k, y - 11.0 * k, line.w + 12.0 * k, 22.0 * k);
                    if self.canvas.over(grip) { self.canvas.cursor = 2; }
                    if self.canvas.click(grip) { self.drag = Drag::TitleAnimLen { group: tab, now: a.len }; }
                } else {
                    self.canvas.label(tr("Chọn một kiểu chữ động", "Pick a text animation"), 11.0, r.x + 12.0 * k, y, r.w - 24.0 * k, DIM);
                }
                // Word-by-word karaoke highlight toggle + 4 colors.
                let ky = r.y + 266.0 * k;
                let k_on = t.highlight.is_some();
                if self.canvas.button(Rect::new(r.x + 12.0 * k, ky, 108.0 * k, 24.0 * k), tr("Sáng từng từ", "Karaoke"), tr("Tô sáng từng từ khi phát", "Highlight each word as it plays"), true, k_on) {
                    let mut next = t.clone();
                    if k_on { next.highlight = None; }
                    else {
                        next.highlight = Some(0xFF_D60A);
                        if next.words.is_empty() { next.words = even_words(&next.text, next.len); }
                    }
                    self.project.run(Edit::SetTitle { title: next });
                }
                let hl_cols: [u32; 4] = [0xFF_D60A, 0x32_ADE6, 0x34_C759, 0xFF_6FB5];
                for (i, &c) in hl_cols.iter().enumerate() {
                    let sw = Rect::new(r.x + (130.0 + i as f32 * 30.0) * k, ky + 2.0 * k, 22.0 * k, 20.0 * k);
                    if t.highlight == Some(c) { self.canvas.rect(sw.inset(-2.5 * k), ACCENT, 6.0 * k); }
                    self.canvas.rect(sw, 0xFF00_0000 | (c & 255) << 16 | (c & 0xFF00) | c >> 16, 4.0 * k);
                    if self.canvas.over(sw) { self.canvas.cursor = 2; }
                    if self.canvas.click(sw) {
                        let mut next = t.clone();
                        next.highlight = Some(c);
                        if next.words.is_empty() { next.words = even_words(&next.text, next.len); }
                        self.project.run(Edit::SetTitle { title: next });
                    }
                }
            }
            TitleTab::Fonts => {
                for (i, (ft, vn, en)) in [(FontTab::Quick, "Nhanh", "Quick"), (FontTab::System, "Trên máy", "Installed"), (FontTab::More, "Tải thêm", "More")].iter().enumerate() {
                    if self.canvas.button(b(i, 3, 130.0, 22.0), tr(vn, en), "", true, self.font_tab == *ft) {
                        self.font_tab = *ft;
                        self.font_scroll = 0.0;
                    }
                }
                let list_area = Rect::new(r.x + 12.0 * k, r.y + 158.0 * k, r.w - 24.0 * k, (r.h - 166.0 * k).max(60.0 * k));
                let cur = if t.font.is_empty() { "Segoe UI" } else { t.font.as_str() };
                match self.font_tab {
                    FontTab::Quick => {
                        for (i, &name) in fonts::QUICK.iter().enumerate() {
                            let cell = b(i % 2, 2, 160.0 + (i / 2) as f32 * 32.0, 28.0);
                            if self.canvas.button(cell, name, "", true, cur == name) {
                                let font = if name == "Segoe UI" { String::new() } else { String::from(name) };
                                self.project.run(Edit::SetTitle { title: Title { font, ..t.clone() } });
                            }
                        }
                    }
                    FontTab::System => {
                        if self.sys_fonts.is_empty() { self.sys_fonts = platform::fonts_list(); }
                        let row_h = 26.0 * k;
                        let total = self.sys_fonts.len() as f32 * row_h;
                        let max_s = (total - list_area.h).max(0.0);
                        if self.canvas.over(list_area) && self.canvas.wheel != 0.0 { self.font_scroll = limit(self.font_scroll - self.canvas.wheel * 48.0 * k, 0.0, max_s); }
                        let first = (self.font_scroll / row_h).floor() as usize;
                        let count = (list_area.h / row_h).ceil() as usize + 1;
                        let mut picked: Option<String> = None;
                        for idx in first..(first + count).min(self.sys_fonts.len()) {
                            let y = list_area.y + idx as f32 * row_h - self.font_scroll;
                            if y < list_area.y - 2.0 * k || y + row_h - 4.0 * k > list_area.y + list_area.h + 2.0 * k { continue; }
                            let cell = Rect::new(list_area.x, y, list_area.w, row_h - 3.0 * k);
                            let name = &self.sys_fonts[idx];
                            if self.canvas.button(cell, name, "", true, cur == name.as_str()) { picked = Some(name.clone()); }
                        }
                        if let Some(name) = picked {
                            let font = if name == "Segoe UI" { String::new() } else { name };
                            self.project.run(Edit::SetTitle { title: Title { font, ..t.clone() } });
                        }
                    }
                    FontTab::More => {
                        let row_h = 28.0 * k;
                        let total = fonts::EXTRAS.len() as f32 * row_h;
                        let max_s = (total - list_area.h).max(0.0);
                        if self.canvas.over(list_area) && self.canvas.wheel != 0.0 { self.font_scroll = limit(self.font_scroll - self.canvas.wheel * 48.0 * k, 0.0, max_s); }
                        let first = (self.font_scroll / row_h).floor() as usize;
                        let count = (list_area.h / row_h).ceil() as usize + 1;
                        for idx in first..(first + count).min(fonts::EXTRAS.len()) {
                            let y = list_area.y + idx as f32 * row_h - self.font_scroll;
                            if y < list_area.y - 2.0 * k || y + row_h - 4.0 * k > list_area.y + list_area.h + 2.0 * k { continue; }
                            let extra = &fonts::EXTRAS[idx];
                            let have = self.folder.as_ref().is_some_and(|d| fonts::has(d, extra));
                            let busy = self.font_fetch.as_ref().is_some_and(|f| f.name == extra.name);
                            let label = if busy { format!("…  {}", extra.name) } else if have { format!("✓  {}", extra.name) } else { format!("↓  {}", extra.name) };
                            let cell = Rect::new(list_area.x, y, list_area.w, row_h - 3.0 * k);
                            let tip = if have { tr("Đã tải sẵn (Google Fonts, miễn phí OFL)", "Downloaded (Google Fonts, free OFL)") } else { tr("Bấm để tải về theo nhu cầu (Google Fonts, miễn phí OFL)", "Click to download on demand (Google Fonts, free OFL)") };
                            if self.canvas.button(cell, &label, tip, self.font_fetch.is_none() || have, cur == extra.name) {
                                if have {
                                    self.project.run(Edit::SetTitle { title: Title { font: String::from(extra.name), ..t.clone() } });
                                } else if let Some(d) = self.folder.clone() {
                                    self.font_fetch = Some(FontFetch::start(&d, extra));
                                }
                            }
                        }
                    }
                }
            }
        }
        self.panel_tip(r, 326.0, tr("Mẹo: Nhấp đúp thanh trượt đặt lại · F1 phím tắt", "Tip: Double-click slider to reset · F1 shortcuts"));
    }

    /// Subtle contextual shortcut hint pinned at the bottom of a side panel when vertical space allows.
    fn panel_tip(&mut self, r: Rect, min_h: f32, text: &str) {
        let k = self.canvas.k;
        if r.h < min_h * k { return; }
        let y = r.y + r.h - 24.0 * k;
        self.canvas.rect(Rect::new(r.x + 12.0 * k, y, r.w - 24.0 * k, 1.0), BORDER, 0.0);
        self.canvas.label(text, 10.5, r.x + 12.0 * k, y + 12.0 * k, r.w - 24.0 * k, DIM);
    }

    /// In place of the files while a transition is selected.
    fn join_panel(&mut self, r: Rect) {
        let k = self.canvas.k;
        let (at, j) = match self.chosen_join() { Some(j) => j, None => return };
        self.canvas.rect(r, PANEL, 0.0);
        self.canvas.label(tr("Chuyển cảnh", "Transition"), 14.0, r.x + 12.0 * k, r.y + 24.0 * k, 160.0 * k, TEXT);
        if self.canvas.button(Rect::new(r.x + r.w - 80.0 * k, r.y + 10.0 * k, 68.0 * k, 28.0 * k), tr("Xong", "Done"), tr("Trở lại các file", "Back to the files"), true, true) { self.join = None; return; }
        let b = |i: usize, of: usize, y: f32, h: f32| {
            let w = (r.w - 24.0 * k - 4.0 * k * (of - 1) as f32) / of as f32;
            Rect::new(r.x + 12.0 * k + i as f32 * (w + 4.0 * k), r.y + y * k, w, h * k)
        };
        for (i, kind) in Kind::ALL.iter().enumerate() {
            let (vn, en) = kind.label();
            let cell = b(i % 3, 3, 46.0 + (i / 3) as f32 * 34.0, 30.0);
            if self.canvas.button(cell, tr(vn, en), "", true, j.kind == *kind) {
                self.project.run(Edit::SetJoin { at, join: Some(Join { kind: *kind, len: j.len }) });
            }
        }
        let y = r.y + 196.0 * k;
        self.canvas.label(tr("Dài", "Length"), 12.0, r.x + 12.0 * k, y, 60.0 * k, DIM);
        let now = match self.drag { Drag::Length { now } => now, _ => j.len };
        let part = (now - MIN_JOIN) as f32 / (MAX_JOIN - MIN_JOIN) as f32;
        let line = Rect::new(r.x + 72.0 * k, y - 2.0 * k, 144.0 * k, 4.0 * k);
        self.canvas.rect(line, RAISED, 2.0 * k);
        self.canvas.rect(Rect::new(line.x, line.y, line.w * part, line.h), ACCENT, 2.0 * k);
        self.canvas.rect(Rect::new(line.x + line.w * part - 6.0 * k, y - 6.0 * k, 12.0 * k, 12.0 * k), TEXT, 6.0 * k);
        self.canvas.label(&seconds(now), 12.0, line.x + line.w + 14.0 * k, y, 60.0 * k, TEXT);
        let grip = Rect::new(line.x - 8.0 * k, y - 14.0 * k, line.w + 16.0 * k, 28.0 * k);
        if self.canvas.over(grip) { self.canvas.cursor = 2; }
        if self.canvas.click(grip) { self.drag = Drag::Length { now: j.len }; }
        if self.canvas.button(b(0, 2, 222.0, 30.0), tr("Xóa", "Remove"), tr("Xóa chuyển cảnh (Delete)", "Remove the transition (Delete)"), true, false) { self.delete(); return; }
        let n = self.project.track.clips.len();
        if self.canvas.button(b(1, 2, 222.0, 30.0), tr("Cho mọi vết cắt", "For all cuts"), tr("Dùng chuyển cảnh này cho mọi vết cắt", "Use this transition on every cut"), n > 2, false) {
            let joins = (1..n).map(|i| (i, Some(j))).collect();
            if self.project.run(Edit::SetJoins { joins }) { self.say(tr("Đã dùng cho mọi vết cắt", "Used for every cut")); }
        }
        // The clips may be too short for all of it.
        if let Some((_, half)) = self.project.track.joined(at) {
            if half * 2 < j.len { self.canvas.label(&format!("{} {}", tr("Clip ngắn nên chỉ dài được", "The clips are short, so it takes"), seconds(half * 2)), 12.0, r.x + 12.0 * k, r.y + 266.0 * k, r.w - 24.0 * k, DIM); }
        }
    }
    /// In place of the files: the colors of the clip that is selected.
    fn color_panel(&mut self, r: Rect, c: Clip) {
        let k = self.canvas.k;
        let now = self.look_now(&c);
        self.canvas.rect(r, PANEL, 0.0);
        self.canvas.label(tr("Màu", "Colors"), 14.0, r.x + 12.0 * k, r.y + 24.0 * k, 160.0 * k, TEXT);
        if self.canvas.button(Rect::new(r.x + r.w - 80.0 * k, r.y + 10.0 * k, 68.0 * k, 28.0 * k), tr("Xong", "Done"), tr("Trở lại các file", "Back to the files"), true, true) { self.side = Side::Files; return; }
        for (i, name) in [tr("Sáng", "Brightness"), tr("Tương phản", "Contrast"), tr("Đậm màu", "Saturation"), tr("Ấm, lạnh", "Warmth")].iter().enumerate() {
            let y = r.y + (60.0 + i as f32 * 25.0) * k;
            self.canvas.label(name, 12.0, r.x + 12.0 * k, y, 74.0 * k, DIM);
            let line = Rect::new(r.x + BAR.0 * k, y - 2.0 * k, BAR.1 * k, 4.0 * k);
            let mid = line.x + line.w / 2.0;
            let x = mid + line.w / 2.0 * now[i] as f32 / 100.0;
            self.canvas.rect(line, RAISED, 2.0 * k);
            self.canvas.rect(Rect::new(if x < mid { x } else { mid }, line.y, (x - mid).abs(), line.h), ACCENT, 0.0);
            self.canvas.rect(Rect::new(mid, line.y - 3.0 * k, k, 10.0 * k), RAISED, 0.0);
            self.canvas.rect(Rect::new(x - 6.0 * k, y - 6.0 * k, 12.0 * k, 12.0 * k), TEXT, 6.0 * k);
            self.canvas.label(&format!("{}{}", if now[i] > 0 { "+" } else if now[i] < 0 { "−" } else { "" }, now[i].abs()), 12.0, line.x + line.w + 12.0 * k, y, 40.0 * k, TEXT);
            self.row_key(r, y, &c, &COLOR[i..i + 1]);
            let grip = Rect::new(line.x - 8.0 * k, y - 12.0 * k, line.w + 16.0 * k, 24.0 * k);
            if self.canvas.over(grip) { self.canvas.cursor = 2; }
            if self.canvas.click(grip) { self.settle(&c); let now = self.look_now(&c); self.drag = Drag::Look { which: i, old: now, now }; }
        }
        let wide = (r.w - 24.0 * k - 18.0 * k) / 4.0;
        for (i, (vietnamese, english, look)) in FILTERS.iter().enumerate() {
            let b = Rect::new(r.x + 12.0 * k + i as f32 * (wide + 6.0 * k), r.y + 156.0 * k, wide, 30.0 * k);
            if self.canvas.button(b, tr(vietnamese, english), "", true, now == *look) { self.set_look(c.id, *look); }
        }
        let y = r.y + 194.0 * k;
        let half = (r.w - 30.0 * k) / 2.0;
        if self.canvas.button(Rect::new(r.x + 12.0 * k, y, half, 30.0 * k), tr("Về mặc định", "Reset"), "", now != PLAIN || c.view.moves(&COLOR), false) { self.set_view(c.id, c.view.reset(&COLOR)); }
        let n = self.project.track.clips.len();
        if self.canvas.button(Rect::new(r.x + 18.0 * k + half, y, half, 30.0 * k), tr("Cho mọi clip", "For all clips"), tr("Dùng màu này cho mọi clip", "Use these colors for every clip"), n > 1 && self.layer.is_none(), false) {
            self.for_all(&c, |v| View { look: now, ..v.reset(&COLOR) });
        }
        self.curve_button(Rect::new(r.x + 12.0 * k, r.y + 232.0 * k, r.w - 24.0 * k, 30.0 * k), &c);
    }
    /// Changes how every other clip looks; this one is so already, and may move.
    fn for_all(&mut self, but: &Clip, how: impl Fn(&View) -> View) {
        let views = self.project.track.clips.iter().filter(|c| c.id != but.id).map(|c| (c.id, how(&c.view))).collect();
        if self.project.run(Edit::SetViews { views }) { self.say(tr("Đã dùng cho mọi clip", "Used for every clip")); }
    }
    /// The button at the end of a slider's row that gives what it changes a key.
    fn row_key(&mut self, r: Rect, y: f32, c: &Clip, props: &[usize]) {
        let k = self.canvas.k;
        let b = Rect::new(r.x + r.w - 32.0 * k, y - 12.0 * k, 24.0 * k, 24.0 * k);
        let on = self.on_key(c).is_some_and(|t| props.iter().all(|p| c.view.has(*p, t)));
        let over = self.canvas.over(b);
        self.canvas.diamond(b.x + b.w / 2.0, y, 9.0 * k, if on || c.view.moves(props) { ACCENT } else if over { TEXT } else { DIM }, on, PANEL);
        self.canvas.tip(b, if on { tr("Bỏ keyframe này", "Remove this keyframe") } else { tr("Đặt keyframe tại đầu phát", "Set a keyframe at the playhead") });
        if over { self.canvas.cursor = 2; }
        if self.canvas.click(b) { self.toggle_keys(c, props); }
    }
    fn curve_button(&mut self, b: Rect, c: &Clip) {
        if !c.view.keys.is_empty() && self.canvas.button(b, tr("Đường cong chuyển động…", "Curves of the movement…"), tr("Chọn cách đi từ keyframe này tới keyframe sau", "Choose how it goes from one keyframe to the next"), true, false) { self.side = Side::Curve; }
    }
    /// In place of the files: how it goes on from the keys at the playhead, or before it.
    fn curve_panel(&mut self, r: Rect, c: Clip) {
        let k = self.canvas.k;
        self.canvas.rect(r, PANEL, 0.0);
        let before = if c.view.moves(&POSE) { Side::Picture } else { Side::Colors };
        self.canvas.label(tr("Đường cong", "Curve"), 14.0, r.x + 12.0 * k, r.y + 24.0 * k, 160.0 * k, TEXT);
        if self.canvas.button(Rect::new(r.x + r.w - 80.0 * k, r.y + 10.0 * k, 68.0 * k, 28.0 * k), tr("Xong", "Done"), tr("Trở lại", "Back"), true, true) { self.side = before; return; }
        let moments = c.view.moments();
        let (first, now) = (match moments.first() { Some(t) => *t, None => { self.side = Side::Picture; return; } }, self.moment(&c));
        // Nothing goes on from the last one, so there it is about how one comes to it.
        let last = moments.len().max(2) - 2;
        let i = match self.on_key(&c) { Some(t) => moments.iter().position(|m| *m == t), None => moments.iter().rposition(|m| *m <= now) }.unwrap_or(0).min(last);
        let at = match self.drag { Drag::Bend { at, .. } => at, _ => moments.get(i).copied().unwrap_or(first) };
        if let Some(to) = moments.get(i + 1) {
            let start = self.when(c.id).0;
            let when = |t: i64| time((start + lasting(t - c.from, c.speed)).max(0));
            self.canvas.label(&format!("{} – {}", when(at), when(*to)), 11.0, r.x + 92.0 * k, r.y + 24.0 * k, 116.0 * k, DIM);
        }
        let ease = match self.drag { Drag::Bend { now, .. } => Ease::Curve(now), _ => match c.view.keys.iter().find(|x| x.at == at) { Some(x) => x.ease, None => return } };
        let wide = (r.w - 24.0 * k - 16.0 * k) / 5.0;
        for (i, (vietnamese, english, e)) in CURVES.iter().enumerate() {
            let b = Rect::new(r.x + 12.0 * k + (i % 5) as f32 * (wide + 4.0 * k), r.y + (46.0 + (i / 5) as f32 * 46.0) * k, wide, 42.0 * k);
            let (on, over) = (*e == ease, self.canvas.over(b));
            if on { self.canvas.rect(b.inset(-1.5 * k), ACCENT, 6.0 * k); }
            self.canvas.rect(b, if over { HOVER } else { RAISED }, 5.0 * k);
            self.curve(Rect::new(b.x + 14.0 * k, b.y + 7.0 * k, b.w - 28.0 * k, 14.0 * k), *e, 14, if on { ACCENT } else { TEXT });
            self.canvas.centered(tr(vietnamese, english), 10.0, Rect::new(b.x, b.y + 27.0 * k, b.w, 13.0 * k), if on { TEXT } else { DIM });
            if over { self.canvas.cursor = 2; }
            if self.canvas.click(b) { self.set_view(c.id, c.view.eased(Some(at), *e)); }
        }
        // The curve itself: time to the right, and up what has been done of the way.
        let g = Rect::new(r.x + 12.0 * k, r.y + 142.0 * k, r.w - 24.0 * k, 110.0 * k);
        self.canvas.rect(g, BACK, 6.0 * k);
        let s = GRAPH.on(g);
        for y in [s.y, s.y + s.h] { self.canvas.rect(Rect::new(s.x, y.round(), s.w, 1.0), RAISED, 0.0); }
        self.curve(s, ease, 60, ACCENT);
        let bend = match ease { Ease::Curve(b) => Some(b), _ => None };
        if let Some(b) = bend {
            let spot = |x: i32, y: i32| (s.x + s.w * x as f32 / 100.0, s.y + s.h * (1.0 - y as f32 / 100.0));
            let mut taken = None;
            for (i, from) in [(0, spot(0, 0)), (1, spot(100, 100))] {
                let p = spot(b[i * 2], b[i * 2 + 1]);
                self.canvas.line(from, p, 1.0, DIM);
                let d = Rect::new(p.0 - 5.0 * k, p.1 - 5.0 * k, 10.0 * k, 10.0 * k);
                self.canvas.rect(d, TEXT, 5.0 * k);
                if self.canvas.over(d.inset(-5.0 * k)) { taken = Some(i); }
            }
            if let Some(which) = taken {
                self.canvas.cursor = 2;
                if self.canvas.pressed { self.drag = Drag::Bend { at, which, now: b }; }
            }
        }
        let half = (r.w - 30.0 * k) / 2.0;
        if self.canvas.button(Rect::new(r.x + 12.0 * k, r.y + 260.0 * k, half, 30.0 * k), tr("Cho mọi keyframe", "For all keyframes"), tr("Dùng đường cong này giữa mọi keyframe của clip", "Use this curve between all keyframes of the clip"), moments.len() > 1, false) {
            self.set_view(c.id, c.view.eased(None, ease));
        }
        if self.canvas.button(Rect::new(r.x + 18.0 * k + half, r.y + 260.0 * k, half, 30.0 * k), tr("Xóa mọi keyframe", "Remove all"), tr("Hình đứng yên như đang thấy", "The picture stays as it is now"), true, false) {
            // What is seen now stays.
            let still = View { pose: Pose { angle: (self.pose_now(&c).angle + 180).rem_euclid(360) - 180, ..self.pose_now(&c) }, look: self.look_now(&c), keys: Vec::new(), ..c.view.clone() };
            self.set_view(c.id, still);
            self.key = None;
            self.side = before;
        }
    }
    /// A curve in `r`, where it begins at the left below and ends at the right above.
    fn curve(&mut self, r: Rect, ease: Ease, steps: i32, color: u32) {
        let thick = if self.canvas.k > 1.5 { 2.0 } else { 1.5 };
        let at = |i: i32| { let t = i as f64 / steps as f64; (r.x + r.w * t as f32, r.y + r.h * (1.0 - ease.at(t) as f32)) };
        for i in 0..steps { self.canvas.stroke(at(i), at(i + 1), thick, color); }
    }
    /// In place of the files: how the picture of the clip that is selected lies in the frame.
    fn pose_panel(&mut self, r: Rect, c: Clip) {
        let k = self.canvas.k;
        let now = self.pose_now(&c);
        self.canvas.rect(r, PANEL, 0.0);
        self.canvas.label(tr("Hình", "Picture"), 14.0, r.x + 12.0 * k, r.y + 24.0 * k, 160.0 * k, TEXT);
        if self.canvas.button(Rect::new(r.x + r.w - 80.0 * k, r.y + 10.0 * k, 68.0 * k, 28.0 * k), tr("Xong", "Done"), tr("Trở lại các file", "Back to the files"), true, true) { self.side = Side::Files; return; }
        let scale = (now.scale as f32 / MIN_SCALE as f32).log10() / 2.0;
        let y = r.y + 60.0 * k;
        self.canvas.label(tr("Vị trí", "Position"), 12.0, r.x + 12.0 * k, y, 74.0 * k, DIM);
        let percent = |x: i32| format!("{}%", x / (WHOLE / 100)).replace('-', "−");
        self.canvas.label(&format!("{}   {}", percent(now.x), percent(now.y)), 12.0, r.x + BAR.0 * k, y, 120.0 * k, TEXT);
        self.row_key(r, y, &c, &PLACE);
        let all = [(tr("Phóng", "Scale"), scale, 0.5, format!("{}%", now.scale)), (tr("Xoay", "Turn"), (now.angle + 180) as f32 / 360.0, 0.5, format!("{}°", now.angle).replace('-', "−")),
            (tr("Độ rõ", "Opacity"), now.opacity as f32 / 100.0, 0.0, format!("{}%", now.opacity))];
        for (i, (name, part, from, value)) in all.iter().enumerate() {
            let y = r.y + (85.0 + i as f32 * 25.0) * k;
            self.canvas.label(name, 12.0, r.x + 12.0 * k, y, 74.0 * k, DIM);
            let line = Rect::new(r.x + BAR.0 * k, y - 2.0 * k, BAR.1 * k, 4.0 * k);
            let (x, zero) = (line.x + line.w * part.max(0.0).min(1.0), line.x + line.w * from);
            self.canvas.rect(line, RAISED, 2.0 * k);
            self.canvas.rect(Rect::new(if x < zero { x } else { zero }, line.y, (x - zero).abs(), line.h), ACCENT, 0.0);
            if *from > 0.0 { self.canvas.rect(Rect::new(zero, line.y - 3.0 * k, k, 10.0 * k), RAISED, 0.0); }
            self.canvas.rect(Rect::new(x - 6.0 * k, y - 6.0 * k, 12.0 * k, 12.0 * k), TEXT, 6.0 * k);
            self.canvas.label(value, 12.0, line.x + line.w + 12.0 * k, y, 40.0 * k, TEXT);
            self.row_key(r, y, &c, &POSE[i + 2..i + 3]);
            let grip = Rect::new(line.x - 8.0 * k, y - 12.0 * k, line.w + 16.0 * k, 24.0 * k);
            if self.canvas.over(grip) { self.canvas.cursor = 2; }
            if self.canvas.click(grip) { self.settle(&c); let now = self.pose_now(&c); self.drag = Drag::Pose { how: How::Slider(i), old: now, now, x: self.canvas.mx, y: self.canvas.my, moved: false }; }
        }
        let b = |i: usize, of: usize, y: f32| { let w = (r.w - 24.0 * k - 6.0 * k * (of - 1) as f32) / of as f32; Rect::new(r.x + 12.0 * k + i as f32 * (w + 6.0 * k), r.y + y * k, w, 30.0 * k) };
        let [across, down] = now.flip;
        if self.canvas.button(b(0, 3, 151.0), tr("Lật ngang", "Mirror"), tr("Đổi trái và phải", "Swap left and right"), true, across) { self.set_pose(c.id, Pose { flip: [!across, down], ..now }); }
        if self.canvas.button(b(1, 3, 151.0), tr("Lật dọc", "Flip"), tr("Đổi trên và dưới", "Swap top and bottom"), true, down) { self.set_pose(c.id, Pose { flip: [across, !down], ..now }); }
        if self.canvas.button(b(2, 3, 151.0), tr("Xoay 90°", "Turn 90°"), "", true, false) { self.set_pose(c.id, Pose { angle: if c.view.moves(&POSE[3..4]) { (now.angle + 90).min(TURNS) } else if now.angle > 90 { now.angle - 270 } else { now.angle + 90 }, ..now }); }
        if self.canvas.button(b(0, 2, 185.0), tr("Cắt khung…", "Crop…"), tr("Chọn phần hình giữ lại", "Choose the part of the picture to keep"), true, now.crop != [0; 4]) {
            // All of it is shown where it is on.
            let ((start, len), t) = (self.when(c.id), self.playhead());
            self.player.set_playing(false);
            if t < start || t >= start + len { self.player.seek(to_100ns(start) + 1); }
            self.side = Side::Crop;
        }
        if self.canvas.button(b(1, 2, 185.0), tr("Lấp khung", "Fill the frame"), tr("Phóng vừa đủ để không còn viền đen", "Just large enough to leave no black edges"), true, false) { let p = self.filling(&c, now); self.set_pose(c.id, p); }
        if self.canvas.button(b(0, 2, 219.0), tr("Về mặc định", "Reset"), "", now != Pose::PLAIN || c.view.moves(&POSE), false) { self.set_view(c.id, View { pose: Pose::PLAIN, ..c.view.reset(&POSE) }); }
        let n = self.project.track.clips.len();
        if self.canvas.button(b(1, 2, 219.0), tr("Cho mọi clip", "For all clips"), tr("Đặt hình của mọi clip như clip này", "Lay every clip's picture like this one's"), n > 1 && self.layer.is_none(), false) {
            let pose = Pose { angle: (now.angle + 180).rem_euclid(360) - 180, ..now };
            self.for_all(&c, |v| View { pose, ..v.reset(&POSE) });
        }
        self.curve_button(b(0, 1, 253.0), &c);
    }
    /// In the middle, and just large enough to cover the frame, for the quarter turn that it is nearest to.
    fn filling(&self, c: &Clip, p: Pose) -> Pose {
        let p = Pose { x: WHOLE / 2, y: WHOLE / 2, scale: 100, ..p };
        let (s, f) = (match self.outline(c, &p, &View { pose: p, ..View::PLAIN }.values(0)) { Some(s) => s, None => return p }, self.stage);
        let (w, h) = if (p.angle + TURNS + 45) / 90 % 2 == 1 { (s.h * 2.0, s.w * 2.0) } else { (s.w * 2.0, s.h * 2.0) };
        // The stage is in whole pixels, so a picture of the frame's own shape may seem to be a hair too small.
        let much = (f.w / w).max(f.h / h) * 100.0;
        Pose { scale: ((much - 0.4).ceil() as i32).max(MIN_SCALE).min(MAX_SCALE), ..p }
    }
    /// In place of the files: clip animations (in, out, loop) and motion blur.
    fn motion_panel(&mut self, r: Rect, c: Clip) {
        let k = self.canvas.k;
        let view = self.view_now(&c);
        self.canvas.rect(r, PANEL, 0.0);
        self.canvas.label(tr("Chuyển động", "Motion"), 14.0, r.x + 12.0 * k, r.y + 24.0 * k, 160.0 * k, TEXT);
        if self.canvas.button(Rect::new(r.x + r.w - 80.0 * k, r.y + 10.0 * k, 68.0 * k, 28.0 * k), tr("Xong", "Done"), tr("Trở lại các file", "Back to the files"), true, true) { self.side = Side::Files; return; }
        let b = |i: usize, of: usize, y: f32, h: f32| {
            let w = (r.w - 24.0 * k - 4.0 * k * (of - 1) as f32) / of as f32;
            Rect::new(r.x + 12.0 * k + i as f32 * (w + 4.0 * k), r.y + y * k, w, h * k)
        };
        for (i, (g, vn, en)) in [(AnimGroup::Enter, "Vào", "In"), (AnimGroup::Leave, "Ra", "Out"), (AnimGroup::Loop, "Lặp", "Loop")].iter().enumerate() {
            let name = if view.anim(*g).is_some() { format!("• {}", tr(vn, en)) } else { String::from(tr(vn, en)) };
            if self.canvas.button(b(i, 3, 44.0, 26.0), &name, "", true, self.anim_tab == *g) { self.anim_tab = *g; }
        }
        let tab = self.anim_tab;
        let cur = view.anim(tab);
        let list: &[AnimKind] = match tab { AnimGroup::Enter => &AnimKind::ENTER, AnimGroup::Leave => &AnimKind::LEAVE, AnimGroup::Loop => &AnimKind::LOOP };
        for (i, kind) in list.iter().enumerate() {
            let cell = b(i % 3, 3, 76.0 + (i / 3) as f32 * 34.0, 30.0);
            let (vn, en) = kind.label();
            let on = cur.is_some_and(|a| a.kind == *kind);
            if self.canvas.button(cell, tr(vn, en), "", true, on) {
                let next = if on { None } else { Some(Anim { kind: *kind, len: cur.map_or(if tab == AnimGroup::Loop { DEFAULT_LOOP } else { DEFAULT_ANIM }, |a| a.len) }) };
                self.set_view(c.id, c.view.with_anim(tab, next));
            }
        }
        let y = r.y + 192.0 * k;
        if let Some(a) = cur {
            let label = if tab == AnimGroup::Loop { tr("Chu kỳ", "Cycle") } else { tr("Thời lượng", "Duration") };
            self.canvas.label(label, 12.0, r.x + 12.0 * k, y, 74.0 * k, DIM);
            let part = (a.len - MIN_ANIM) as f32 / (MAX_ANIM - MIN_ANIM) as f32;
            let line = Rect::new(r.x + BAR.0 * k, y - 2.0 * k, BAR.1 * k, 4.0 * k);
            self.canvas.rect(line, RAISED, 2.0 * k);
            self.canvas.rect(Rect::new(line.x, line.y, line.w * part, line.h), ACCENT, 2.0 * k);
            self.canvas.rect(Rect::new(line.x + line.w * part - 6.0 * k, y - 6.0 * k, 12.0 * k, 12.0 * k), TEXT, 6.0 * k);
            self.canvas.label(&seconds(a.len), 12.0, line.x + line.w + 10.0 * k, y, 56.0 * k, TEXT);
            let grip = Rect::new(line.x - 8.0 * k, y - 12.0 * k, line.w + 16.0 * k, 24.0 * k);
            if self.canvas.over(grip) { self.canvas.cursor = 2; }
            if self.canvas.click(grip) { self.drag = Drag::AnimLen { group: tab, now: a.len }; }
        } else {
            self.canvas.label(tr("Chọn một kiểu để bật, bấm lại để bỏ", "Click one to apply, click again to remove"), 11.0, r.x + 12.0 * k, y, r.w - 24.0 * k, DIM);
        }
        // Motion blur toggle and strength slider.
        let y = r.y + 224.0 * k;
        let blur = view.blur;
        if self.canvas.button(Rect::new(r.x + 12.0 * k, y - 13.0 * k, 64.0 * k, 26.0 * k), tr("Nhòe", "Blur"), tr("Bật hoặc tắt nhòe chuyển động", "Turn motion blur on or off"), true, blur > 0) {
            self.set_view(c.id, View { blur: if blur > 0 { 0 } else { 50 }, ..c.view.clone() });
        }
        let line = Rect::new(r.x + 84.0 * k, y - 2.0 * k, 126.0 * k, 4.0 * k);
        let part = blur as f32 / 100.0;
        self.canvas.rect(line, RAISED, 2.0 * k);
        self.canvas.rect(Rect::new(line.x, line.y, line.w * part, line.h), ACCENT, 2.0 * k);
        self.canvas.rect(Rect::new(line.x + line.w * part - 6.0 * k, y - 6.0 * k, 12.0 * k, 12.0 * k), TEXT, 6.0 * k);
        self.canvas.label(&format!("{}%", blur), 12.0, line.x + line.w + 10.0 * k, y, 44.0 * k, TEXT);
        let grip = Rect::new(line.x - 8.0 * k, y - 12.0 * k, line.w + 16.0 * k, 24.0 * k);
        self.canvas.tip(grip, tr("Độ mạnh của nhòe chuyển động", "Strength of the motion blur"));
        if self.canvas.over(grip) { self.canvas.cursor = 2; }
        if self.canvas.click(grip) { self.drag = Drag::Blur { now: blur }; }
        let any = c.view.has_anim() || c.view.blur > 0;
        if self.canvas.button(b(0, 2, 254.0, 30.0), tr("Bỏ hết", "Clear all"), tr("Bỏ clip động và nhòe của clip này", "Remove animations and blur from this clip"), any, false) {
            self.set_view(c.id, View { enter: None, leave: None, loop_: None, blur: 0, ..c.view.clone() });
        }
        let n = self.project.track.clips.len();
        if self.canvas.button(b(1, 2, 254.0, 30.0), tr("Cho mọi clip", "For all clips"), tr("Dùng clip động và nhòe này cho mọi clip", "Use these animations and blur for every clip"), n > 1 && self.layer.is_none(), false) {
            let (enter, leave, loop_, blur) = (c.view.enter, c.view.leave, c.view.loop_, c.view.blur);
            self.for_all(&c, |v| View { enter, leave, loop_, blur, ..v.clone() });
        }
    }
    /// In place of the files: up to 3 stacked visual effects on the selected clip or layer.
    fn fx_panel(&mut self, r: Rect, c: Clip) {
        let k = self.canvas.k;
        let view = self.view_now(&c);
        self.canvas.rect(r, PANEL, 0.0);
        self.canvas.label(tr("Hiệu ứng", "Effects"), 14.0, r.x + 12.0 * k, r.y + 24.0 * k, 160.0 * k, TEXT);
        if self.canvas.button(Rect::new(r.x + r.w - 80.0 * k, r.y + 10.0 * k, 68.0 * k, 28.0 * k), tr("Xong", "Done"), tr("Trở lại các file", "Back to the files"), true, true) { self.side = Side::Files; return; }
        let b = |i: usize, of: usize, y: f32, h: f32| {
            let w = (r.w - 24.0 * k - 4.0 * k * (of - 1) as f32) / of as f32;
            Rect::new(r.x + 12.0 * k + i as f32 * (w + 4.0 * k), r.y + y * k, w, h * k)
        };
        for (i, (g, vn, en)) in [(FxGroup::Light, "Ánh sáng", "Light"), (FxGroup::Lens, "Quang học", "Lens"), (FxGroup::Style, "Phong cách", "Style")].iter().enumerate() {
            let has = view.effects.iter().any(|e| e.kind.group() == *g);
            let name = if has { format!("• {}", tr(vn, en)) } else { String::from(tr(vn, en)) };
            if self.canvas.button(b(i, 3, 44.0, 26.0), &name, "", true, self.fx_tab == *g) { self.fx_tab = *g; }
        }
        let list: &[FxKind] = match self.fx_tab { FxGroup::Light => &FxKind::LIGHT, FxGroup::Lens => &FxKind::LENS, FxGroup::Style => &FxKind::STYLE };
        for (i, kind) in list.iter().enumerate() {
            let cell = b(i % 2, 2, 76.0 + (i / 2) as f32 * 34.0, 30.0);
            let (vn, en) = kind.label();
            let on = view.effect(*kind).is_some();
            if self.canvas.button(cell, tr(vn, en), "", true, on) {
                match c.view.with_effect(*kind, if on { None } else { Some(50) }) {
                    Some(v) => { self.set_view(c.id, v); }
                    None => self.say(tr("Tối đa 3 hiệu ứng mỗi clip", "Up to 3 effects per clip")),
                }
            }
        }
        if view.effects.is_empty() {
            self.canvas.label(tr("Chọn tối đa 3 hiệu ứng để chồng lên nhau", "Pick up to 3 effects to stack"), 11.0, r.x + 12.0 * k, r.y + 162.0 * k, r.w - 24.0 * k, DIM);
        } else {
            for (i, e) in view.effects.iter().enumerate() {
                let y = r.y + (160.0 + i as f32 * 28.0) * k;
                let (vn, en) = e.kind.label();
                self.canvas.label(tr(vn, en), 12.0, r.x + 12.0 * k, y, 76.0 * k, TEXT);
                let line = Rect::new(r.x + 92.0 * k, y - 2.0 * k, 122.0 * k, 4.0 * k);
                let part = (e.strength - 1) as f32 / 99.0;
                self.canvas.rect(line, RAISED, 2.0 * k);
                self.canvas.rect(Rect::new(line.x, line.y, line.w * part, line.h), ACCENT, 2.0 * k);
                self.canvas.rect(Rect::new(line.x + line.w * part - 5.0 * k, y - 5.0 * k, 10.0 * k, 10.0 * k), TEXT, 5.0 * k);
                self.canvas.label(&format!("{}%", e.strength), 11.0, line.x + line.w + 8.0 * k, y, 36.0 * k, DIM);
                let grip = Rect::new(line.x - 6.0 * k, y - 12.0 * k, line.w + 12.0 * k, 24.0 * k);
                if self.canvas.over(grip) { self.canvas.cursor = 2; }
                if self.canvas.click(grip) { self.drag = Drag::FxStrength { kind: e.kind, now: e.strength }; }
                let x_btn = Rect::new(r.x + r.w - 30.0 * k, y - 10.0 * k, 20.0 * k, 20.0 * k);
                if self.canvas.button(x_btn, "×", tr("Bỏ hiệu ứng này", "Remove this effect"), true, false) {
                    if let Some(v) = c.view.with_effect(e.kind, None) { self.set_view(c.id, v); }
                }
            }
        }
        if self.canvas.button(b(0, 2, 254.0, 30.0), tr("Bỏ hết", "Clear all"), tr("Bỏ mọi hiệu ứng của clip này", "Remove all effects from this clip"), c.view.has_fx(), false) {
            self.set_view(c.id, View { effects: Vec::new(), ..c.view.clone() });
        }
        let n = self.project.track.clips.len();
        if self.canvas.button(b(1, 2, 254.0, 30.0), tr("Cho mọi clip", "For all clips"), tr("Dùng bộ hiệu ứng này cho mọi clip", "Use these effects for every clip"), n > 1 && self.layer.is_none(), false) {
            let fx = c.view.effects.clone();
            self.for_all(&c, |v| View { effects: fx.clone(), ..v.clone() });
        }
    }
    /// Helper slider row for the Pro inspector panel: supports drag, mouse wheel (±5), and double-click reset.
    /// Returns `Some(new_value)` when changed immediately by wheel or double-click.
    fn pro_slider(&mut self, r: Rect, y: f32, label: &str, which: u8, val: i32, min: i32, max: i32, def: i32, suffix: &str, enabled: bool) -> Option<i32> {
        let k = self.canvas.k;
        let shown = match self.drag {
            Drag::ProSlider { which: w, now } if w == which && enabled => now.clamp(min, max),
            _ => val.clamp(min, max),
        };
        let label_col = if enabled { TEXT } else { DIM };
        self.canvas.label(label, 11.0, r.x + 12.0 * k, y, 76.0 * k, label_col);
        let line = Rect::new(r.x + 92.0 * k, y - 2.0 * k, 122.0 * k, 4.0 * k);
        let span = (max - min).max(1) as f32;
        let part = ((shown - min) as f32 / span).clamp(0.0, 1.0);
        self.canvas.rect(line, RAISED, 2.0 * k);
        if enabled {
            self.canvas.rect(Rect::new(line.x, line.y, line.w * part, line.h), ACCENT, 2.0 * k);
            self.canvas.rect(Rect::new(line.x + line.w * part - 5.0 * k, y - 5.0 * k, 10.0 * k, 10.0 * k), TEXT, 5.0 * k);
        } else {
            self.canvas.rect(Rect::new(line.x + line.w * part - 4.0 * k, y - 4.0 * k, 8.0 * k, 8.0 * k), DIM, 4.0 * k);
        }
        self.canvas.label(&format!("{}{}", shown, suffix), 11.0, line.x + line.w + 8.0 * k, y, 40.0 * k, DIM);
        if !enabled { return None; }
        let grip = Rect::new(line.x - 6.0 * k, y - 10.0 * k, line.w + 12.0 * k, 20.0 * k);
        self.canvas.tip(grip, tr("Kéo, lăn chuột hoặc nhấp đúp để đặt lại", "Drag, scroll, or double-click to reset"));
        if self.canvas.over(grip) { self.canvas.cursor = 2; }
        if self.canvas.over(grip) && self.canvas.wheel != 0.0 {
            let step = if self.canvas.wheel > 0.0 { 5 } else { -5 };
            let next = (val + step).clamp(min, max);
            if next != val { return Some(next); }
        } else if self.canvas.click(grip) {
            if self.canvas.double_click {
                if val != def { return Some(def); }
            } else {
                self.drag = Drag::ProSlider { which, now: val };
            }
        }
        None
    }
    /// In place of the files: Phase 9 Pro controls (blend mode, SDF mask, chroma key, LUT strength, speed ramp presets).
    fn pro_panel(&mut self, r: Rect, c: Clip) {
        let k = self.canvas.k;
        let mut pro = self.project.clip_pro(c.id).cloned().unwrap_or_default();
        let mut changed = false;
        self.canvas.rect(r, PANEL, 0.0);
        self.canvas.label(tr("Pro", "Pro"), 14.0, r.x + 12.0 * k, r.y + 23.0 * k, 160.0 * k, TEXT);
        if self.canvas.button(Rect::new(r.x + r.w - 80.0 * k, r.y + 10.0 * k, 68.0 * k, 26.0 * k), tr("Xong", "Done"), tr("Trở lại các file", "Back to the files"), true, true) { self.side = Side::Files; return; }

        let cell = |i: usize, of: usize, y: f32, h: f32| {
            let w = (r.w - 24.0 * k - 4.0 * k * (of - 1) as f32) / of as f32;
            Rect::new(r.x + 12.0 * k + i as f32 * (w + 4.0 * k), r.y + y * k, w, h * k)
        };

        // 1. Blend Mode (2 rows x 3)
        self.canvas.label(tr("Hòa trộn", "Blend Mode"), 11.0, r.x + 12.0 * k, r.y + 46.0 * k, r.w - 24.0 * k, DIM);
        let blends = [
            (BlendMode::Normal, "Thường", "Normal"),
            (BlendMode::Multiply, "Nhân", "Multiply"),
            (BlendMode::Screen, "Sáng lọc", "Screen"),
            (BlendMode::Overlay, "Phủ", "Overlay"),
            (BlendMode::Add, "Cộng", "Add"),
            (BlendMode::SoftLight, "Ánh dịu", "SoftLight"),
        ];
        for (i, (mode, vn, en)) in blends.iter().enumerate() {
            let b = cell(i % 3, 3, 58.0 + (i / 3) as f32 * 27.0, 23.0);
            if self.canvas.button(b, tr(vn, en), "", true, pro.blend == *mode) && pro.blend != *mode {
                pro.blend = *mode;
                changed = true;
            }
        }

        // 2. SDF Mask (None, Linear, Rect, Circle) + Invert + Feather
        self.canvas.label(tr("Mặt nạ", "Mask"), 11.0, r.x + 12.0 * k, r.y + 122.0 * k, 120.0 * k, DIM);
        let mask_on = pro.mask.is_some();
        let inv_on = pro.mask.is_some_and(|m| m.invert);
        if self.canvas.button(Rect::new(r.x + r.w - 76.0 * k, r.y + 112.0 * k, 64.0 * k, 20.0 * k), tr("Đảo", "Invert"), tr("Đảo vùng mặt nạ", "Invert mask region"), mask_on, inv_on) {
            if let Some(m) = pro.mask.as_mut() { m.invert = !m.invert; changed = true; }
        }
        let masks: [(Option<MaskKind>, &str, &str); 4] = [
            (None, "Tắt", "None"),
            (Some(MaskKind::Linear), "Tuyến", "Linear"),
            (Some(MaskKind::Rect), "Vuông", "Rect"),
            (Some(MaskKind::Circle), "Tròn", "Circle"),
        ];
        let cur_kind = pro.mask.map(|m| m.kind);
        for (i, (kind, vn, en)) in masks.iter().enumerate() {
            if self.canvas.button(cell(i, 4, 136.0, 23.0), tr(vn, en), "", true, cur_kind == *kind) && cur_kind != *kind {
                pro.mask = kind.map(|mk| {
                    let base = pro.mask.unwrap_or_default();
                    Mask { kind: mk, ..base }
                });
                changed = true;
            }
        }
        let feather = pro.mask.map_or(10, |m| m.feather);
        if let Some(next) = self.pro_slider(r, r.y + 174.0 * k, tr("Làm mờ", "Feather"), 0, feather, 0, 100, 10, "", mask_on) {
            if let Some(m) = pro.mask.as_mut() { m.feather = next; changed = true; }
        }

        // 3. Chroma Key toggle + color presets + similarity / smoothness / spill
        self.canvas.label(tr("Tách phông", "Chroma Key"), 11.0, r.x + 12.0 * k, r.y + 206.0 * k, 88.0 * k, DIM);
        let chroma_on = pro.chroma.is_some();
        if self.canvas.button(Rect::new(r.x + 102.0 * k, r.y + 196.0 * k, 46.0 * k, 21.0 * k), if chroma_on { tr("Bật", "On") } else { tr("Tắt", "Off") }, tr("Bật/tắt tách phông xanh", "Toggle chroma key"), true, chroma_on) {
            pro.chroma = if chroma_on { None } else { Some(ChromaKey::default()) };
            changed = true;
        }
        let presets: [(u32, &str, &str); 3] = [
            (0x00FF00, "Xanh lá", "Green"),
            (0x0000FF, "Xanh dương", "Blue"),
            (0x000000, "Đen", "Black"),
        ];
        for (i, (rgb, vn, en)) in presets.iter().enumerate() {
            let sw = Rect::new(r.x + (r.w - 86.0 * k) + i as f32 * 26.0 * k, r.y + 196.0 * k, 21.0 * k, 21.0 * k);
            let active = pro.chroma.is_some_and(|ck| ck.color == *rgb);
            if active { self.canvas.rect(sw.inset(-2.0 * k), ACCENT, 6.0 * k); }
            let abgr = 0xFF00_0000 | (*rgb & 0xFF) << 16 | (*rgb & 0xFF00) | (*rgb >> 16);
            self.canvas.rect(sw, abgr, 4.0 * k);
            self.canvas.box_border(sw, 0, BORDER, 4.0 * k);
            self.canvas.tip(sw, tr(vn, en));
            if self.canvas.over(sw) { self.canvas.cursor = 2; }
            if self.canvas.click(sw) {
                let mut ck = pro.chroma.unwrap_or_default();
                ck.color = *rgb;
                pro.chroma = Some(ck);
                changed = true;
            }
        }
        let ck = pro.chroma.unwrap_or_default();
        if let Some(next) = self.pro_slider(r, r.y + 232.0 * k, tr("Tương đồng", "Similarity"), 1, ck.similarity as i32, 1, 100, 35, "", chroma_on) {
            if let Some(c) = pro.chroma.as_mut() { c.similarity = next as u8; changed = true; }
        }
        if let Some(next) = self.pro_slider(r, r.y + 254.0 * k, tr("Mịn viền", "Smoothness"), 2, ck.smoothness as i32, 0, 100, 15, "", chroma_on) {
            if let Some(c) = pro.chroma.as_mut() { c.smoothness = next as u8; changed = true; }
        }
        if let Some(next) = self.pro_slider(r, r.y + 276.0 * k, tr("Khử ám", "Spill"), 3, ck.spill as i32, 0, 100, 50, "", chroma_on) {
            if let Some(c) = pro.chroma.as_mut() { c.spill = next as u8; changed = true; }
        }

        // 4. LUT Strength
        let lut_on = pro.lut.is_some();
        self.canvas.label(tr("LUT", "LUT"), 11.0, r.x + 12.0 * k, r.y + 301.0 * k, 40.0 * k, DIM);
        let lut_info = match pro.lut.as_ref() {
            Some(l) => std::path::Path::new(&l.path).file_name().and_then(|s| s.to_str()).unwrap_or(&l.path),
            None => tr("Nhập .cube", "Import .cube"),
        };
        self.canvas.label(lut_info, 11.0, r.x + 56.0 * k, r.y + 301.0 * k, r.w - 68.0 * k, if lut_on { TEXT } else { DIM });
        let lut_strength = pro.lut.as_ref().map_or(100, |l| l.strength as i32);
        if let Some(next) = self.pro_slider(r, r.y + 320.0 * k, tr("Cường độ", "Strength"), 4, lut_strength, 0, 100, 100, "%", lut_on) {
            if let Some(l) = pro.lut.as_mut() { l.strength = next as u8; changed = true; }
        }

        // 5. Speed Ramp quick presets
        self.canvas.label(tr("Tốc độ biến thiên", "Speed Ramp"), 11.0, r.x + 12.0 * k, r.y + 344.0 * k, r.w - 24.0 * k, DIM);
        let ramp_presets: [(&str, &str, Option<SpeedRamp>); 5] = [
            ("Tắt", "Off", None),
            ("Tuyến", "Linear", Some(SpeedRamp {
                smooth: false,
                points: vec![RampPoint { u: 0, speed: 50 }, RampPoint { u: 10_000, speed: 200 }],
            })),
            ("Vào/Ra", "Ease In/Out", Some(SpeedRamp {
                smooth: true,
                points: vec![RampPoint { u: 0, speed: 50 }, RampPoint { u: 5_000, speed: 200 }, RampPoint { u: 10_000, speed: 50 }],
            })),
            ("Cắt nhanh", "Flash Cut", Some(SpeedRamp {
                smooth: true,
                points: vec![RampPoint { u: 0, speed: 100 }, RampPoint { u: 4_000, speed: 350 }, RampPoint { u: 6_000, speed: 350 }, RampPoint { u: 10_000, speed: 100 }],
            })),
            ("Đạn bay", "Bullet", Some(SpeedRamp {
                smooth: true,
                points: vec![RampPoint { u: 0, speed: 200 }, RampPoint { u: 3_500, speed: 35 }, RampPoint { u: 6_500, speed: 35 }, RampPoint { u: 10_000, speed: 200 }],
            })),
        ];
        for (i, (vn, en, preset)) in ramp_presets.iter().enumerate() {
            let b = if i < 3 { cell(i, 3, 356.0, 23.0) } else { cell(i - 3, 2, 383.0, 23.0) };
            let active = pro.speed_ramp == *preset;
            if self.canvas.button(b, tr(vn, en), "", true, active) && !active {
                pro.speed_ramp = preset.clone();
                changed = true;
            }
        }

        // 5b. Live mini SpeedRamp curve preview graph
        if let Some(ramp) = &pro.speed_ramp {
            let gr = Rect::new(r.x + 12.0 * k, r.y + 412.0 * k, r.w - 24.0 * k, 40.0 * k);
            self.canvas.box_border(gr, SURFACE_LO, BORDER_HI, 5.0 * k);
            let y_for = |sp: f64| -> f32 {
                let norm = ((sp.clamp(25.0, 400.0) - 25.0) / 375.0) as f32;
                gr.y + gr.h - 4.0 * k - norm * (gr.h - 8.0 * k)
            };
            // Subtle 1.0x (100%) baseline reference
            let y1x = y_for(100.0);
            self.canvas.rect(Rect::new(gr.x + 4.0 * k, y1x, gr.w - 8.0 * k, 1.0 * k), BORDER, 0.0);
            let cols = 32usize;
            for s in 0..cols {
                let u = (s as f64 / (cols - 1) as f64) * 10_000.0;
                let sp = ramp.speed_at(u);
                let cx = gr.x + 6.0 * k + (s as f32 / (cols - 1) as f32) * (gr.w - 12.0 * k);
                let cy = y_for(sp);
                let bar_h = (gr.y + gr.h - 4.0 * k - cy).max(1.5 * k);
                self.canvas.rect(Rect::new(cx - 1.2 * k, cy, 2.4 * k, bar_h), with_alpha(TRACK_VIDEO, 0.22), 0.0);
                self.canvas.rect(Rect::new(cx - 1.5 * k, cy - 1.5 * k, 3.0 * k, 3.0 * k), ACCENT, 1.5 * k);
            }
            for pt in &ramp.points {
                let px = gr.x + 6.0 * k + (pt.u as f32 / 10_000.0) * (gr.w - 12.0 * k);
                let py = y_for(pt.speed as f64);
                self.canvas.rect(Rect::new(px - 3.0 * k, py - 3.0 * k, 6.0 * k, 6.0 * k), TEXT, 3.0 * k);
            }
        }

        // 6. Reset Pro
        let reset_y = if pro.speed_ramp.is_some() { 458.0 } else { 414.0 };
        if self.canvas.button(Rect::new(r.x + 12.0 * k, r.y + reset_y * k, r.w - 24.0 * k, 28.0 * k), tr("Đặt lại Pro", "Reset Pro"), tr("Đưa mọi thiết lập Pro về mặc định", "Clear all Pro settings to defaults"), !pro.is_default(), false) {
            pro = ClipPro::default();
            changed = true;
        }

        if changed {
            self.project.set_clip_pro(c.id, pro);
        }
        let tip_y = if self.project.clip_pro(c.id).is_some_and(|p| p.speed_ramp.is_some()) { 504.0 } else { 476.0 };
        self.panel_tip(r, tip_y, tr("Mẹo: Nhấp đúp thanh trượt đặt lại · Ctrl+Z hoàn tác", "Tip: Double-click slider to reset · Ctrl+Z undo"));
    }
    /// In place of the files: which part of the picture is left.
    fn crop_panel(&mut self, r: Rect, c: Clip) {
        let k = self.canvas.k;
        let now = self.pose_now(&c);
        self.canvas.rect(r, PANEL, 0.0);
        self.canvas.label(tr("Cắt khung", "Crop"), 14.0, r.x + 12.0 * k, r.y + 24.0 * k, 160.0 * k, TEXT);
        if self.canvas.button(Rect::new(r.x + r.w - 80.0 * k, r.y + 10.0 * k, 68.0 * k, 28.0 * k), tr("Xong", "Done"), tr("Trở lại", "Back"), true, true) { self.side = Side::Picture; return; }
        self.canvas.label(tr("Kéo các mép trên video, hoặc chọn tỉ lệ:", "Pull the edges on the video, or choose a shape:"), 12.0, r.x + 12.0 * k, r.y + 60.0 * k, r.w - 24.0 * k, DIM);
        let size = match self.project.find(c.media) { Some(m) if m.w > 0 && m.h > 0 => (m.w as f32, m.h as f32), _ => return };
        let wide = (r.w - 24.0 * k - 18.0 * k) / 4.0;
        for (i, (name, w, h)) in SHAPES.iter().enumerate() {
            // As much as there is of that shape, from the middle.
            let much = (*w as f32 / *h as f32) / (size.0 / size.1);
            let cut = |part: f32| if part >= 1.0 { 0 } else { ((1.0 - part) / 2.0 * WHOLE as f32).round().min(((WHOLE - MIN_CROP) / 2) as f32) as i32 };
            let (x, y) = (cut(much), cut(1.0 / much));
            let crop = [x, y, x, y];
            if self.canvas.button(Rect::new(r.x + 12.0 * k + i as f32 * (wide + 6.0 * k), r.y + 80.0 * k, wide, 30.0 * k), name, "", true, now.crop == crop && crop != [0; 4]) { self.set_pose(c.id, Pose { crop, ..now }); }
        }
        if self.canvas.button(Rect::new(r.x + 12.0 * k, r.y + 118.0 * k, r.w - 24.0 * k, 30.0 * k), tr("Giữ cả hình", "Keep all of it"), "", now.crop != [0; 4], false) { self.set_pose(c.id, Pose { crop: [0; 4], ..now }); }
        self.canvas.label(tr("Phần giữ lại sẽ vừa khít khung hình", "What is left will fit the frame"), 12.0, r.x + 12.0 * k, r.y + 172.0 * k, r.w - 24.0 * k, DIM);
    }
    fn set_pose(&mut self, id: u32, pose: Pose) {
        let c = match self.clip(id) { Some(c) => c, None => return };
        let at = self.on_key(&c).unwrap_or_else(|| self.moment(&c));
        self.set_view(id, c.view.posed(at, &c.view.pose_at(self.moment(&c)), &pose));
    }
    fn set_look(&mut self, id: u32, look: Look) {
        let c = match self.clip(id) { Some(c) => c, None => return };
        let at = self.on_key(&c).unwrap_or_else(|| self.moment(&c));
        self.set_view(id, c.view.colored(at, &c.view.look_at(self.moment(&c)), &look));
    }
    /// A click on the button between two clips: puts a transition there, or selects the one that is there.
    fn press_join(&mut self, at: usize) {
        let c = self.project.track.clips[at].clone();
        if c.join.is_none() { self.project.run(Edit::SetJoin { at, join: Some(Join { kind: Kind::Dissolve, len: TICKS / 2 }) }); }
        self.end_typing();
        self.pick(None, None, None);
        self.join = Some(c.id);
        self.player.set_playing(false);
    }

    fn import_srt(&mut self, path: &str) {
        if self.project.track.clips.is_empty() { self.say(tr("Hãy thêm video vào timeline trước khi nhập SRT", "Add a video to the timeline before importing SRT")); return; }
        let text = match std::fs::read_to_string(path) {
            Ok(s) => s,
            Err(e) => { platform::tell(&format!("{}: {}", tr("Không đọc được file SRT", "Could not read the SRT file"), e)); return; }
        };
        let parsed = srt::parse(&text);
        if parsed.is_empty() { self.say(tr("Không tìm thấy dòng phụ đề hợp lệ trong file SRT", "No valid subtitle lines found in the SRT file")); return; }
        let replace = if self.project.captions() > 0 {
            match platform::ask_or_cancel(tr("Đã có phụ đề trên timeline. Thay thế bộ phụ đề cũ bằng file SRT này?", "There are captions on the timeline already. Replace them with this SRT file?")) {
                Some(r) => r,
                None => return,
            }
        } else { false };
        let n = self.project.insert_captions(&parsed, replace);
        if n > 0 { self.say(&format!("{} {}", n, tr("dòng phụ đề từ SRT. Ctrl+Z để hoàn tác", "subtitle lines imported from SRT. Ctrl+Z to undo"))); }
        else { self.say(tr("Không còn đường chữ nào trống hoặc phụ đề nằm ngoài độ dài video", "No free title lane or subtitles fall past the video length")); }
    }
    fn export_srt(&mut self) {
        if self.project.track.titles.is_empty() { self.say(tr("Chưa có chữ hay phụ đề nào để xuất SRT", "No titles or captions to export as SRT")); return; }
        let Some(path) = platform::save_dialog(platform::SRT, &format!("{}.srt", self.name())) else { return };
        let text = srt::format(&self.project.track.titles);
        if let Err(e) = write_whole(&path, &text) { platform::tell(&format!("{}: {}", tr("Không lưu được file SRT", "Could not save the SRT file"), e)); }
        else { self.say(tr("Đã xuất file phụ đề SRT", "Exported SRT subtitle file")); }
    }
    fn place_sticker_builtin(&mut self, id: u32) {
        if self.project.track.clips.is_empty() { self.say(tr("Hãy thêm video vào timeline trước", "Add a video to the timeline first")); return; }
        let media = self.project.add_picture(&format!("sticker:{}", id), 512, 512);
        self.ask_pictures(self.project.media.iter().position(|m| m.id == media).unwrap());
        let t = self.playhead();
        if let Some(lid) = self.project.insert_layer(media, t, 0) {
            if let Some(at) = self.project.track.layer(lid) {
                let mut l = self.project.track.layers[at].clone();
                l.clip.view.pose.scale = 30;
                self.project.run(Edit::SetLayer { layer: l });
            }
            self.pick_layer(lid);
            self.side = Side::Picture;
        } else { self.say(tr("Không còn chỗ trên các đường lớp đè", "No room on the overlay lanes")); }
    }
    fn place_sticker_file(&mut self, path: &str) {
        if self.project.track.clips.is_empty() { self.say(tr("Hãy thêm video vào timeline trước", "Add a video to the timeline first")); return; }
        let media = self.project.add_picture(path, 512, 512);
        self.ask_pictures(self.project.media.iter().position(|m| m.id == media).unwrap());
        let t = self.playhead();
        if let Some(lid) = self.project.insert_layer(media, t, 0) {
            if let Some(at) = self.project.track.layer(lid) {
                let mut l = self.project.track.layers[at].clone();
                l.clip.view.pose.scale = 30;
                self.project.run(Edit::SetLayer { layer: l });
            }
            self.pick_layer(lid);
            self.side = Side::Picture;
        } else { self.say(tr("Không còn chỗ trên các đường lớp đè", "No room on the overlay lanes")); }
    }
    /// Two-tier sticker picker: 16 built-in Direct2D vector stickers + optional on-demand Fluent UI Emoji (MIT).
    fn sticker_panel(&mut self, r: Rect) {
        let k = self.canvas.k;
        self.canvas.rect(r, PANEL, 0.0);
        self.canvas.label(tr("Nhãn dán", "Sticker"), 14.0, r.x + 12.0 * k, r.y + 24.0 * k, 120.0 * k, TEXT);
        if self.canvas.button(Rect::new(r.x + r.w - 80.0 * k, r.y + 10.0 * k, 68.0 * k, 28.0 * k), tr("Xong", "Done"), tr("Trở lại các file", "Back to the files"), true, true) { self.side = Side::Files; return; }
        let b = |i: usize, of: usize, y: f32, h: f32| {
            let w = (r.w - 24.0 * k - 4.0 * k * (of - 1) as f32) / of as f32;
            Rect::new(r.x + 12.0 * k + i as f32 * (w + 4.0 * k), r.y + y * k, w, h * k)
        };
        if self.canvas.button(b(0, 2, 42.0, 24.0), tr("Sẵn có (16)", "Built-in (16)"), "", true, self.sticker_tab == StickerTab::Builtin) { self.sticker_tab = StickerTab::Builtin; self.sticker_scroll = 0.0; }
        if self.canvas.button(b(1, 2, 42.0, 24.0), tr("Tải thêm (3D)", "More (3D MIT)"), "", true, self.sticker_tab == StickerTab::More) { self.sticker_tab = StickerTab::More; self.sticker_scroll = 0.0; }
        match self.sticker_tab {
            StickerTab::Builtin => {
                for i in 0..16 {
                    if self.sticker_tex[i] == 0 {
                        if let Some(f) = platform::sticker(i as u32, 128) { self.sticker_tex[i] = f.tex; }
                    }
                    let cell = b(i % 4, 4, 72.0 + (i / 4) as f32 * 56.0, 52.0);
                    let (vn, en) = stickers::BUILTIN[i];
                    let (clicked, _) = self.canvas.card(&format!("st{}", i), cell, 8.0 * k, false);
                    let pad = 6.0 * k;
                    let sz = (cell.w - pad * 2.0).min(cell.h - pad * 2.0);
                    let icon = Rect::new(cell.x + (cell.w - sz) / 2.0, cell.y + (cell.h - sz) / 2.0, sz, sz);
                    self.canvas.sprite(self.sticker_tex[i], icon, 1.0);
                    self.canvas.tip(cell, tr(vn, en));
                    if clicked { self.place_sticker_builtin(i as u32); return; }
                }
            }
            StickerTab::More => {
                let list_area = Rect::new(r.x + 12.0 * k, r.y + 72.0 * k, r.w - 24.0 * k, (r.h - 80.0 * k).max(60.0 * k));
                let row_h = 28.0 * k;
                let total = stickers::EXTRAS.len() as f32 * row_h;
                let max_s = (total - list_area.h).max(0.0);
                let item_w = if max_s > 0.0 { list_area.w - 10.0 * k } else { list_area.w };
                if self.canvas.over(list_area) && self.canvas.wheel != 0.0 { self.sticker_scroll = limit(self.sticker_scroll - self.canvas.wheel * 48.0 * k, 0.0, max_s); }
                let first = (self.sticker_scroll / row_h).floor() as usize;
                let count = (list_area.h / row_h).ceil() as usize + 1;
                for idx in first..(first + count).min(stickers::EXTRAS.len()) {
                    let y = list_area.y + idx as f32 * row_h - self.sticker_scroll;
                    if y < list_area.y - 2.0 * k || y + row_h - 4.0 * k > list_area.y + list_area.h + 2.0 * k { continue; }
                    let extra = &stickers::EXTRAS[idx];
                    let have = self.folder.as_ref().is_some_and(|d| stickers::has(d, extra));
                    let busy = self.sticker_fetch.as_ref().is_some_and(|f| f.file == extra.file);
                    let name = tr(extra.vn, extra.en);
                    let label = if busy { format!("…  {}", name) } else if have { format!("✓  {}", name) } else { format!("↓  {}", name) };
                    let cell = Rect::new(list_area.x, y, item_w, row_h - 3.0 * k);
                    let tip = if have { tr("Đã tải sẵn (Fluent UI Emoji, MIT)", "Downloaded (Fluent UI Emoji, MIT)") } else { tr("Bấm để tải theo nhu cầu (Fluent UI Emoji, MIT)", "Click to download on demand (Fluent UI Emoji, MIT)") };
                    if self.canvas.button(cell, &label, tip, self.sticker_fetch.is_none() || have, false) {
                        if have {
                            if let Some(d) = self.folder.clone() { self.place_sticker_file(&stickers::path(&d, extra)); return; }
                        } else if let Some(d) = self.folder.clone() {
                            self.sticker_fetch = Some(StickerFetch::start(&d, extra));
                        }
                    }
                }
                self.canvas.scrollbar(Rect::new(list_area.x + list_area.w - 6.0 * k, list_area.y, 6.0 * k, list_area.h), self.sticker_scroll, list_area.h, total, false);
            }
        }
    }

    fn media(&mut self, r: Rect) {
        let k = self.canvas.k;
        let (tw, th, step) = (128.0 * k, 72.0 * k, 112.0 * k);
        let count = self.project.media.len();
        let top = r.y + 48.0 * k;
        let rows = (count + 1) / 2;
        let total = rows as f32 * step + 8.0 * k;
        let view = (r.h - 48.0 * k).max(0.0);
        let extra = total - view;
        if self.canvas.over(r) && self.canvas.wheel != 0.0 { self.media_scroll -= self.canvas.wheel * 60.0 * k; }
        self.media_scroll = limit(self.media_scroll, 0.0, if extra > 0.0 { extra } else { 0.0 });
        self.canvas.rect(r, PANEL, 0.0);
        for i in 0..count {
            let x = r.x + 12.0 * k + (i % 2) as f32 * (tw + 12.0 * k);
            let y = top + (i / 2) as f32 * step - self.media_scroll;
            if y + step < top || y > r.y + r.h { continue; }
            let id = self.project.media[i].id;
            let missing = self.project.media[i].missing;
            let card = Rect::new(x, y, tw, th);
            let clipped = self.canvas.my < top || self.canvas.my >= r.y + r.h;
            self.canvas.rect(card, 0xFF00_0000, 6.0 * k);
            let tex = self.picture(id, 0, 1);
            if tex != 0 { self.canvas.picture(tex, card, 0.0, 1.0, 6.0 * k, [0; 4]); }
            let length = if self.project.media[i].still { String::from(tr("Ảnh", "Photo")) } else { time(self.project.media[i].duration) };
            let lw = self.canvas.width(&length, 11.0);
            let badge = Rect::new(x + tw - lw - 12.0 * k, y + th - 20.0 * k, lw + 8.0 * k, 16.0 * k);
            self.canvas.rect(badge, 0xB000_0000, 4.0 * k);
            self.canvas.label(&length, 11.0, badge.x + 4.0 * k, badge.y + badge.h / 2.0, badge.w, TEXT);
            let name = String::from(self.project.media[i].name());
            self.canvas.label(&name, 12.0, x, y + th + 12.0 * k, tw, DIM);
            if missing { self.canvas.centered(tr("Thiếu file", "Missing file"), 13.0, card, WARN); }
            let only_sound = self.project.media[i].w == 0;
            if only_sound && !missing { self.canvas.centered("♪", 28.0, card, DIM); }
            if clipped || !self.canvas.over(card) { continue; }
            self.canvas.cursor = 2;
            if missing {
                self.canvas.tip(card, tr("Bấm để tìm lại file", "Click to find the file"));
                if self.canvas.click(card) { if let Some(p) = platform::open_videos().first() { let p = p.clone(); self.look(&p, After::Relink { id }); } }
                continue;
            }
            let plus = Rect::new(x + tw - 30.0 * k, y + 6.0 * k, 24.0 * k, 24.0 * k);
            let at = self.project.track.clips.len();
            if self.canvas.button(plus, "+", if only_sound { tr("Đặt nhạc tại đầu phát", "Put the music at the playhead") } else { tr("Thêm vào cuối timeline", "Add to the end of the timeline") }, true, true) {
                if only_sound { let t = self.playhead(); self.add_music(id, t); }
                else if self.project.insert_media(id, at) { self.pick(Some(at), None, None); }
            } else if self.canvas.click(card) {
                self.drag = Drag::Media { id, x: self.canvas.mx, y: self.canvas.my, moved: false };
            }
        }
        self.canvas.scrollbar(Rect::new(r.x + r.w - 8.0 * k, top + 4.0 * k, 6.0 * k, (view - 28.0 * k).max(0.0)), self.media_scroll, view, total, false);
        // Over what scrolled under it.
        self.canvas.rect(Rect::new(r.x, r.y, r.w, 48.0 * k), PANEL, 0.0);
        self.canvas.label(if self.waiting.is_empty() { tr("Tư liệu", "Media") } else { tr("Đang đọc…", "Reading…") }, 14.0, r.x + 12.0 * k, r.y + 24.0 * k, 56.0 * k, TEXT);
        let has_clips = !self.project.track.clips.is_empty();
        let mut hrow = Row::new(r.x + 70.0 * k, r.y + 10.0 * k, 28.0 * k, 4.0 * k);
        if self.canvas.button(hrow.take(58.0 * k), tr("+ Chữ", "+ Title"), tr("Thêm chữ tại đầu phát", "Add a title at the playhead"), has_clips, false) { self.add_title(); }
        if self.canvas.button(hrow.take(76.0 * k), tr("Nhãn dán", "Sticker"), tr("Thêm nhãn dán tại đầu phát", "Add a sticker at the playhead"), has_clips, false) { self.side = Side::Stickers; }
        if self.canvas.button(hrow.take(68.0 * k), tr("+ Thêm", "+ Add"), tr("Thêm video, ảnh, nhạc (Ctrl+I)", "Add videos, pictures or music (Ctrl+I)"), true, false) {
            let all = platform::open_videos();
            self.add_files(all, None, 0);
        }
        if count == 0 && self.waiting.is_empty() {
            let card_h = (164.0 * k).min((r.h - 48.0 * k - 40.0 * k).max(122.0 * k));
            let card = Rect::new(r.x + 12.0 * k, top + 12.0 * k, r.w - 24.0 * k, card_h);
            self.canvas.shadow_soft(card, 10.0 * k, 8.0 * k, 0.35);
            self.canvas.box_border(card, SURFACE_LO, BORDER_HI, 10.0 * k);
            let badge = Rect::new(card.x + (card.w - 34.0 * k) / 2.0, card.y + 14.0 * k, 34.0 * k, 34.0 * k);
            self.canvas.box_border(badge, ACCENT_SOFT, BORDER_HI, 9.0 * k);
            self.canvas.centered("↓", 18.0, badge, ACCENT);
            self.canvas.centered(tr("Chưa có tư liệu", "No media yet"), 13.0, Rect::new(card.x + 8.0 * k, card.y + 54.0 * k, card.w - 16.0 * k, 20.0 * k), TEXT);
            self.canvas.centered(tr("Kéo thả video, ảnh, nhạc hoặc .srt vào đây", "Drop video, image, audio, or .srt here"), 11.0, Rect::new(card.x + 8.0 * k, card.y + 74.0 * k, card.w - 16.0 * k, 24.0 * k), TEXT_SUB);
            let btn = Rect::new(card.x + 24.0 * k, card.y + card.h - 44.0 * k, card.w - 48.0 * k, 30.0 * k);
            if self.canvas.button(btn, tr("+ Nhập tư liệu", "+ Import media"), tr("Chọn video, ảnh, nhạc hoặc .srt (Ctrl+I)", "Choose videos, images, audio, or .srt (Ctrl+I)"), true, true) {
                let all = platform::open_videos();
                self.add_files(all, None, 0);
            }
        }
        self.panel_tip(r, 260.0, tr("Mẹo: Giữ Alt khi kéo tắt hít cạnh · F1 phím tắt", "Tip: Hold Alt to bypass snap · F1 shortcuts"));
    }
    /// The picture nearest to `time` of `duration`, or 0.
    fn picture(&self, media: u32, time: i64, duration: i64) -> u64 {
        for p in self.pictures.iter() {
            if p.media == media {
                let n = p.all.len() as i64;
                let i = (time / (duration / n + 1)) as usize;
                let i = if i < p.all.len() { i } else { p.all.len() - 1 };
                return if p.all[i] != 0 { p.all[i] } else { p.all[0] };
            }
        }
        0
    }

    fn timeline(&mut self, r: Rect) {
        let k = self.canvas.k;
        self.canvas.rect(r, BACK, 0.0);
        self.canvas.rect(Rect::new(r.x, r.y, r.w, 40.0 * k), PANEL, 0.0);
        let b = |x: f32, w: f32| Rect::new(x * k, r.y + 6.0 * k, w * k, 28.0 * k);
        let some = !self.project.track.clips.is_empty();
        let chosen = self.chosen().is_some() || self.sound.is_some();
        if self.canvas.button(b(12.0, 56.0), tr("Tách", "Split"), tr("Tách tại đầu phát (Ctrl+B)", "Split at the playhead (Ctrl+B)"), some, false) { self.split(); }
        if self.canvas.button(b(74.0, 52.0), tr("Xóa", "Delete"), tr("Xóa phần đã chọn (Delete)", "Delete the selection (Delete)"), chosen || self.title.is_some() || self.chosen_join().is_some(), false) { self.delete(); }
        let muted = match (self.chosen_clip(), self.chosen_sound()) { (Some(c), _) => c.muted, (_, Some(s)) => s.muted, _ => false };
        if self.canvas.button(b(132.0, 84.0), if muted { tr("Bật tiếng", "Unmute") } else { tr("Tắt tiếng", "Mute") }, tr("Bật hoặc tắt tiếng của clip (Shift+M)", "Mute or unmute the clip (Shift+M)"), chosen, false) { self.mute(); }
        self.volume(r.y, r.w / k);
        self.speed(r.y, r.w / k);
        let right = r.w / k;
        if self.multi.len() > 1 {
            let n = self.multi.len();
            let badge_txt = format!("{} {}", n, tr("clip", "selected"));
            let bw = (self.canvas.width(&badge_txt, 11.5) + 18.0 * k).max(58.0 * k);
            let anchor = if self.recording.is_some() { right - 314.0 } else if !(self.sound.is_some() && right < 840.0) { right - 262.0 } else { right - 184.0 };
            let br = Rect::new(anchor * k - bw, r.y + 8.0 * k, bw, 24.0 * k);
            self.canvas.box_border(br, ACCENT_SOFT, with_alpha(ACCENT, 0.72), 12.0 * k);
            self.canvas.centered(&badge_txt, 11.5, br, ACCENT);
        }
        if let Some((_, _, since)) = &self.recording {
            let secs = since.elapsed().as_secs();
            let lvl = platform::rec_level().clamp(0.0, 1.0);
            let rec_r = b(right - 306.0, 122.0);
            if self.canvas.button(rec_r, &format!("■ {:02}:{:02}", secs / 60, secs % 60), tr("Dừng ghi âm và chèn vào timeline", "Stop recording and insert into timeline"), true, true) {
                self.stop_record();
            }
            let meter = Rect::new(rec_r.x + 6.0 * k, rec_r.y + rec_r.h - 4.0 * k, (rec_r.w - 12.0 * k) * lvl, 2.5 * k);
            self.canvas.rect(meter, 0xFF34_C759, 1.0 * k);
        } else if !(self.sound.is_some() && right < 840.0) {
            if self.canvas.button(b(right - 254.0, 72.0), tr("● Ghi âm", "● Rec"), tr("Ghi âm giọng nói trực tiếp từ micro", "Record voiceover directly from microphone"), some, false) {
                self.start_record();
            }
        }
        if self.canvas.button(b(right - 176.0, 36.0), "−", tr("Thu nhỏ (Ctrl+lăn chuột)", "Zoom out (Ctrl+mouse wheel)"), some, false) { self.zoom_at(self.canvas.w / 2.0, 1.0 / 1.4); }
        if self.canvas.button(b(right - 134.0, 36.0), "+", tr("Phóng to (Ctrl+lăn chuột)", "Zoom in (Ctrl+mouse wheel)"), some, false) { self.zoom_at(self.canvas.w / 2.0, 1.4); }
        if self.canvas.button(b(right - 92.0, 80.0), tr("Vừa khung", "Fit"), tr("Xem cả timeline", "Show the whole timeline"), some, false) { self.fit(); }

        let body = Rect::new(r.x, r.y + 40.0 * k, r.w, r.h - 40.0 * k);
        if self.canvas.over(body) && self.canvas.wheel != 0.0 {
            if self.canvas.ctrl { let f = if self.canvas.wheel > 0.0 { 1.2 } else { 1.0 / 1.2 }; self.zoom_at(self.canvas.mx, f); }
            else { self.scroll -= self.canvas.wheel * 80.0; }
        }
        let long = (self.project.track.duration() as f64 / TICKS as f64) as f32 * self.zoom;
        let most = long + 120.0 - r.w / k;
        if let Drag::Trim { .. } = self.drag {} else { self.scroll = limit(self.scroll, 0.0, if most > 0.0 { most } else { 0.0 }); }
        if self.player.playing() { // turn the page
            let x = self.x_of(self.playhead()) / k;
            if x > r.w / k - 20.0 || x < 0.0 { self.scroll += x - 60.0; if self.scroll < 0.0 { self.scroll = 0.0; } }
        }
        self.ruler(Rect::new(body.x, body.y, body.w, 26.0 * k));
        let extra_s = (self.sound_lanes() - 1) as f32 * 36.0 * k;
        let base = r.y + r.h - FOOT * k - extra_s;
        let mut hit = self.sounds(Rect::new(r.x, base + MUSIC * k, r.w, MUSIC_H * k + extra_s));
        if self.title_lanes() { hit = true; }
        if self.layers() { hit = true; }
        let clips_r = Rect::new(r.x, base + CLIPS * k, r.w, 68.0 * k);
        self.clips(clips_r, body, hit);
        // Semantic NLE track indicator bars along the left edge (V, O, T, A)
        if some {
            let gw = 18.0 * k;
            let bar_w = 3.0 * k;
            self.canvas.rect(Rect::new(r.x, body.y + 26.0 * k, gw, body.h - 26.0 * k), with_alpha(SURFACE_LO, 0.92), 0.0);
            self.canvas.rect(Rect::new(r.x + gw - 1.0, body.y + 26.0 * k, 1.0, body.h - 26.0 * k), BORDER, 0.0);
            let s_lanes = self.sound_lanes();
            let s_h = if s_lanes == 1 { MUSIC_H * k } else { 36.0 * k };
            let mut badges: Vec<(Rect, u32, &str)> = Vec::with_capacity((1 + s_lanes + self.lanes() + self.layer_lanes()) as usize);
            badges.push((clips_r, TRACK_VIDEO, "V"));
            for lane in 0..s_lanes {
                let sr = Rect::new(r.x, base + MUSIC * k + lane as f32 * s_h, r.w, s_h - if s_lanes > 1 { 2.0 * k } else { 0.0 });
                badges.push((sr, TRACK_AUDIO, "A"));
            }
            for lane in 0..self.lanes() {
                badges.push((self.title_row(lane), TRACK_TITLE, "T"));
            }
            for lane in 0..self.layer_lanes() {
                badges.push((self.layer_row(lane), TRACK_LAYER, "O"));
            }
            for (row, col, code) in badges {
                let inner = Rect::new(r.x, row.y + 2.0 * k, gw - 1.0, (row.h - 4.0 * k).max(8.0 * k));
                self.canvas.rect(Rect::new(inner.x, inner.y, bar_w, inner.h), col, 1.5 * k);
                self.canvas.centered(code, 9.5, Rect::new(inner.x + bar_w, inner.y, inner.w - bar_w, inner.h), col);
            }
        }
        // Cinema Tally Playhead: Signal Vermilion vertical line with pill/diamond cap on the ruler
        if some {
            let x = self.x_of(self.playhead()).floor();
            let lw = 2.0 * k.max(1.0);
            self.canvas.rect(Rect::new(x - 1.0, body.y + 16.0 * k, lw + 2.0, body.h - 20.0 * k), with_alpha(BACK, 0.65), 0.0);
            self.canvas.rect(Rect::new(x, body.y + 16.0 * k, lw, body.h - 20.0 * k), ACCENT, 0.0);
            let cx = x + lw * 0.5;
            let cap = Rect::new(cx - 6.0 * k, body.y + 5.0 * k, 12.0 * k, 10.0 * k);
            self.canvas.rect(cap.inset(-1.0 * k), with_alpha(BACK, 0.8), 3.0 * k);
            self.canvas.rect(cap, ACCENT, 2.5 * k);
            self.canvas.diamond(cx, body.y + 16.0 * k, 11.0 * k, ACCENT, true, ACCENT_HI);
            self.canvas.rect(Rect::new(cx - 3.0 * k, body.y + 8.5 * k, 6.0 * k, 2.0 * k), with_alpha(TEXT, 0.85), 1.0 * k);
        }
    }
    /// The volume of what is selected, as a slider from 0 to 200%.
    fn volume(&mut self, top: f32, wide: f32) {
        let k = self.canvas.k;
        let set = match (self.chosen_clip(), self.chosen_sound()) { (Some(c), _) if self.still(&c) => return, (Some(c), _) => c.volume, (_, Some(s)) => s.volume, _ => return };
        let now = match self.drag { Drag::Volume { now, .. } => now, _ => set };
        let y = top + 20.0 * k;
        let tight = self.sound.is_some() && wide < 820.0;
        let place = if tight { (224.0, 70.0) } else { (292.0, 110.0) };
        if !tight { self.canvas.label(tr("Âm lượng", "Volume"), 12.0, 230.0 * k, y, 60.0 * k, DIM); }
        let line = Rect::new(place.0 * k, y - 2.0 * k, place.1 * k, 4.0 * k);
        let part = now as f32 / MAX_VOLUME as f32;
        self.canvas.rect(line, RAISED, 2.0 * k);
        self.canvas.rect(Rect::new(line.x, line.y, line.w * part, line.h), ACCENT, 2.0 * k);
        self.canvas.rect(Rect::new(line.x + line.w / 2.0, line.y - 3.0 * k, k, 10.0 * k), RAISED, 0.0);
        self.canvas.rect(Rect::new(line.x + line.w * part - 6.0 * k, y - 6.0 * k, 12.0 * k, 12.0 * k), TEXT, 6.0 * k);
        self.canvas.label(&format!("{}%", now), 12.0, line.x + line.w + (if tight { 8.0 } else { 14.0 }) * k, y, 44.0 * k, TEXT);
        let grip = Rect::new(line.x - 8.0 * k, top + 6.0 * k, line.w + 16.0 * k, 28.0 * k);
        self.canvas.tip(grip, tr("Kéo, lăn chuột hoặc nhấp đúp để đặt lại 100%", "Drag, scroll, or double-click to reset to 100%"));
        if self.canvas.over(grip) { self.canvas.cursor = 2; }
        let apply_vol = |this: &mut Self, v: u32| {
            if let Some(at) = this.selected { this.project.run(Edit::SetVolume { at, volume: v }); }
            if let Some(l) = this.chosen_layer() { this.project.run(Edit::SetLayer { layer: Layer { clip: Clip { volume: v, ..l.clip }, start: l.start, lane: l.lane } }); }
            if let Some(s) = this.chosen_sound() { this.project.run(Edit::SetSound { sound: Sound { volume: v, ..s } }); }
        };
        if self.canvas.over(grip) && self.canvas.wheel != 0.0 {
            let step = if self.canvas.wheel > 0.0 { 5i32 } else { -5i32 };
            let next_v = (set as i32 + step).clamp(0, MAX_VOLUME as i32) as u32;
            if next_v != set { apply_vol(self, next_v); }
        } else if self.canvas.click(grip) {
            if self.canvas.double_click {
                if set != 100 { apply_vol(self, 100); }
            } else {
                self.drag = Drag::Volume { now: set, line: place };
            }
        }
        if let Some(s) = self.chosen_sound() {
            let rises = s.rise > 0;
            let fades = s.fade > 0;
            let rx = if tight { 338.0 } else { 456.0 };
            let rw = if tight { 64.0 } else { 68.0 };
            if self.canvas.button(Rect::new(rx * k, top + 6.0 * k, rw * k, 28.0 * k), tr("To dần", "Fade in"), tr("Âm thanh to dần trong 2 giây đầu", "Fade audio in over its first 2 seconds"), true, rises) {
                self.project.run(Edit::SetSound { sound: Sound { rise: if rises { 0 } else { FADE }, ..s } });
            }
            let fx = rx + rw + 4.0;
            let fw = if tight { 66.0 } else { 70.0 };
            if self.canvas.button(Rect::new(fx * k, top + 6.0 * k, fw * k, 28.0 * k), tr("Nhỏ dần", "Fade out"), tr("Nhạc nhỏ dần trong 2 giây cuối", "Fade the music out over its last 2 seconds"), true, fades) {
                self.project.run(Edit::SetSound { sound: Sound { fade: if fades { 0 } else { FADE }, ..s } });
            }
            let bx = fx + fw + 4.0;
            let bw = if tight { 68.0 } else { 72.0 };
            if self.canvas.button(Rect::new(bx * k, top + 6.0 * k, bw * k, 28.0 * k), tr("Bắt nhịp", "Beats"), tr("Hiện vạch nhịp nhạc và hít mép vào nhịp", "Show music beat markers and snap to beats"), true, s.beats) {
                self.project.run(Edit::SetSound { sound: Sound { beats: !s.beats, ..s } });
            }
        }
    }
    /// The speed of the clip that is selected. In a narrow window there is no room for the word.
    fn speed(&mut self, top: f32, wide: f32) {
        let k = self.canvas.k;
        let set = match self.chosen_clip() { Some(c) if !self.still(&c) => c.speed, _ => return };
        let now = match self.drag { Drag::Speed { now, .. } => now, _ => set };
        let y = top + 20.0 * k;
        let place = if wide >= 860.0 { (520.0, 110.0) } else { (470.0, 60.0) };
        if wide >= 860.0 { self.canvas.label(tr("Tốc độ", "Speed"), 12.0, 466.0 * k, y, 50.0 * k, DIM); }
        let line = Rect::new(place.0 * k, y - 2.0 * k, place.1 * k, 4.0 * k);
        let part = SPEEDS.iter().take_while(|s| **s < now).count() as f32 / (SPEEDS.len() - 1) as f32;
        self.canvas.rect(line, RAISED, 2.0 * k);
        self.canvas.rect(Rect::new(line.x, line.y, line.w * part, line.h), ACCENT, 2.0 * k);
        self.canvas.rect(Rect::new(line.x + line.w / 2.0, line.y - 3.0 * k, k, 10.0 * k), RAISED, 0.0);
        self.canvas.rect(Rect::new(line.x + line.w * part - 6.0 * k, y - 6.0 * k, 12.0 * k, 12.0 * k), TEXT, 6.0 * k);
        self.canvas.label(&times(now), 12.0, line.x + line.w + 12.0 * k, y, 40.0 * k, TEXT);
        let grip = Rect::new(line.x - 8.0 * k, top + 6.0 * k, line.w + 16.0 * k, 28.0 * k);
        self.canvas.tip(grip, tr("Kéo, lăn chuột hoặc nhấp đúp để đặt lại 1x", "Drag, scroll, or double-click to reset to 1x"));
        if self.canvas.over(grip) { self.canvas.cursor = 2; }
        let apply_speed = |this: &mut Self, sp: u32| {
            if let Some(at) = this.selected { this.set_speed(at, sp); }
            if let Some(l) = this.chosen_layer() {
                if l.clip.speed != sp && !this.project.set_layer_speed(l.clip.id, sp) { this.say(tr("Không đủ chỗ trên đường này cho tốc độ đó", "There is no room on this lane for that speed")); }
            }
        };
        if self.canvas.over(grip) && self.canvas.wheel != 0.0 {
            let idx = SPEEDS.iter().take_while(|s| **s < set).count() as i32;
            let next_i = (idx + if self.canvas.wheel > 0.0 { 1 } else { -1 }).clamp(0, SPEEDS.len() as i32 - 1) as usize;
            let sp = SPEEDS[next_i];
            if sp != set { apply_speed(self, sp); }
        } else if self.canvas.click(grip) {
            if self.canvas.double_click {
                if set != 100 { apply_speed(self, 100); }
            } else {
                self.drag = Drag::Speed { now: set, line: place };
            }
        }
        // Freeze Frame & Reverse buttons for selected main video clips.
        if self.selected.is_some() {
            let x0 = place.0 + place.1 + 52.0;
            let roomy = wide >= 1080.0;
            let bw = if roomy { 76.0 } else { 28.0 };
            if x0 + bw * 2.0 + 10.0 < wide - 260.0 {
                if self.canvas.button(Rect::new(x0 * k, top + 6.0 * k, bw * k, 28.0 * k), if roomy { tr("Dừng hình", "Freeze") } else { "❄" }, tr("Chèn khung dừng hình 3 giây tại đầu phát", "Insert a 3 s freeze frame at the playhead"), true, false) {
                    self.freeze_clip();
                }
                if self.canvas.button(Rect::new((x0 + bw + 4.0) * k, top + 6.0 * k, bw * k, 28.0 * k), if roomy { tr("Tua ngược", "Reverse") } else { "↺" }, tr("Tạo bản tua ngược mượt cả hình và tiếng", "Create a smooth reversed copy (video & audio)"), true, false) {
                    self.start_reverse();
                }
            }
        }
    }
    fn zoom_at(&mut self, x: f32, by: f32) {
        let t = self.time_at(x);
        self.zoom = limit(self.zoom * by, 0.2, 600.0);
        self.scroll += (self.x_of(t) - x) / self.canvas.k;
    }
    fn ruler(&mut self, r: Rect) {
        let k = self.canvas.k;
        let steps = [1i64, 2, 5, 10, 30, 60, 300, 600, 1800, 3600];
        let mut step = 7200;
        for s in steps.iter().rev() { if *s as f32 * self.zoom >= 70.0 { step = *s; } }
        let sub: i64 = if step == 1 && self.zoom >= 300.0 { 10 } else if step == 1 && self.zoom >= 180.0 { 5 } else if step == 1 && self.zoom >= 100.0 { 2 } else { 0 };
        let first = self.time_at(0.0) / TICKS / step * step;
        let mut t = if first < 0 { 0 } else { first };
        loop {
            let x = self.x_of(t * TICKS);
            if x > r.w { break; }
            self.canvas.rect(Rect::new(x.floor(), r.y + 16.0 * k, 1.0, 10.0 * k), BORDER_HI, 0.0);
            let s = if t >= 3600 { format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60) } else { format!("{:02}:{:02}", t / 60, t % 60) };
            self.canvas.label(&s, 11.0, x + 4.0 * k, r.y + 12.0 * k, 60.0 * k, DIM);
            if sub > 0 {
                for m in 1..sub {
                    let mx = self.x_of(t * TICKS + m * TICKS / sub);
                    if mx > r.w { break; }
                    if mx < 0.0 { continue; }
                    let mid = sub == 10 && m == 5;
                    let th = if mid { 7.0 * k } else { 4.5 * k };
                    let col = if mid { BORDER_HI } else { BORDER };
                    self.canvas.rect(Rect::new(mx.floor(), r.y + 26.0 * k - th, 1.0, th), col, 0.0);
                }
            }
            t += step;
        }
        // Timeline markers along the top of the ruler
        for m in self.markers.items() {
            let mx = self.x_of(from_100ns(m.time_100ns));
            if mx < -12.0 * k || mx > r.w + 12.0 * k { continue; }
            let col = ACCENT;
            // Subtle vertical tick down through the ruler
            self.canvas.rect(Rect::new(mx.floor(), r.y + 8.0 * k, 1.0 * k.max(1.0), r.h - 8.0 * k), with_alpha(col, 0.55), 0.0);
            // Crisp pin flag head + downward diamond tip
            let head = Rect::new(mx - 4.5 * k, r.y + 1.0 * k, 9.0 * k, 5.5 * k);
            self.canvas.rect(head.inset(-0.5 * k), with_alpha(BACK, 0.85), 1.5 * k);
            self.canvas.rect(head, col, 1.0 * k);
            self.canvas.diamond(mx, r.y + 6.5 * k, 7.0 * k, col, true, ACCENT_HI);
            self.canvas.rect(Rect::new(mx - 2.0 * k, r.y + 2.5 * k, 4.0 * k, 1.5 * k), with_alpha(TEXT, 0.82), 0.75 * k);
            if !m.label.is_empty() {
                self.canvas.tip(Rect::new(mx - 7.0 * k, r.y, 14.0 * k, r.h), &m.label);
            }
        }
    }

    /// The layers' lanes. Returns whether the mouse went down on a layer.
    fn layers(&mut self) -> bool {
        let k = self.canvas.k;
        let end = self.project.track.duration();
        let drops = matches!(self.drag, Drag::Media { .. });
        for lane in 0..self.layer_lanes() {
            let r = self.layer_row(lane);
            let here = drops && self.over_lane() == Some(lane);
            self.canvas.rect(r, if here { RAISED } else { SURFACE_LO }, 0.0);
            if drops && !self.project.track.layers.iter().any(|l| l.lane == lane) {
                let x = self.x_of(0).max(0.0) + 8.0 * k;
                self.canvas.label(tr("Thả vào đây để đè lên video", "Drop it here to lay it over the video"), 12.0, x, r.y + r.h / 2.0, r.w, if here { TEXT } else { DIM });
            }
        }
        let mut hit = false;
        for i in 0..self.project.track.layers.len() {
            let l = self.layer_now(i);
            let c = l.clip.clone();
            let r = self.layer_row(l.lane);
            let (x0, x1) = (self.x_of(l.start), self.x_of(l.end()));
            if x1 < 0.0 || x0 > r.w { continue; }
            let box_ = Rect::new(x0 + 1.0, r.y + k, x1 - x0 - 2.0, r.h - 2.0 * k);
            let (name, duration, missing) = match self.project.find(c.media) { Some(m) => (String::from(m.name()), m.duration, m.missing), None => continue };
            let chosen = self.layer == Some(c.id) || self.is_picked(Pick::Layer(c.id));
            let base_col = if missing { WARN } else { TRACK_LAYER };
            if chosen { self.canvas.rect(box_.inset(-2.0 * k), base_col, 7.0 * k); }
            self.canvas.box_border(box_, lerp_color(CARD, base_col, 0.22), with_alpha(base_col, 0.45), 5.0 * k);
            self.canvas.rect(Rect::new(box_.x + 2.0 * k, box_.y, (box_.w - 4.0 * k).max(0.0), 2.0 * k), base_col, 1.0 * k);
            self.canvas.rect(Rect::new(box_.x, box_.y + 2.0 * k, 3.0 * k, (box_.h - 4.0 * k).max(0.0)), base_col, 1.5 * k);
            let h = box_.h - 4.0 * k;
            let shown = Rect::new(box_.x + 10.0 * k, box_.y + 2.0 * k, (h * 16.0 / 9.0).min(box_.w - 20.0 * k), h);
            let tex = self.picture(c.media, c.from, duration);
            if tex != 0 && shown.w >= 1.0 { self.canvas.picture(tex, shown, 0.0, shown.w / (h * 16.0 / 9.0), 0.0, look(&self.view_now(&c).values(c.from))); }
            let label = if missing { format!("{}: {}", tr("Thiếu file", "Missing file"), name) } else if c.muted { format!("({}) {}", tr("tắt tiếng", "muted"), name) }
                else if c.volume != 100 { format!("{}%  {}", c.volume, name) } else { name };
            let label = if c.speed != 100 { format!("{}  {}", times(c.speed), label) } else { label };
            let left = (shown.x + shown.w.max(0.0) + 8.0 * k).max(8.0 * k);
            self.canvas.label(&label, 11.0, left, box_.y + box_.h / 2.0, box_.x + box_.w - left - 8.0 * k, TEXT);
            if l.end() > end { // not seen
                let from = if l.start > end { x0 } else { self.x_of(end) };
                self.canvas.rect(Rect::new(from, box_.y, x1 - from, box_.h), with_alpha(BACK, 0.72), 0.0);
            }
            if chosen { for x in [box_.x, box_.x + box_.w - 4.0 * k] { self.canvas.rect(Rect::new(x, box_.y + 6.0 * k, 4.0 * k, box_.h - 12.0 * k), TEXT, 2.0 * k); } }
            if self.keys(&c, l.start, box_, chosen) { hit = true; continue; }
            if !self.canvas.over(box_) { continue; }
            let mx = self.canvas.mx;
            let part = part_at(box_, mx, k);
            if let Drag::None = self.drag { self.canvas.cursor = if part == Part::Middle { 2 } else { 1 }; }
            if self.canvas.pressed {
                hit = true;
                if self.canvas.ctrl { self.toggle_pick(Pick::Layer(c.id)); }
                else {
                    self.pick_layer(c.id);
                    self.player.set_playing(false);
                    self.drag = Drag::Layer { old: l.clone(), now: l, part, x: mx, y: self.canvas.my, mark: self.playhead(), sideways: true };
                }
            }
        }
        hit
    }
    /// The keys of a clip that begins at `start`, along the bottom of its box. Those of the selected one can be taken hold of.
    /// Returns whether the mouse is on one.
    fn keys(&mut self, c: &Clip, start: i64, box_: Rect, chosen: bool) -> bool {
        let k = self.canvas.k;
        let y = box_.y + box_.h - 9.0 * k;
        let mut hit = false;
        for t in self.view_now(c).moments() {
            if t < c.from || t > c.from + c.span() { continue; } // cut off for now
            let x = self.x_of(start + lasting(t - c.from, c.speed));
            if x < -10.0 * k || x > self.canvas.w + 10.0 * k { continue; }
            let on = chosen && match self.drag { Drag::Key { now, .. } => now == t, _ => self.key == Some(t) };
            self.canvas.diamond(x, y, 14.0 * k, BACK, true, BACK);
            self.canvas.diamond(x, y, 10.0 * k, if on { ACCENT } else if chosen { TEXT } else { DIM }, true, BACK);
            let b = Rect::new(x - 7.0 * k, y - 8.0 * k, 14.0 * k, 16.0 * k);
            if !chosen || !self.canvas.over(b) || !box_.inset(-6.0 * k).has(self.canvas.mx, self.canvas.my) { continue; }
            if !matches!(self.drag, Drag::None) { continue; }
            hit = true;
            self.canvas.cursor = 2;
            self.canvas.tip(b, tr("Bấm để đổi đường cong, kéo để dời, Delete để xóa", "Click for its curve, drag to move it, Delete to remove it"));
            if self.canvas.pressed {
                self.player.set_playing(false);
                self.key = Some(t);
                self.drag = Drag::Key { at: t, now: t, x: self.canvas.mx, moved: false };
            }
        }
        hit
    }
    /// The titles' lanes. Returns whether the mouse went down on a title.
    fn title_lanes(&mut self) -> bool {
        let k = self.canvas.k;
        if self.project.track.clips.is_empty() { return false; }
        for l in 0..self.lanes() { let r = self.title_row(l); self.canvas.rect(r, SURFACE_LO, 0.0); }
        let end = self.project.track.duration();
        let mut hit = false;
        for i in 0..self.project.track.titles.len() {
            let t = self.title_now(i);
            let r = self.title_row(t.lane);
            let (x0, x1) = (self.x_of(t.start), self.x_of(t.end()));
            if x1 < 0.0 || x0 > r.w { continue; }
            let box_ = Rect::new(x0 + 1.0, r.y + 2.0 * k, x1 - x0 - 2.0, r.h - 4.0 * k);
            let chosen = self.title == Some(t.id) || self.is_picked(Pick::Title(t.id));
            if chosen { self.canvas.rect(box_.inset(-2.0 * k), TRACK_TITLE, 7.0 * k); }
            self.canvas.box_border(box_, lerp_color(CARD, TRACK_TITLE, 0.22), with_alpha(TRACK_TITLE, 0.55), 5.0 * k);
            self.canvas.rect(Rect::new(box_.x, box_.y + 2.0 * k, 3.0 * k, (box_.h - 4.0 * k).max(0.0)), TRACK_TITLE, 1.5 * k);
            let left = if box_.x < 0.0 { 8.0 * k } else { box_.x + 8.0 * k };
            let line = match t.text.split('\n').find(|l| !l.trim().is_empty()) { Some(l) => l, None => "" };
            let mut short = String::new();
            for c in line.chars().take(60) { short.push(c); }
            self.canvas.label(&short, 12.0, left, box_.y + box_.h / 2.0, box_.x + box_.w - left - 6.0 * k, TEXT);
            if t.end() > end { // not seen
                let from = if t.start > end { x0 } else { self.x_of(end) };
                self.canvas.rect(Rect::new(from, box_.y, x1 - from, box_.h), with_alpha(BACK, 0.72), 0.0);
            }
            if chosen { for x in [box_.x, box_.x + box_.w - 4.0 * k] { self.canvas.rect(Rect::new(x, box_.y + 5.0 * k, 4.0 * k, box_.h - 10.0 * k), TEXT, 2.0 * k); } }
            if !self.canvas.over(r) || !box_.has(self.canvas.mx, self.canvas.my) { continue; }
            let mx = self.canvas.mx;
            let part = part_at(box_, mx, k);
            if let Drag::None = self.drag { self.canvas.cursor = if part == Part::Middle { 2 } else { 1 }; }
            if self.canvas.pressed {
                hit = true;
                if self.canvas.ctrl { self.toggle_pick(Pick::Title(t.id)); }
                else {
                    self.pick(None, None, Some(t.id));
                    self.player.set_playing(false);
                    self.drag = Drag::Title { id: t.id, was: (t.start, t.len), now: (t.start, t.len), part, x: mx, y: self.canvas.my, lane: t.lane, sideways: true };
                }
            }
        }
        hit
    }
    /// Returns whether the mouse went down on a sound.
    fn sounds(&mut self, r: Rect) -> bool {
        let k = self.canvas.k;
        if self.project.track.clips.is_empty() { return false; }
        let lanes = self.sound_lanes();
        let row_h = if lanes == 1 { r.h } else { 36.0 * k };
        for lane in 0..lanes {
            let rr = Rect::new(r.x, r.y + lane as f32 * row_h, r.w, row_h - if lanes > 1 { 2.0 * k } else { 0.0 });
            self.canvas.rect(rr, if lane % 2 == 0 { SURFACE_LO } else { BACK }, 0.0);
        }
        if self.project.track.music.is_empty() {
            let x = self.x_of(0) + 8.0 * k;
            self.canvas.label(tr("Kéo nhạc vào đây", "Drag music here"), 12.0, if x < 8.0 * k { 8.0 * k } else { x }, r.y + row_h / 2.0, r.w, DIM);
        }
        let end = self.project.track.duration();
        let mut hit = false;
        for i in 0..self.project.track.music.len() {
            let mut s = self.project.track.music[i];
            if let Drag::Sound { now, .. } = self.drag { if now.id == s.id { s = now; } }
            let row = Rect::new(r.x, r.y + s.lane as f32 * row_h, r.w, row_h - if lanes > 1 { 2.0 * k } else { 0.0 });
            let (x0, x1) = (self.x_of(s.start), self.x_of(s.end()));
            if x1 < 0.0 || x0 > r.w { continue; }
            let box_ = Rect::new(x0 + 1.0, row.y + 2.0 * k, x1 - x0 - 2.0, row.h - 4.0 * k);
            let (name, missing) = match self.project.find(s.media) { Some(m) => (String::from(m.name()), m.missing), None => continue };
            let chosen = self.sound == Some(s.id) || self.is_picked(Pick::Sound(s.id));
            let base_col = if missing { WARN } else { TRACK_AUDIO };
            if chosen { self.canvas.rect(Rect::new(box_.x - 2.0 * k, box_.y - 2.0 * k, box_.w + 4.0 * k, box_.h + 4.0 * k), base_col, 7.0 * k); }
            self.canvas.box_border(box_, lerp_color(CARD, base_col, 0.16), with_alpha(base_col, 0.42), 5.0 * k);
            self.canvas.rect(Rect::new(box_.x + 2.0 * k, box_.y, (box_.w - 4.0 * k).max(0.0), 2.0 * k), base_col, 1.0 * k);
            // One bar for each 3 pixels, as high as the loudest sample in them.
            let step = 3.0 * k;
            let tall = box_.h - 18.0 * k;
            let mut x = if box_.x < 0.0 { 0.0 } else { (box_.x / step).ceil() * step };
            let gain = if s.muted { 0.0 } else { s.volume as f32 / 100.0 };
            while x + step < box_.x + box_.w && x < r.w {
                let a = self.peak_at(s.from + self.time_at(x) - s.start);
                let b = self.peak_at(s.from + self.time_at(x + step) - s.start);
                let mut p = 0u8;
                for w in self.waves.iter() {
                    if w.media == s.media { for i in a..if b > a { b } else { a + 1 } { if i < w.peaks.len() && w.peaks[i] > p { p = w.peaks[i]; } } }
                }
                let now_t = self.time_at(x);
                let into = now_t - s.start;
                let left = (if s.end() < end { s.end() } else { end }) - now_t;
                let mut g = gain;
                if into < s.rise { g *= if into > 0 { (into as f64 / s.rise as f64) as f32 } else { 0.0 }; }
                if left < s.fade { g *= if left > 0 { (left as f64 / s.fade as f64) as f32 } else { 0.0 }; }
                let h = p as f32 / 255.0 * g;
                let h = if h > 1.0 { tall } else { h.sqrt() * tall };
                if h >= 1.0 { self.canvas.rect(Rect::new(x, box_.y + box_.h - 2.0 * k - h, 2.0 * k, h), with_alpha(TRACK_AUDIO, 0.88), 0.0); }
                x += step;
            }
            if s.beats {
                if let Some(w) = self.waves.iter().find(|w| w.media == s.media) {
                    let limit = s.end().min(end);
                    for &b in w.beats.iter() {
                        let t = s.start + b - s.from;
                        if t < s.start || t > limit { continue; }
                        let bx = self.x_of(t).floor();
                        if bx < box_.x || bx > box_.x + box_.w || bx < 0.0 || bx > r.w { continue; }
                        self.canvas.rect(Rect::new(bx, box_.y + 14.0 * k, 1.0, box_.h - 16.0 * k), with_alpha(ACCENT, 0.68), 0.0);
                        self.canvas.rect(Rect::new(bx - 2.0 * k, box_.y + box_.h - 5.0 * k, 5.0 * k, 5.0 * k), ACCENT, 2.5 * k);
                    }
                }
            }
            let left = if box_.x < 0.0 { 6.0 * k } else { box_.x + 6.0 * k };
            let label = if missing { format!("{}: {}", tr("Thiếu file", "Missing file"), name) } else if s.muted { format!("({}) {}", tr("tắt tiếng", "muted"), name) }
                else if s.volume != 100 { format!("{}%  {}", s.volume, name) } else { name };
            self.canvas.label(&label, 11.0, left, box_.y + 8.0 * k, box_.x + box_.w - left - 4.0 * k, TEXT);
            if s.end() > end { // not heard
                let from = if s.start > end { x0 } else { self.x_of(end) };
                self.canvas.rect(Rect::new(from, box_.y, x1 - from, box_.h), with_alpha(BACK, 0.72), 0.0);
            }
            if chosen {
                for x in [box_.x, box_.x + box_.w - 5.0 * k] { self.canvas.rect(Rect::new(x, row.y + 8.0 * k, 5.0 * k, row.h - 16.0 * k), TEXT, 2.0 * k); }
            }
            if !self.canvas.over(r) || !box_.has(self.canvas.mx, self.canvas.my) { continue; }
            let mx = self.canvas.mx;
            let part = part_at(box_, mx, k);
            if let Drag::None = self.drag { self.canvas.cursor = if part == Part::Middle { 2 } else { 1 }; }
            if self.canvas.pressed {
                hit = true;
                if self.canvas.ctrl { self.toggle_pick(Pick::Sound(s.id)); }
                else {
                    self.pick(None, Some(s.id), None);
                    self.player.set_playing(false);
                    self.drag = Drag::Sound { old: s, now: s, part, x: mx };
                }
            }
        }
        hit
    }
    fn peak_at(&self, t: i64) -> usize { if t < 0 { 0 } else { (t / (TICKS / PEAKS)) as usize } }
    /// Timeline timestamps of visible beat markers across all music clips that have beat snapping enabled.
    fn beat_marks(&self) -> Vec<i64> {
        let mut out = Vec::new();
        let end = self.project.track.duration();
        for s in self.project.track.music.iter() {
            if !s.beats { continue; }
            if let Some(w) = self.waves.iter().find(|w| w.media == s.media) {
                let lim = s.end().min(end);
                for &b in w.beats.iter() {
                    let t = s.start + b - s.from;
                    if t >= s.start && t <= lim { out.push(t); }
                }
            }
        }
        out
    }
    /// The clips' edges, the playhead, active beats and the beginning attract what comes near. Hold Alt to bypass.
    fn snap(&self, t: i64) -> (i64, Option<i64>) {
        if self.canvas.alt { return (t, None); }
        let near = ((8.0 / self.zoom) as f64 * TICKS as f64) as i64;
        let mut best = near;
        let mut to = None;
        let mut edge = 0;
        let mut look = |x: i64| { if (x - t).abs() < best { best = (x - t).abs(); to = Some(x); } };
        look(self.playhead());
        look(0);
        for c in self.project.track.clips.iter() { edge += c.len; look(edge); }
        for b in self.beat_marks() { look(b); }
        match to { Some(x) => (x, Some(x)), None => (t, None) }
    }
    /// Draws a subtle vertical accent guide line across the timeline when snapping triggers during drag.
    fn draw_snap_line(&mut self, t: i64) {
        let k = self.canvas.k;
        let x = self.x_of(t).floor();
        if x < 0.0 || x > self.canvas.w { return; }
        let foot = self.foot() * k;
        let top = self.canvas.h - foot + 40.0 * k;
        let h = foot - 46.0 * k;
        self.canvas.rect(Rect::new(x, top, 1.5 * k.max(1.0), h), with_alpha(ACCENT, 0.85), 0.0);
    }
    /// The start and length of what is dragged on a lane, `by` later than it was. `first..last` is as far as its edges may
    /// go. When all of it moves, there may be something in the way still.
    fn stretched(&self, was: (i64, i64), part: Part, by: i64, first: i64, last: i64) -> (i64, i64, Option<i64>) {
        let clamp = |t: i64, a: i64, b: i64| if t < a { a } else if t > b { b } else { t };
        let (start, len) = was;
        let end = start + len;
        match part {
            Part::Middle => {
                let t = to_grid(start + by);
                let (a, sa) = self.snap(t);
                let (b, sb) = self.snap(t + len);
                let (t, line) = if sa.is_some() { (a, sa) } else { (b - len, sb) };
                (if t < 0 { 0 } else { t }, len, line)
            }
            Part::Left => {
                let (snapped, line) = self.snap(to_grid(start + by));
                let t = clamp(snapped, first, end - MIN_LEN);
                (t, end - t, if t == snapped { line } else { None })
            }
            Part::Right => {
                let (snapped, line) = self.snap(to_grid(end + by));
                let e = clamp(snapped, start + MIN_LEN, last);
                (start, e - start, if e == snapped { line } else { None })
            }
        }
    }
    fn dragged_sound(&self, old: Sound, part: Part, by: i64) -> (Sound, Option<i64>) {
        let all = self.project.track.sound_lane(old.lane);
        let at = match all.iter().position(|s| s.id == old.id) { Some(i) => i, None => return (old, None) };
        let (low, high) = around(&all, at);
        let first = if low > old.start - old.from { low } else { old.start - old.from };
        let whole = match self.project.find(old.media) { Some(m) => old.start + m.duration - old.from, None => old.end() };
        let (start, len, line) = self.stretched((old.start, old.len), part, by, first, if whole < high { whole } else { high });
        let s = match part {
            Part::Middle => Sound { start: room(&all, start, len, old.id), ..old },
            _ => Sound { start, len, from: old.from + start - old.start, ..old },
        };
        (s, line)
    }
    fn dragged_layer(&self, old: Layer, part: Part, by: i64, lane: u32) -> (Layer, Option<i64>) {
        let all = self.project.track.layer_lane(lane);
        let c = old.clip.clone();
        if part == Part::Middle {
            let (s, line) = if by == 0 { (old.start, None) } else { let r = self.stretched((old.start, c.len), part, by, 0, 0); (r.0, r.2) };
            return (Layer { start: room(&all, s, c.len, c.id), lane, ..old }, line);
        }
        let at = match all.iter().position(|l| l.clip.id == c.id) { Some(i) => i, None => return (old, None) };
        let (low, high) = around(&all, at);
        let whole = match self.project.find(c.media) { Some(m) => lasting(m.duration - c.from, c.speed), None => c.len };
        let (start, len, line) = self.stretched((old.start, c.len), part, by, low.max(old.start - lasting(c.from, c.speed)), high.min(old.start + whole));
        (Layer { start, clip: Clip { from: (c.from + span(start - old.start, c.speed)).max(0), len, ..c }, ..old }, line)
    }
    fn dragged_title(&self, id: u32, was: (i64, i64), part: Part, by: i64, lane: u32) -> ((i64, i64), Option<i64>) {
        let all = self.project.track.lane(lane);
        if part == Part::Middle {
            let (s, line) = if by == 0 { (was.0, None) } else { let r = self.stretched(was, part, by, 0, 0); (r.0, r.2) };
            return ((room(&all, s, was.1, id), was.1), line);
        }
        let at = match all.iter().position(|t| t.id == id) { Some(i) => i, None => return (was, None) };
        let (low, high) = around(&all, at);
        let (s, len, line) = self.stretched(was, part, by, low, high);
        ((s, len), line)
    }

    fn clips(&mut self, r: Rect, body: Rect, taken: bool) {
        let k = self.canvas.k;
        // While the left edge is dragged the right one stays where it is, and the edge follows the mouse.
        let shift = match &self.drag { Drag::Trim { at, old, left: true, .. } => old.len - self.project.track.clips[*at].len, _ => 0 };
        let mut t = shift;
        let mut hit = taken;
        // The buttons between the clips lie over their edges, so they come first; they are drawn at the end.
        let mut buttons: Vec<(usize, Rect)> = Vec::new();
        let still = match self.drag { Drag::None | Drag::Length { .. } | Drag::Seek => true, _ => false };
        if still {
            let mut t = 0;
            for i in 0..self.project.track.clips.len() {
                let c = &self.project.track.clips[i];
                let x = self.x_of(t);
                t += c.len;
                if i == 0 || x < -20.0 * k || x > r.w + 20.0 * k { continue; }
                let short = if c.len < self.project.track.clips[i - 1].len { c.len } else { self.project.track.clips[i - 1].len };
                if (short as f64 / TICKS as f64) as f32 * self.zoom < 40.0 && self.join != Some(c.id) { continue; } // no room
                buttons.push((i, Rect::new(x - 10.0 * k, r.y + 32.0 * k, 20.0 * k, 20.0 * k)));
            }
        }
        let on_button = match buttons.iter().find(|b| self.canvas.over(b.1)) { Some(b) => Some(b.0), None => None };
        if let Some(at) = on_button { if self.canvas.pressed { hit = true; self.press_join(at); } }
        let over_track = self.canvas.over(r) && on_button.is_none();
        for i in 0..self.project.track.clips.len() {
            let c = self.project.track.clips[i].clone();
            let start = t;
            let (x0, x1) = (self.x_of(t), self.x_of(t + c.len));
            t += c.len;
            if x1 < 0.0 || x0 > r.w { continue; }
            let box_ = Rect::new(x0 + 1.0, r.y, x1 - x0 - 2.0, r.h);
            let (name, duration, missing) = match self.project.find(c.media) { Some(m) => (String::from(m.name()), m.duration, m.missing), None => continue };
            let chosen = self.selected == Some(i) || self.is_picked(Pick::Clip(c.id));
            let base_col = if missing { WARN } else { TRACK_VIDEO };
            if chosen { self.canvas.rect(Rect::new(box_.x - 2.0 * k, box_.y - 2.0 * k, box_.w + 4.0 * k, box_.h + 4.0 * k), base_col, 7.0 * k); }
            self.canvas.box_border(box_, lerp_color(CARD, base_col, 0.14), with_alpha(base_col, 0.38), 5.0 * k);
            self.canvas.rect(Rect::new(box_.x + 2.0 * k, box_.y, (box_.w - 4.0 * k).max(0.0), 2.5 * k), base_col, 1.0 * k);
            let view = self.view_now(&c);
            let tile = 80.0 * k;
            let strip = Rect::new(box_.x + 2.0 * k, r.y + 20.0 * k, box_.w - 4.0 * k, 45.0 * k);
            let mut x = strip.x;
            if x < 0.0 { x += (-x / tile).floor() * tile; }
            while x < strip.x + strip.w && x < r.w {
                let room = strip.x + strip.w - x;
                let w = if room < tile { room } else { tile };
                let into = ((x - x0) / k / self.zoom) as f64 * TICKS as f64;
                let at = c.at(into as i64);
                let tex = self.picture(c.media, at, duration);
                if tex != 0 && w >= 1.0 { self.canvas.picture(tex, Rect::new(x, strip.y, w, strip.h), 0.0, w / tile, 0.0, look(&view.values(at))); }
                x += tile;
            }
            let left = if box_.x < 0.0 { 6.0 * k } else { box_.x + 6.0 * k };
            let label = if missing { format!("{}: {}", tr("Thiếu file", "Missing file"), name) } else if c.muted { format!("({}) {}", tr("tắt tiếng", "muted"), name) }
                else if c.volume != 100 { format!("{}%  {}", c.volume, name) } else { name };
            let label = if c.speed != 100 { format!("{}  {}", times(c.speed), label) } else { label };
            self.canvas.label(&label, 11.0, left, r.y + 10.0 * k, box_.x + box_.w - left - 4.0 * k, TEXT);
            let edge = if box_.w > 30.0 * k { 8.0 * k } else { box_.w / 4.0 };
            if chosen {
                for x in [box_.x, box_.x + box_.w - 5.0 * k] { self.canvas.rect(Rect::new(x, r.y + 18.0 * k, 5.0 * k, r.h - 36.0 * k), TEXT, 2.0 * k); }
            }
            if on_button.is_none() && self.keys(&c, start, box_, chosen) { hit = true; continue; }
            if !over_track || !box_.has(self.canvas.mx, self.canvas.my) { continue; }
            let mx = self.canvas.mx;
            let (on_left, on_right) = (mx < box_.x + edge, mx >= box_.x + box_.w - edge);
            if let Drag::None = self.drag { self.canvas.cursor = if on_left || on_right { 1 } else { 2 }; }
            if self.canvas.pressed {
                hit = true;
                if self.canvas.ctrl { self.toggle_pick(Pick::Clip(c.id)); }
                else {
                    self.pick(Some(i), None, None);
                    self.player.set_playing(false);
                    let mark = self.playhead();
                    self.drag = if on_left || on_right { Drag::Trim { at: i, old: c, left: on_left, x: mx, mark } }
                        else { Drag::Clip { at: i, grab: mx - x0, x: mx, moved: false } };
                }
            }
        }
        for (i, b) in buttons.iter() {
            let c = self.project.track.clips[*i].clone();
            let over = on_button == Some(*i);
            if let Some((_, half)) = self.project.track.joined(*i) {
                let mid = b.x + b.w / 2.0;
                let half = (half as f64 / TICKS as f64) as f32 * self.zoom * k;
                self.canvas.rect(Rect::new(mid - half, r.y + 20.0 * k, half * 2.0, 45.0 * k), if self.join == Some(c.id) { with_alpha(ACCENT, 0.50) } else { with_alpha(BACK, 0.45) }, 4.0 * k);
            }
            let on = c.join.is_some();
            self.canvas.rect(b.inset(-1.5 * k), BACK, 8.0 * k);
            self.canvas.rect(*b, if on { ACCENT } else if over { HOVER } else { RAISED }, 6.0 * k);
            let name = match c.join { Some(j) => j.kind.glyph(), None => "+" };
            self.canvas.centered(name, 12.0, *b, if on { INK } else { TEXT });
            self.canvas.tip(*b, if on { tr("Đổi chuyển cảnh", "Change the transition") } else { tr("Thêm chuyển cảnh", "Add a transition") });
            if over { self.canvas.cursor = 2; }
        }
        if self.canvas.click(body) && !hit {
            // On the ruler what is selected stays so, to split it where the playhead goes.
            if self.canvas.my > body.y + 26.0 * k { self.pick(None, None, None); }
            if !self.project.track.clips.is_empty() { self.drag = Drag::Seek; }
        }
    }

    /// Carries on what the mouse is dragging, and draws it.
    fn dragged(&mut self) {
        let (mx, my, k) = (self.canvas.mx, self.canvas.my, self.canvas.k);
        let far = 4.0 * k;
        let on_timeline = my > self.canvas.h - self.foot() * k;
        match self.drag.clone() {
            Drag::None => return,
            Drag::Seek => {
                let mut t = self.time_at(mx);
                let mut snapped = None;
                if !self.canvas.alt {
                    let mut best = 7.0 * k;
                    let mut edge = 0;
                    for i in 0..self.project.track.clips.len() + 1 {
                        let d = (self.x_of(edge) - mx).abs();
                        if d < best { best = d; t = edge; snapped = Some(edge); }
                        if i < self.project.track.clips.len() { edge += self.project.track.clips[i].len; }
                    }
                    if let Some(c) = self.chosen_clip() { // its keys hold on to the playhead, too
                        let start = self.when(c.id).0;
                        for m in c.view.moments() {
                            if m < c.from || m > c.from + c.span() { continue; }
                            let to = start + lasting(m - c.from, c.speed);
                            let d = (self.x_of(to) - mx).abs();
                            if d < best { best = d; t = to; snapped = Some(to); }
                        }
                    }
                    for b in self.beat_marks() {
                        let d = (self.x_of(b) - mx).abs();
                        if d < best { best = d; t = b; snapped = Some(b); }
                    }
                }
                if let Some(st) = snapped { self.draw_snap_line(st); }
                let t = to_100ns(if t < 0 { 0 } else { t });
                if self.canvas.held && (t - self.player.now()).abs() > 1 || self.canvas.pressed { self.player.seek(t); }
            }
            Drag::Trim { at, old, left, x, mark } => {
                self.canvas.cursor = 1;
                let start = self.project.track.start(at);
                let near = ((8.0 / self.zoom) as f64 * TICKS as f64) as i64;
                let by = to_grid((((mx - x) / k / self.zoom) as f64 * TICKS as f64) as i64);
                let most = match self.project.find(old.media) { Some(m) => lasting(m.duration - old.from, old.speed), None => old.len };
                let before = lasting(old.from, old.speed);
                let inside = mark - start; // the playhead, from the clip's old beginning
                let beats = self.beat_marks();
                let mut snapped = None;
                let c = &mut self.project.track.clips[at];
                if left {
                    let mut by = by;
                    if !self.canvas.alt {
                        if inside > 0 && inside < old.len && (by - inside).abs() < near { by = inside; snapped = Some(start + inside); }
                        for &b in &beats { let d = b - start; if d > -before && d < old.len - MIN_LEN && (by - d).abs() < near { by = d; snapped = Some(b); } }
                    }
                    if by < -before { by = -before; snapped = None; }
                    if by > old.len - MIN_LEN { by = old.len - MIN_LEN; snapped = None; }
                    c.from = old.from + span(by, old.speed);
                    c.len = old.len - by;
                } else {
                    let mut len = old.len + by;
                    if !self.canvas.alt {
                        if inside > 0 && (len - inside).abs() < near { len = inside; snapped = Some(start + inside); }
                        for &b in &beats { let d = b - start; if d >= MIN_LEN && d <= most && (len - d).abs() < near { len = d; snapped = Some(b); } }
                    }
                    if len < MIN_LEN { len = MIN_LEN; snapped = None; }
                    if len > most { len = most; snapped = None; }
                    c.len = len;
                }
                let now = c.len;
                if let Some(st) = snapped { self.draw_snap_line(st); }
                if (mx - x).abs() > 1.0 && !self.canvas.released {
                    let t = if left { start } else { start + now - GRID };
                    self.play(t);
                }
                let s = format!("{}  ({}{})", time(now), if now < old.len { "−" } else { "+" }, time((now - old.len).abs()));
                let w = self.canvas.width(&s, 12.0) + 16.0 * k;
                let b = Rect::new(mx - w / 2.0, self.canvas.h - self.foot() * k + 44.0 * k, w, 24.0 * k);
                self.canvas.rect(b, 0xFF0C_0A09, 5.0 * k);
                self.canvas.centered(&s, 12.0, b, TEXT);
            }
            Drag::Volume { line, .. } => {
                let part = (mx / k - line.0) / line.1 * MAX_VOLUME as f32;
                let now = (limit(part, 0.0, MAX_VOLUME as f32) / 5.0 + 0.5) as u32 * 5;
                self.drag = Drag::Volume { now, line };
                self.canvas.cursor = 2;
            }
            Drag::Speed { line, .. } => {
                let last = (SPEEDS.len() - 1) as f32;
                let i = (limit((mx / k - line.0) / line.1, 0.0, 1.0) * last + 0.5) as usize;
                self.drag = Drag::Speed { now: SPEEDS[i], line };
                self.canvas.cursor = 2;
            }
            Drag::Sound { old, part, x, .. } => {
                self.canvas.cursor = if part == Part::Middle { 2 } else { 1 };
                let by = (((mx - x) / k / self.zoom) as f64 * TICKS as f64) as i64;
                let (now, snapped) = if (mx - x).abs() > far { self.dragged_sound(old, part, by) } else { (old, None) };
                self.drag = Drag::Sound { old, now, part, x };
                if let Some(st) = snapped { self.draw_snap_line(st); }
                if now != old {
                    let s = if part == Part::Middle { format!("{} {}", tr("Bắt đầu", "Start"), time(now.start)) } else { format!("{} {}", tr("Dài", "Length"), time(now.len)) };
                    let w = self.canvas.width(&s, 12.0) + 16.0 * k;
                    let b = Rect::new(mx - w / 2.0, self.canvas.h - (FOOT - MUSIC + 30.0) * k, w, 24.0 * k);
                    self.canvas.rect(b, 0xFF0C_0A09, 5.0 * k);
                    self.canvas.centered(&s, 12.0, b, TEXT);
                }
            }
            Drag::Layer { old, now: before, part, x, y, mark, sideways } => {
                self.canvas.cursor = if part == Part::Middle { 2 } else { 1 };
                let sideways = sideways && (part != Part::Middle || (my - y).abs() < 10.0 * k);
                let lane = if sideways { old.lane } else { self.over_lane().unwrap_or(0) };
                let by = if (mx - x).abs() > far { (((mx - x) / k / self.zoom) as f64 * TICKS as f64) as i64 } else { 0 };
                let (now, snapped) = if by != 0 || lane != old.lane { self.dragged_layer(old.clone(), part, by, lane) } else { (old.clone(), None) };
                self.drag = Drag::Layer { old: old.clone(), now: now.clone(), part, x, y, mark, sideways };
                if let Some(st) = snapped { self.draw_snap_line(st); }
                if part != Part::Middle && now != before && !self.canvas.released {
                    // The frame where it would begin or end.
                    if let Some(at) = self.project.track.layer(now.clip.id) { self.project.track.layers[at] = now.clone(); }
                    self.play(if part == Part::Left { now.start } else { now.end() - GRID });
                }
                if now != old {
                    let s = if part == Part::Middle { format!("{} {}", tr("Bắt đầu", "Start"), time(now.start)) } else { format!("{} {}", tr("Dài", "Length"), time(now.clip.len)) };
                    let w = self.canvas.width(&s, 12.0) + 16.0 * k;
                    let b = Rect::new(mx - w / 2.0, self.layer_row(now.lane).y - 28.0 * k, w, 24.0 * k);
                    self.canvas.rect(b, 0xFF0C_0A09, 5.0 * k);
                    self.canvas.centered(&s, 12.0, b, TEXT);
                }
            }
            Drag::Title { id, was, part, x, y, sideways, .. } => {
                self.canvas.cursor = if part == Part::Middle { 2 } else { 1 };
                let by = (((mx - x) / k / self.zoom) as f64 * TICKS as f64) as i64;
                let old = match self.project.track.title(id) { Some(i) => self.project.track.titles[i].lane, None => 0 };
                let sideways = sideways && (part != Part::Middle || (my - y).abs() < 10.0 * k);
                let up = if sideways { 0 } else { ((y - my) / (self.steps().0 * k)).round() as i32 };
                let lane = (old as i32 + up).max(0).min(self.lanes() as i32 - 1) as u32;
                let by = if (mx - x).abs() > far { by } else { 0 };
                let (now, snapped) = if by != 0 || lane != old { self.dragged_title(id, was, part, by, lane) } else { (was, None) };
                self.drag = Drag::Title { id, was, now, part, x, y, lane, sideways };
                if let Some(st) = snapped { self.draw_snap_line(st); }
                if now != was {
                    let s = if part == Part::Middle { format!("{} {}", tr("Bắt đầu", "Start"), time(now.0)) } else { format!("{} {}", tr("Dài", "Length"), time(now.1)) };
                    let w = self.canvas.width(&s, 12.0) + 16.0 * k;
                    let b = Rect::new(mx - w / 2.0, self.title_row(lane).y - 28.0 * k, w, 24.0 * k);
                    self.canvas.rect(b, 0xFF0C_0A09, 5.0 * k);
                    self.canvas.centered(&s, 12.0, b, TEXT);
                }
            }
            Drag::Place { id, now, dx, dy, x, y, moved, again } => {
                let moved = moved || (mx - x).abs() > far || (my - y).abs() > far;
                let s = self.stage;
                let place = |at: f32, from: f32, size: f32| {
                    if (at - from - size / 2.0).abs() < 6.0 * k { return WHOLE / 2; }
                    limit((at - from) / size * WHOLE as f32, 0.0, WHOLE as f32) as i32
                };
                let now = if moved { (place(mx + dx, s.x, s.w), place(my + dy, s.y, s.h)) } else { now };
                self.drag = Drag::Place { id, now, dx, dy, x, y, moved, again };
                self.canvas.cursor = 2;
            }
            Drag::Size { .. } => {
                let part = limit((mx / k - 72.0) / 160.0, 0.0, 1.0);
                self.drag = Drag::Size { now: MIN_SIZE + (part * ((MAX_SIZE - MIN_SIZE) / 5) as f32 + 0.5) as u32 * 5 };
                self.canvas.cursor = 2;
            }
            Drag::TitleSlider { which, .. } => {
                let part = limit((mx / k - 72.0) / 158.0, 0.0, 1.0);
                self.drag = Drag::TitleSlider { which, now: (part * 100.0).round() as u8 };
                self.canvas.cursor = 2;
            }
            Drag::TitleAnimLen { group, .. } => {
                let part = limit((mx / k - 72.0) / 146.0, 0.0, 1.0);
                let steps = ((MAX_ANIM - MIN_ANIM) / (GRID * 6)) as f32;
                self.drag = Drag::TitleAnimLen { group, now: MIN_ANIM + (part * steps + 0.5) as i64 * GRID * 6 };
                self.canvas.cursor = 2;
            }
            Drag::Look { which, old, now } => {
                let mut now = now;
                let x = (limit((mx / k - BAR.0) / BAR.1, 0.0, 1.0) * 200.0).round() as i32 - 100;
                now[which] = if x.abs() < 4 { 0 } else { x };
                self.drag = Drag::Look { which, old, now };
                self.canvas.cursor = 2;
            }
            Drag::Pose { how, old, now: before, x, y, moved } => {
                let slides = matches!(how, How::Slider(_));
                let moved = moved || slides || (mx - x).abs() > far || (my - y).abs() > far;
                let mut now = if moved { self.posed(how, old, x, y) } else { old };
                // What moves can be turned further than once around.
                if how == How::Turn && self.chosen_clip().is_some_and(|c| c.view.moves(&POSE[3..4])) {
                    now.angle = (now.angle + ((before.angle - now.angle) as f32 / 360.0).round() as i32 * 360).max(-TURNS).min(TURNS);
                }
                self.drag = Drag::Pose { how, old, now, x, y, moved };
                self.canvas.cursor = if how == How::Crop(1) || how == How::Crop(4) { 1 } else { 2 };
            }
            Drag::Length { .. } => {
                let part = limit((mx / k - 72.0) / 144.0, 0.0, 1.0);
                let steps = ((MAX_JOIN - MIN_JOIN) / (GRID * 6)) as f32;
                self.drag = Drag::Length { now: MIN_JOIN + (part * steps + 0.5) as i64 * GRID * 6 };
                self.canvas.cursor = 2;
            }
            Drag::Key { at, x, moved, .. } => {
                let moved = moved || (mx - x).abs() > far;
                let c = match self.chosen_clip() { Some(c) => c, None => return };
                let all = c.view.moments();
                let i = all.iter().position(|t| *t == at).unwrap_or(0);
                // A frame or so from those beside it, and inside the clip.
                let gap = span(GRID * 2, c.speed).max(1);
                let low = (if i > 0 { all[i - 1] + gap } else { 0 }).max(c.from);
                let high = (if i + 1 < all.len() { all[i + 1] - gap } else { i64::MAX }).min(c.from + c.span());
                let start = self.when(c.id).0;
                let to = to_grid(start + lasting(at - c.from, c.speed) + (((mx - x) / k / self.zoom) as f64 * TICKS as f64) as i64) - start;
                let to = if (self.x_of(self.playhead()) - mx).abs() < 6.0 * k { self.playhead() - start }
                    else if let Some(b) = self.beat_marks().into_iter().find(|b| (self.x_of(*b) - mx).abs() < 6.0 * k) { b - start }
                    else { to };
                let now = if moved && low <= high { c.at(to.max(0)).max(low).min(high) } else { at };
                self.drag = Drag::Key { at, now, x, moved };
                self.canvas.cursor = 1;
                if moved {
                    let s = time(start + lasting(now - c.from, c.speed));
                    let w = self.canvas.width(&s, 12.0) + 16.0 * k;
                    let b = Rect::new(mx - w / 2.0, self.canvas.h - self.foot() * k + 44.0 * k, w, 24.0 * k);
                    self.canvas.rect(b, 0xFF0C_0A09, 5.0 * k);
                    self.canvas.centered(&s, 12.0, b, TEXT);
                }
            }
            Drag::Bend { at, which, mut now } => {
                let s = GRAPH.on(Rect::new(12.0 * k, (44.0 + 142.0) * k, (292.0 - 24.0) * k, 110.0 * k));
                now[which * 2] = (limit((mx - s.x) / s.w, 0.0, 1.0) * 100.0).round() as i32;
                now[which * 2 + 1] = (limit(1.0 - (my - s.y) / s.h, GRAPH.low, GRAPH.high) * 100.0).round() as i32;
                self.drag = Drag::Bend { at, which, now };
                self.canvas.cursor = 2;
            }
            Drag::AnimLen { group, .. } => {
                let part = limit((mx / k - BAR.0) / BAR.1, 0.0, 1.0);
                let steps = ((MAX_ANIM - MIN_ANIM) / (GRID * 6)) as f32;
                self.drag = Drag::AnimLen { group, now: MIN_ANIM + (part * steps + 0.5) as i64 * GRID * 6 };
                self.canvas.cursor = 2;
            }
            Drag::Blur { .. } => {
                let part = limit((mx / k - 84.0) / 126.0, 0.0, 1.0);
                self.drag = Drag::Blur { now: (part * 100.0).round() as u8 };
                self.canvas.cursor = 2;
            }
            Drag::FxStrength { kind, .. } => {
                let part = limit((mx / k - 92.0) / 122.0, 0.0, 1.0);
                self.drag = Drag::FxStrength { kind, now: 1 + (part * 99.0).round() as u8 };
                self.canvas.cursor = 2;
            }
            Drag::ProSlider { which, .. } => {
                let part = limit((mx / k - 92.0) / 122.0, 0.0, 1.0);
                let (min, max) = if which == 1 { (1, 100) } else { (0, 100) };
                let now = min + (part * (max - min) as f32).round() as i32;
                self.drag = Drag::ProSlider { which, now };
                self.canvas.cursor = 2;
            }
            Drag::Clip { at, grab, x, moved } => {
                let moved = moved || (mx - x).abs() > far;
                self.drag = Drag::Clip { at, grab, x, moved };
                if moved {
                    let w = self.project.track.clips[at].len as f64 / TICKS as f64;
                    let w = limit(w as f32 * self.zoom * k, 8.0, 400.0 * k);
                    let grab = if grab > w { w / 2.0 } else { grab };
                    self.canvas.rect(Rect::new(mx - grab, my - 30.0 * k, w, 60.0 * k), 0x90E0_B43A, 6.0 * k);
                    self.mark(mx);
                }
            }
            Drag::Media { id, x, y, moved } => {
                let moved = moved || (mx - x).abs() > far || (my - y).abs() > far;
                self.drag = Drag::Media { id, x, y, moved };
                let as_music = self.as_music(id);
                if moved {
                    let r = Rect::new(mx - 64.0 * k, my - 36.0 * k, 128.0 * k, 72.0 * k);
                    let tex = self.picture(id, 0, 1);
                    self.canvas.rect(r.inset(-2.0 * k), ACCENT, 7.0 * k);
                    if tex != 0 { self.canvas.picture(tex, r, 0.0, 1.0, 5.0 * k, [0; 4]); }
                    if on_timeline {
                        if as_music { self.mark_music(mx); }
                        else if let Some(lane) = self.over_lane() {
                            let (r, x) = (self.layer_row(lane), self.x_of(to_grid(self.time_at(mx).max(0))));
                            self.canvas.rect(Rect::new(x - 1.5 * k, r.y - 3.0 * k, 3.0 * k, r.h + 6.0 * k), ACCENT, 1.5 * k);
                        } else { self.mark(mx); }
                    }
                }
            }
        }
        if self.canvas.released { self.end_drag(true); }
    }
    /// How a picture lies after the mouse has gone from `x`, `y` to where it is.
    fn posed(&self, how: How, old: Pose, x: f32, y: f32) -> Pose {
        let (mx, my, k) = (self.canvas.mx, self.canvas.my, self.canvas.k);
        let c = match self.chosen_clip() { Some(c) => c, None => return old };
        let units = |d: f32, size: f32| (d / size * WHOLE as f32).round() as i32;
        let clamp = |x: i32, low: i32, high: i32| x.max(low).min(high);
        // What is nearly straight is made so.
        let straight = |a: i32| { let q = (a as f32 / 90.0).round() as i32 * 90; if (a - q).abs() < 4 { q } else { a } };
        match how {
            How::Move => {
                let place = |old: i32, d: f32, size: f32| {
                    let to = old + units(d, size);
                    if ((to - WHOLE / 2) as f32 / WHOLE as f32 * size).abs() < 6.0 * k { WHOLE / 2 } else { clamp(to, -WHOLE / 2, WHOLE * 3 / 2) }
                };
                Pose { x: place(old.x, mx - x, self.stage.w), y: place(old.y, my - y, self.stage.h), ..old }
            }
            How::Scale | How::Turn => {
                let (start, len) = self.when(c.id);
                let v = View { pose: old, keys: Vec::new(), ..c.view.clone() };
                let s = match self.outline(&c, &old, &v.shown(0, self.playhead() - start, len)) { Some(s) => s, None => return old };
                let (a, b) = ((x - s.x, y - s.y), (mx - s.x, my - s.y));
                if how == How::Turn { return Pose { angle: straight((old.angle + (b.1.atan2(b.0) - a.1.atan2(a.0)).to_degrees().round() as i32 + 540).rem_euclid(360) - 180), ..old }; }
                let by = (b.0 * b.0 + b.1 * b.1).sqrt() / (a.0 * a.0 + a.1 * a.1).sqrt().max(1.0);
                let to = clamp((old.scale as f32 * by).round() as i32, MIN_SCALE, MAX_SCALE);
                Pose { scale: if (to - 100).abs() < 3 { 100 } else { to }, ..old }
            }
            How::Slider(which) => {
                let part = limit((mx / k - BAR.0) / BAR.1, 0.0, 1.0);
                match which {
                    0 => { let s = (MIN_SCALE as f32 * 100f32.powf(part)).round() as i32; Pose { scale: if (part - 0.5).abs() < 0.02 { 100 } else { s }, ..old } }
                    1 => Pose { angle: straight((part * 360.0).round() as i32 - 180), ..old },
                    _ => Pose { opacity: (part * 100.0).round() as i32, ..old },
                }
            }
            How::Crop(edges) => {
                let s = match self.outline(&c, &Pose::PLAIN, &View::PLAIN.values(0)) { Some(s) => s, None => return old };
                let (dx, dy) = (units(mx - x, s.w * 2.0), units(my - y, s.h * 2.0));
                let mut cut = old.crop;
                for (d, a, b) in [(dx, 0, 2), (dy, 1, 3)] {
                    if edges == 15 { let d = clamp(d, -cut[a], cut[b]); cut[a] += d; cut[b] -= d; }
                    else if edges & 1 << a != 0 { cut[a] = clamp(cut[a] + d, 0, WHOLE - MIN_CROP - cut[b]); }
                    else if edges & 1 << b != 0 { cut[b] = clamp(cut[b] - d, 0, WHOLE - MIN_CROP - cut[a]); }
                }
                Pose { crop: cut, ..old }
            }
        }
    }
    /// Whether a file held over the timeline would go to the music.
    fn as_music(&self, id: u32) -> bool {
        let m = match self.project.find(id) { Some(m) => m, None => return false };
        m.w == 0 || (m.audio && self.canvas.my > self.canvas.h - (FOOT - MUSIC + 4.0) * self.canvas.k)
    }
    fn mark_music(&mut self, x: f32) {
        let k = self.canvas.k;
        self.canvas.rect(Rect::new(x - 1.5 * k, self.canvas.h - (FOOT - MUSIC + 4.0) * k, 3.0 * k, (MUSIC_H + 8.0) * k), ACCENT, 1.5 * k);
    }
    /// The line where what is dragged will go.
    fn mark(&mut self, x: f32) {
        let k = self.canvas.k;
        let slot = self.project.track.slot(self.time_at(x));
        let at = self.x_of(self.project.track.start(slot));
        self.canvas.rect(Rect::new(at - 1.5 * k, self.canvas.h - (FOOT - CLIPS + 6.0) * k, 3.0 * k, 80.0 * k), ACCENT, 1.5 * k);
    }
    /// Lets go. A trim was only shown until now; here it becomes one step of the history, or is taken back.
    fn end_drag(&mut self, keep: bool) {
        let mx = self.canvas.mx;
        let drag = self.drag.clone();
        // The lanes are higher while something is held over them.
        let (lane, on_timeline) = (self.over_lane(), self.canvas.my > self.canvas.h - self.foot() * self.canvas.k);
        self.drag = Drag::None;
        match drag {
            Drag::Trim { at, old, left, mark, .. } => {
                let c = std::mem::replace(&mut self.project.track.clips[at], old.clone());
                let done = keep && self.project.run(Edit::Trim { at, from: c.from, len: c.len });
                let start = self.project.track.start(at);
                let t = if !done || mark <= start { mark }
                    else if mark >= start + old.len { mark - old.len + c.len }
                    else if left { let t = mark - (old.len - c.len); if t < start { start } else { t } }
                    else if mark > start + c.len { start + c.len - GRID } else { mark };
                self.reload(t);
            }
            Drag::Volume { now, .. } => {
                if !keep { return; }
                if let Some(at) = self.selected { self.project.run(Edit::SetVolume { at, volume: now }); }
                if let Some(l) = self.chosen_layer() { self.project.run(Edit::SetLayer { layer: Layer { clip: Clip { volume: now, ..l.clip }, start: l.start, lane: l.lane } }); }
                if let Some(s) = self.chosen_sound() { self.project.run(Edit::SetSound { sound: Sound { volume: now, ..s } }); }
            }
            Drag::Speed { now, .. } => {
                if !keep { return; }
                if let Some(at) = self.selected { self.set_speed(at, now); }
                if let Some(l) = self.chosen_layer() {
                    if l.clip.speed != now && !self.project.set_layer_speed(l.clip.id, now) { self.say(tr("Không đủ chỗ trên đường này cho tốc độ đó", "There is no room on this lane for that speed")); }
                }
            }
            Drag::Layer { old, now, part, x, mark, .. } => {
                if let Some(at) = self.project.track.layer(old.clip.id) { self.project.track.layers[at] = old.clone(); }
                let done = keep && now != old && self.project.run(Edit::SetLayer { layer: now });
                if done || part != Part::Middle { self.reload(mark); }
                else if keep && (mx - x).abs() <= 4.0 * self.canvas.k { self.player.seek(to_100ns(self.time_at(mx).max(old.start).min(old.end() - GRID))); }
            }
            Drag::Title { id, was, now, x, lane, sideways, .. } => {
                if !keep { return; }
                let t = self.project.track.titles[self.project.track.title(id).unwrap()].clone();
                if now != was || lane != t.lane {
                    self.project.run(Edit::SetTitle { title: Title { start: now.0, len: now.1, lane, ..t } });
                } else if sideways && (mx - x).abs() <= 4.0 * self.canvas.k {
                    let t = self.time_at(mx);
                    self.player.seek(to_100ns(if t < was.0 { was.0 } else if t >= was.0 + was.1 { was.0 + was.1 - GRID } else { t }));
                }
            }
            Drag::Place { id, now, moved, again, .. } => {
                if !keep { return; }
                if moved {
                    let t = self.project.track.titles[self.project.track.title(id).unwrap()].clone();
                    self.project.run(Edit::SetTitle { title: Title { x: now.0, y: now.1, ..t } });
                } else if again { self.type_into(id); }
            }
            Drag::Look { now, .. } => { if keep { if let Some(id) = self.chosen() { self.set_look(id, now); } } }
            Drag::Pose { now, .. } => { if keep { if let Some(id) = self.chosen() { self.set_pose(id, now); } } }
            Drag::Key { at, now, moved, .. } => {
                let c = match self.chosen_clip() { Some(c) if keep => c, _ => return };
                if now != at { self.set_view(c.id, c.view.moved(at, now)); self.key = Some(now); }
                else if !moved { self.go_to(&c, at); self.side = Side::Curve; }
            }
            Drag::Bend { at, now, .. } => { if let (true, Some(c)) = (keep, self.chosen_clip()) { self.set_view(c.id, c.view.eased(Some(at), Ease::Curve(now))); } }
            Drag::AnimLen { group, now } => {
                if let (true, Some(c)) = (keep, self.chosen_clip()) {
                    if let Some(a) = c.view.anim(group) { self.set_view(c.id, c.view.with_anim(group, Some(Anim { len: now, ..a }))); }
                }
            }
            Drag::Blur { now } => { if let (true, Some(c)) = (keep, self.chosen_clip()) { self.set_view(c.id, View { blur: now, ..c.view.clone() }); } }
            Drag::FxStrength { kind, now } => {
                if let (true, Some(c)) = (keep, self.chosen_clip()) {
                    if let Some(v) = c.view.with_effect(kind, Some(now)) { self.set_view(c.id, v); }
                }
            }
            Drag::ProSlider { which, now } => {
                if let (true, Some(c)) = (keep, self.chosen_clip()) {
                    let mut pro = self.project.clip_pro(c.id).cloned().unwrap_or_default();
                    let changed = match which {
                        0 => if let Some(m) = pro.mask.as_mut() { m.feather = now.clamp(0, 100); true } else { false },
                        1 => if let Some(ck) = pro.chroma.as_mut() { ck.similarity = now.clamp(1, 100) as u8; true } else { false },
                        2 => if let Some(ck) = pro.chroma.as_mut() { ck.smoothness = now.clamp(0, 100) as u8; true } else { false },
                        3 => if let Some(ck) = pro.chroma.as_mut() { ck.spill = now.clamp(0, 100) as u8; true } else { false },
                        4 => if let Some(l) = pro.lut.as_mut() { l.strength = now.clamp(0, 100) as u8; true } else { false },
                        _ => false,
                    };
                    if changed { self.project.set_clip_pro(c.id, pro); }
                }
            }
            Drag::Length { now } => {
                if !keep { return; }
                if let Some((at, j)) = self.chosen_join() { self.project.run(Edit::SetJoin { at, join: Some(Join { len: now, ..j }) }); }
            }
            Drag::Size { now } => {
                if !keep { return; }
                if let Some(t) = self.chosen_title() { self.project.run(Edit::SetTitle { title: Title { size: now, ..t } }); }
            }
            Drag::TitleSlider { which, now } => {
                if !keep { return; }
                if let Some(mut t) = self.chosen_title() {
                    match which { 0 => t.stroke_width = now, 1 => t.shadow = now, _ => t.bg_alpha = now }
                    self.project.run(Edit::SetTitle { title: t });
                }
            }
            Drag::TitleAnimLen { group, now } => {
                if !keep { return; }
                if let Some(t) = self.chosen_title() {
                    if let Some(a) = t.anim(group) { self.project.run(Edit::SetTitle { title: t.with_anim(group, Some(Anim { len: now, ..a })) }); }
                }
            }
            Drag::Sound { old, now, x, .. } => {
                if !keep { return; }
                if now != old { self.project.run(Edit::SetSound { sound: now }); }
                else if (mx - x).abs() <= 4.0 * self.canvas.k { // a click: the playhead goes there
                    let t = self.time_at(mx);
                    self.player.seek(to_100ns(if t < 0 { 0 } else { t }));
                }
            }
            Drag::Clip { at, moved: true, .. } => {
                let slot = self.project.track.slot(self.time_at(mx));
                let to = if slot > at { slot - 1 } else { slot };
                if keep && self.project.run(Edit::Move { from: at, to }) { self.selected = Some(to); }
            }
            Drag::Clip { grab, at, .. } => { // a click: the playhead goes there
                if keep {
                    let into = ((grab / self.canvas.k / self.zoom) as f64 * TICKS as f64) as i64;
                    self.player.seek(to_100ns(self.project.track.start(at) + into));
                }
            }
            Drag::Media { id, moved: true, .. } => {
                if keep && on_timeline {
                    if self.as_music(id) { let t = self.time_at(mx); self.add_music(id, if t < 0 { 0 } else { t }); return; }
                    if let Some(lane) = lane { let t = self.time_at(mx); self.add_layer(id, t, lane); return; }
                    let slot = self.project.track.slot(self.time_at(mx));
                    if self.project.insert_media(id, slot) { self.pick(Some(slot), None, None); }
                }
            }
            _ => {}
        }
    }

    fn dialogs(&mut self) {
        let (w, h, k) = (self.canvas.w, self.canvas.h, self.canvas.k);
        self.canvas.live = true;
        self.canvas.cursor = 0;
        let a = self.canvas.anim_from(0xD1A1_0001, 0.0, 1.0, 16.0);
        self.canvas.rect(Rect::new(0.0, 0.0, w, h), with_alpha(0xA800_0000, a), 0.0);
        let slide = (1.0 - a) * 12.0 * k;
        if self.dialog == Dialog::Options {
            let (pw, ph) = (456.0 * k, 412.0 * k);
            let r = Rect::new((w - pw) / 2.0, (h - ph) / 2.0 + slide, pw, ph);
            self.canvas.box_border(r, PANEL, BORDER, 12.0 * k);
            let at = |x: f32, y: f32, bw: f32| Rect::new(r.x + x * k, r.y + y * k, bw * k, 30.0 * k);
            let dur_ticks = self.project.track.duration();
            let dur_100ns = to_100ns(dur_ticks);
            let est = self.size.estimated_bytes(self.export_opts, dur_100ns);
            let est_s = format_bytes(est);

            self.canvas.label(tr("Xuất dự án", "Export project"), 17.0, r.x + 24.0 * k, r.y + 28.0 * k, 240.0 * k, TEXT);
            let badge_w = (self.canvas.width(&est_s, 12.0) + 18.0 * k).max(74.0 * k);
            let badge = Rect::new(r.x + pw - 24.0 * k - badge_w, r.y + 15.0 * k, badge_w, 24.0 * k);
            self.canvas.box_border(badge, CARD, BORDER, 12.0 * k);
            self.canvas.centered(&est_s, 12.0, badge, ACCENT);
            self.canvas.tip(badge, tr("Dung lượng file ước tính", "Estimated file size"));

            let is_video = matches!(self.export_opts.mode, ExportMode::Video(_));
            self.canvas.label(tr("Chế độ", "Mode"), 12.5, r.x + 24.0 * k, r.y + 71.0 * k, 102.0 * k, DIM);
            if self.canvas.button(at(132.0, 56.0, 146.0), "Video (MP4)", "", true, is_video) && !is_video {
                self.export_opts.mode = ExportMode::Video(VideoCodec::H264);
                self.export_bit_drag = false;
            }
            if self.canvas.button(at(286.0, 56.0, 146.0), tr("Chỉ âm thanh", "Audio only"), "", true, !is_video) && is_video {
                self.export_opts.mode = ExportMode::AudioOnly(AudioFormat::Wav);
                self.export_bit_drag = false;
            }

            if let ExportMode::Video(codec) = self.export_opts.mode {
                let asp = self.project.aspect();
                let res = size_res(self.size);
                self.canvas.label(tr("Độ phân giải", "Resolution"), 12.5, r.x + 24.0 * k, r.y + 111.0 * k, 102.0 * k, DIM);
                for (i, (label, tier)) in [("720p", Resolution::Sd720), ("1080p", Resolution::Hd1080), ("4K", Resolution::Uhd4k)].iter().enumerate() {
                    if self.canvas.button(at(132.0 + i as f32 * 102.0, 96.0, 96.0), label, "", true, res == *tier) {
                        let (sw, sh) = asp.size_for(*tier);
                        self.size.w = sw;
                        self.size.h = sh;
                    }
                }

                self.canvas.label(tr("Khung/giây", "FPS"), 12.5, r.x + 24.0 * k, r.y + 149.0 * k, 102.0 * k, DIM);
                for (i, &fps) in [24u32, 25, 30, 50, 60].iter().enumerate() {
                    let s = fps.to_string();
                    if self.canvas.button(at(132.0 + i as f32 * 61.0, 134.0, 56.0), &s, "", true, self.size.fps == fps) {
                        self.size.fps = fps;
                    }
                }

                self.canvas.label(tr("Khung hình", "Shape"), 12.5, r.x + 24.0 * k, r.y + 187.0 * k, 102.0 * k, DIM);
                for (i, a) in Aspect::ALL.iter().enumerate() {
                    if self.canvas.button(at(132.0 + i as f32 * 76.5, 172.0, 70.5), a.id(), "", true, asp == *a) {
                        self.project.set_aspect(*a);
                        let (sw, sh) = a.size_for(res);
                        self.size.w = sw;
                        self.size.h = sh;
                    }
                }

                let hevc_hw = (self.export_caps & platform::CAP_HEVC_HW) != 0;
                let hevc_sw = (self.export_caps & platform::CAP_HEVC_SW) != 0;
                let hevc_ok = hevc_hw || hevc_sw;
                let hevc_label = if hevc_hw { "HEVC" } else if hevc_sw { "HEVC (CPU)" } else { "HEVC" };
                let hevc_tip = if hevc_hw {
                    tr("H.265 phần cứng — gọn nhẹ hơn cho 4K", "Hardware H.265 — smaller files for 4K")
                } else if hevc_sw {
                    tr("H.265 bằng CPU (sẽ chậm hơn GPU)", "Software H.265 on CPU (slower than GPU)")
                } else {
                    tr("Máy này chưa hỗ trợ bộ mã hóa HEVC", "HEVC encoder unavailable on this PC")
                };
                self.canvas.label("Codec", 12.5, r.x + 24.0 * k, r.y + 225.0 * k, 102.0 * k, DIM);
                if self.canvas.button(at(132.0, 210.0, 146.0), "H.264", tr("Tương thích rộng trên mọi thiết bị", "Widest compatibility across devices"), true, codec == VideoCodec::H264) {
                    self.export_opts.mode = ExportMode::Video(VideoCodec::H264);
                }
                if self.canvas.button(at(286.0, 210.0, 146.0), hevc_label, hevc_tip, hevc_ok, codec == VideoCodec::Hevc) {
                    self.export_opts.mode = ExportMode::Video(VideoCodec::Hevc);
                }

                let auto_bps = self.size.effective_bitrate(ExportOpts { bitrate: 0, mode: self.export_opts.mode });
                let eco_bps = ((auto_bps as u64 * 6 / 10) / 1_000_000).clamp(2, 120) as u32 * 1_000_000;
                let bal_bps = ((auto_bps as u64) / 1_000_000).clamp(2, 120) as u32 * 1_000_000;
                let hi_bps = ((auto_bps as u64 * 16 / 10) / 1_000_000).clamp(2, 120) as u32 * 1_000_000;
                let cur_bps = self.export_opts.bitrate;
                self.canvas.label(tr("Chất lượng", "Quality"), 12.5, r.x + 24.0 * k, r.y + 263.0 * k, 102.0 * k, DIM);
                let presets: [(&str, u32); 4] = [
                    (tr("Tự động", "Auto"), 0),
                    (tr("Tiết kiệm", "Small"), eco_bps),
                    (tr("Cân bằng", "Balanced"), bal_bps),
                    (tr("Cao", "High"), hi_bps),
                ];
                for (i, (label, bps)) in presets.iter().enumerate() {
                    if self.canvas.button(at(132.0 + i as f32 * 76.5, 248.0, 70.5), label, "", true, cur_bps == *bps) {
                        self.export_opts.bitrate = *bps;
                    }
                }

                // Bitrate slider (2..=120 Mbps, wheel ±2 Mbps, double-click resets to Auto)
                let eff_mbps = (self.size.effective_bitrate(self.export_opts) / 1_000_000).clamp(2, 120);
                let bit_label = if cur_bps == 0 {
                    format!("Auto ({} Mbps)", eff_mbps)
                } else {
                    format!("{} Mbps", eff_mbps)
                };
                self.canvas.label("Bitrate", 12.5, r.x + 24.0 * k, r.y + 303.0 * k, 102.0 * k, DIM);
                let track = Rect::new(r.x + 132.0 * k, r.y + 300.0 * k, 198.0 * k, 6.0 * k);
                let hit = Rect::new(track.x - 6.0 * k, track.y - 12.0 * k, track.w + 12.0 * k, 30.0 * k);
                if self.canvas.over(hit) {
                    self.canvas.cursor = 2;
                    self.canvas.tip(hit, tr("Kéo chỉnh 2–120 Mbps · Cuộn ±2 · 2× click: Tự động", "Drag 2–120 Mbps · Scroll ±2 · 2× click: Auto"));
                    if self.canvas.wheel != 0.0 {
                        let step = if self.canvas.wheel > 0.0 { 2i32 } else { -2i32 };
                        let next = (eff_mbps as i32 + step).clamp(2, 120) as u32;
                        self.export_opts.bitrate = next * 1_000_000;
                    }
                    if self.canvas.double_click {
                        self.export_opts.bitrate = 0;
                    }
                }
                if self.canvas.pressed && self.canvas.over(hit) { self.export_bit_drag = true; }
                if !self.canvas.held { self.export_bit_drag = false; }
                if self.export_bit_drag {
                    let t = ((self.canvas.mx - track.x) / track.w).clamp(0.0, 1.0);
                    let mbps = (2.0 + t * 118.0).round() as u32;
                    self.export_opts.bitrate = mbps.clamp(2, 120) * 1_000_000;
                }
                let eff_mbps = (self.size.effective_bitrate(self.export_opts) / 1_000_000).clamp(2, 120);
                let t = (eff_mbps.saturating_sub(2) as f32 / 118.0).clamp(0.0, 1.0);
                self.canvas.rect(track, RAISED, 3.0 * k);
                self.canvas.rect(Rect::new(track.x, track.y, track.w * t, track.h), ACCENT, 3.0 * k);
                let knob = Rect::new(track.x + track.w * t - 7.0 * k, track.y - 4.0 * k, 14.0 * k, 14.0 * k);
                self.canvas.box_border(knob, if self.export_bit_drag || self.canvas.over(hit) { ACCENT_HI } else { TEXT }, BACK, 7.0 * k);
                self.canvas.label(&bit_label, 12.0, r.x + 340.0 * k, r.y + 303.0 * k, 96.0 * k, TEXT);

                let summary = if !hevc_ok {
                    format!("{}×{} · {} fps · {}", self.size.w, self.size.h, self.size.fps, tr("HEVC không khả dụng trên máy này", "HEVC unavailable on this PC"))
                } else {
                    format!("{}×{} · {} fps · {} · {}", self.size.w, self.size.h, self.size.fps, if codec == VideoCodec::Hevc { hevc_label } else { "H.264" }, est_s)
                };
                self.canvas.label(&summary, 11.5, r.x + 24.0 * k, r.y + 334.0 * k, pw - 48.0 * k, DIM);
            } else if let ExportMode::AudioOnly(fmt) = self.export_opts.mode {
                let mp3_ok = (self.export_caps & platform::CAP_MP3_ENC) != 0;
                self.canvas.label(tr("Định dạng", "Format"), 12.5, r.x + 24.0 * k, r.y + 123.0 * k, 102.0 * k, DIM);
                if self.canvas.button(at(132.0, 108.0, 96.0), "WAV", tr("Không nén PCM 16-bit, ghi thuần Rust", "Lossless 16-bit PCM, pure Rust"), true, fmt == AudioFormat::Wav) {
                    self.export_opts.mode = ExportMode::AudioOnly(AudioFormat::Wav);
                }
                if self.canvas.button(at(234.0, 108.0, 96.0), "M4A", tr("AAC 192 kbps gọn nhẹ, tương thích cao", "AAC 192 kbps, compact & widely supported"), true, fmt == AudioFormat::M4a) {
                    self.export_opts.mode = ExportMode::AudioOnly(AudioFormat::M4a);
                }
                let mp3_tip = if mp3_ok { tr("MP3 192 kbps", "MP3 192 kbps") } else { tr("Máy này chưa có bộ mã hóa MP3 — hãy chọn M4A", "MP3 encoder unavailable — use M4A") };
                if self.canvas.button(at(336.0, 108.0, 96.0), "MP3", mp3_tip, mp3_ok, fmt == AudioFormat::Mp3) {
                    self.export_opts.mode = ExportMode::AudioOnly(AudioFormat::Mp3);
                }

                let info = Rect::new(r.x + 24.0 * k, r.y + 162.0 * k, pw - 48.0 * k, 122.0 * k);
                self.canvas.box_border(info, CARD, BORDER, 8.0 * k);
                let (title, detail) = match fmt {
                    AudioFormat::Wav => (
                        tr("WAV — PCM 16-bit · 48 kHz Stereo", "WAV — PCM 16-bit · 48 kHz Stereo"),
                        tr("Không nén, ghi trực tiếp không qua GPU (rất nhanh)", "Uncompressed lossless, written directly without GPU"),
                    ),
                    AudioFormat::M4a => (
                        tr("M4A — AAC 192 kbps · 48 kHz Stereo", "M4A — AAC 192 kbps · 48 kHz Stereo"),
                        tr("Dung lượng nhỏ, phù hợp podcast và chia sẻ nhanh", "Compact size, great for podcasts and quick sharing"),
                    ),
                    AudioFormat::Mp3 => (
                        tr("MP3 — 192 kbps · 48 kHz Stereo", "MP3 — 192 kbps · 48 kHz Stereo"),
                        tr("Tương thích tốt với mọi trình phát nhạc cũ và mới", "Compatible with virtually all audio players"),
                    ),
                };
                self.canvas.label(title, 13.0, info.x + 16.0 * k, info.y + 30.0 * k, info.w - 32.0 * k, TEXT);
                self.canvas.label(detail, 11.5, info.x + 16.0 * k, info.y + 56.0 * k, info.w - 32.0 * k, DIM);
                let meta = format!("{} {}  ·  {} {}", tr("Thời lượng:", "Duration:"), format_mmss((dur_100ns.max(0) / 10_000) as u64), tr("Ước tính:", "Est.:"), est_s);
                self.canvas.label(&meta, 12.0, info.x + 16.0 * k, info.y + 92.0 * k, info.w - 32.0 * k, ACCENT);
                self.canvas.label(tr("Bỏ qua giải mã hình ảnh để xuất nhanh tối đa.", "Skips video decoding for maximum speed."), 11.5, r.x + 24.0 * k, r.y + 318.0 * k, pw - 48.0 * k, DIM);
            }

            let btn_y = 358.0;
            self.canvas.line((r.x + 24.0 * k, r.y + (btn_y - 14.0) * k), (r.x + pw - 24.0 * k, r.y + (btn_y - 14.0) * k), k, BORDER);
            self.canvas.label(if is_video { tr("Xuất nguyên tử (.part → file)", "Atomic write (.part → file)") } else { tr("Chỉ xuất âm thanh từ timeline", "Exports timeline audio only") }, 11.0, r.x + 24.0 * k, r.y + (btn_y + 15.0) * k, 196.0 * k, DIM);
            if self.canvas.button(at(222.0, btn_y, 98.0), tr("Hủy", "Cancel"), "", true, false) {
                self.dialog = Dialog::None;
                self.export_bit_drag = false;
            }
            if self.canvas.button(at(328.0, btn_y, 104.0), tr("Xuất…", "Export…"), "", true, true) {
                self.start_export();
            }
        } else if self.dialog == Dialog::ExportDone {
            let (pw, ph) = (420.0 * k, 242.0 * k);
            let r = Rect::new((w - pw) / 2.0, (h - ph) / 2.0 + slide, pw, ph);
            self.canvas.box_border(r, PANEL, BORDER, 12.0 * k);
            let at = |x: f32, y: f32, bw: f32| Rect::new(r.x + x * k, r.y + y * k, bw * k, 34.0 * k);
            let (out_path, elapsed_ms, fallback) = match &self.export_done {
                Some((p, ms, fb)) => (p.clone(), *ms, *fb),
                None => (String::new(), 0, false),
            };
            let file_name = out_path.rsplit(['\\', '/']).next().unwrap_or(&out_path);
            self.canvas.rect(Rect::new(r.x + 24.0 * k, r.y + 26.0 * k, 10.0 * k, 10.0 * k), ACCENT, 5.0 * k);
            self.canvas.label(tr("Đã xuất xong", "Export complete"), 17.0, r.x + 42.0 * k, r.y + 31.0 * k, pw - 66.0 * k, TEXT);
            let time_s = format!("{} {}", tr("Thời gian xuất:", "Elapsed:"), format_mmss(elapsed_ms));
            self.canvas.label(&time_s, 13.0, r.x + 24.0 * k, r.y + 78.0 * k, pw - 48.0 * k, ACCENT);
            let box_r = Rect::new(r.x + 24.0 * k, r.y + 98.0 * k, pw - 48.0 * k, 36.0 * k);
            self.canvas.box_border(box_r, CARD, BORDER, 6.0 * k);
            self.canvas.label(file_name, 12.5, box_r.x + 12.0 * k, box_r.y + 18.0 * k, box_r.w - 24.0 * k, TEXT);
            self.canvas.tip(box_r, &out_path);
            if fallback {
                self.canvas.label(tr("Không có HEVC → đã chuyển sang H.264", "HEVC unavailable → fell back to H.264"), 11.5, r.x + 24.0 * k, r.y + 154.0 * k, pw - 48.0 * k, WARN);
            }
            if self.canvas.button(at(154.0, 184.0, 104.0), tr("Đóng", "Close"), "", true, false) {
                self.dialog = Dialog::None;
                self.export_done = None;
            }
            if self.canvas.button(at(268.0, 184.0, 128.0), tr("Mở thư mục", "Open folder"), tr("Hiện file trong File Explorer", "Show file in File Explorer"), !out_path.is_empty(), true) {
                platform::reveal_file(&out_path);
            }
        } else {
            let (pw, ph) = (420.0 * k, 260.0 * k);
            let r = Rect::new((w - pw) / 2.0, (h - ph) / 2.0 + slide, pw, ph);
            self.canvas.box_border(r, PANEL, BORDER, 12.0 * k);
            let at = |x: f32, y: f32, bw: f32| Rect::new(r.x + x * k, r.y + y * k, bw * k, 34.0 * k);
            let (part, hardware, elapsed_ms, eta_ms, fallback) = match &self.export {
                Some(e) => (e.part(), e.hardware(), e.elapsed_ms(), e.eta_ms(), e.codec_fallback()),
                None => (1.0, true, 0, None, false),
            };
            let (fetching, part) = match &self.captions { Some(c) => c.part(), None => (false, part) };
            let part = match &self.reversing { Some((_, _, r)) => r.part(), None => part };
            let is_audio = !matches!(self.export_opts.mode, ExportMode::Video(_));
            self.canvas.label(
                if self.reversing.is_some() { tr("Đang tạo video tua ngược", "Reversing the clip") }
                else if fetching { tr("Đang tải bộ nhận dạng giọng nói", "Downloading speech recognition") }
                else if self.captions.is_some() { tr("Đang nghe để làm phụ đề", "Listening to make captions") }
                else if is_audio { tr("Đang xuất âm thanh", "Exporting audio") }
                else { tr("Đang xuất video", "Exporting the video") },
                17.0, r.x + 24.0 * k, r.y + 32.0 * k, pw - 48.0 * k, TEXT,
            );
            let line = Rect::new(r.x + 24.0 * k, r.y + 88.0 * k, pw - 48.0 * k, 10.0 * k);
            self.canvas.rect(line, RAISED, 5.0 * k);
            self.canvas.rect(Rect::new(line.x, line.y, line.w * part.clamp(0.0, 1.0), line.h), ACCENT, 5.0 * k);
            let s = format!("{}%", (part.clamp(0.0, 1.0) * 100.0) as i32);
            self.canvas.label(&s, 14.0, r.x + 24.0 * k, r.y + 120.0 * k, 80.0 * k, TEXT);
            if self.export.is_some() {
                let timing = match eta_ms {
                    Some(eta) => format!("{}  ·  ETA ~{}", format_mmss(elapsed_ms), format_mmss(eta)),
                    None => format_mmss(elapsed_ms),
                };
                let tw = self.canvas.width(&timing, 12.5);
                self.canvas.label(&timing, 12.5, r.x + pw - 24.0 * k - tw, r.y + 120.0 * k, pw - 120.0 * k, DIM);
            }
            if !hardware && !is_audio && self.export.is_some() {
                self.canvas.label(tr("Không dùng được GPU để nén, nên sẽ chậm hơn", "The GPU can't encode this, so it will be slower"), 12.0, r.x + 24.0 * k, r.y + 148.0 * k, pw - 48.0 * k, DIM);
            }
            if fallback && self.export.is_some() {
                self.canvas.label(tr("Không có HEVC → đã chuyển sang H.264", "HEVC unavailable → fell back to H.264"), 12.0, r.x + 24.0 * k, r.y + 170.0 * k, pw - 48.0 * k, WARN);
            }
            if self.canvas.button(at(292.0, 204.0, 104.0), tr("Hủy", "Cancel"), "", true, false) {
                if let Some(e) = &self.export { e.cancel(); }
                if let Some(c) = &self.captions { c.cancel(); }
                if let Some((_, _, r)) = &self.reversing { r.cancel(); }
            }
        }
    }
    /// Clean, minimal dark-themed keyboard shortcut cheatsheet overlay (F1 / ?).
    fn shortcuts_overlay(&mut self) {
        let (w, h, k) = (self.canvas.w, self.canvas.h, self.canvas.k);
        self.canvas.live = true;
        self.canvas.cursor = 0;
        let a = self.canvas.anim_from(0x540C_0001, 0.0, 1.0, 16.0);
        self.canvas.rect(Rect::new(0.0, 0.0, w, h), with_alpha(0xA800_0000, a), 0.0);
        let pw = (640.0 * k).min(w - 32.0 * k);
        let ph = (392.0 * k).min(h - 32.0 * k);
        let slide = (1.0 - a) * 12.0 * k;
        let r = Rect::new((w - pw) / 2.0, (h - ph) / 2.0 + slide, pw, ph);
        self.canvas.box_border(r, PANEL, BORDER, 12.0 * k);
        self.canvas.label(tr("Phím tắt", "Keyboard shortcuts"), 17.0, r.x + 24.0 * k, r.y + 30.0 * k, pw - 96.0 * k, TEXT);
        let close_r = Rect::new(r.x + pw - 44.0 * k, r.y + 16.0 * k, 28.0 * k, 28.0 * k);
        if self.canvas.button(close_r, "×", tr("Đóng (Esc)", "Close (Esc)"), true, false) {
            self.shortcuts = false;
            return;
        }
        let left_rows: [(&str, &str, &str); 9] = [
            ("Space", "Phát / Tạm dừng", "Play / Pause"),
            ("← / →", "Lùi / Tiến 1 khung", "Step back / forward"),
            ("Home / End", "Đầu / Cuối timeline", "Jump to start / end"),
            ("[ / ]", "Điểm cắt trước / sau", "Prev / next cut point"),
            ("Ctrl+B", "Tách tại đầu phát", "Split at playhead"),
            ("Del / Bksp", "Xóa mục đã chọn", "Delete selection"),
            ("M", "Thêm mốc thời gian", "Add marker"),
            ("Ctrl+A", "Chọn tất cả clip", "Select all clips"),
            ("Ctrl+C/V/D", "Chép / Dán / Nhân đôi", "Copy / Paste / Duplicate"),
        ];
        let right_rows: [(&str, &str, &str); 9] = [
            ("Ctrl+Z / Y", "Hoàn tác / Làm lại", "Undo / Redo"),
            ("+ / −", "Phóng to / Thu nhỏ", "Zoom timeline in / out"),
            ("F", "Vừa khung timeline", "Fit whole timeline"),
            ("Alt + Drag", "Tạm tắt hít cạnh", "Bypass snapping"),
            ("2× Click", "Đặt lại thanh trượt", "Reset slider default"),
            ("Ctrl+O / S", "Mở / Lưu dự án", "Open / Save project"),
            ("Ctrl+I", "Nhập file media", "Import media"),
            ("Ctrl+E", "Xuất video MP4", "Export MP4"),
            ("F1 / ?", "Hiện / Ẩn bảng phím", "Toggle this cheatsheet"),
        ];
        let col_w = (pw - 64.0 * k) / 2.0;
        let row_h = 30.0 * k;
        let y0 = r.y + 62.0 * k;
        for (col, rows) in [left_rows.as_slice(), right_rows.as_slice()].iter().enumerate() {
            let cx = r.x + 24.0 * k + col as f32 * (col_w + 16.0 * k);
            for (i, &(keys, vi, en)) in rows.iter().enumerate() {
                let ry = y0 + i as f32 * row_h;
                let badge = Rect::new(cx, ry - 11.0 * k, 84.0 * k, 22.0 * k);
                self.canvas.box_border(badge, CARD, BORDER, 5.0 * k);
                self.canvas.centered(keys, 11.0, badge, ACCENT);
                self.canvas.label(tr(vi, en), 12.0, cx + 94.0 * k, ry, col_w - 96.0 * k, TEXT);
            }
        }
        self.canvas.centered(tr("Nhấn Esc hoặc F1 để đóng", "Press Esc or F1 to close"), 11.5, Rect::new(r.x, r.y + ph - 34.0 * k, pw, 22.0 * k), DIM);
        if self.canvas.pressed && !r.has(self.canvas.mx, self.canvas.my) {
            self.shortcuts = false;
        }
    }
    /// Renders the Obsidian Studio right-click context menu and dispatches the selected action.
    fn draw_ctx_menu(&mut self, x: f32, y: f32) {
        let has_clips = !self.project.track.clips.is_empty();
        let has_sel = self.chosen().is_some() || self.sound.is_some();
        let has_del = has_sel || self.title.is_some() || self.chosen_join().is_some();
        let has_main_clip = self.selected.is_some();
        let has_paste = !self.copied.is_empty();
        let has_pro = self.chosen_clip().is_some_and(|c| self.project.clip_pro(c.id).is_some_and(|p| !p.is_default()));
        let muted = match (self.chosen_clip(), self.chosen_sound()) { (Some(c), _) => c.muted, (_, Some(s)) => s.muted, _ => false };
        let has_markers = !self.markers.items().is_empty();

        let items = [
            MenuItem { id: 1, label: tr("Tách", "Split"), hint: "Ctrl+B", danger: false, enabled: has_clips, sep_before: false },
            MenuItem { id: 2, label: tr("Nhân đôi", "Duplicate"), hint: "Ctrl+D", danger: false, enabled: has_sel || self.title.is_some(), sep_before: false },
            MenuItem { id: 3, label: tr("Sao chép", "Copy"), hint: "Ctrl+C", danger: false, enabled: has_sel || self.title.is_some(), sep_before: false },
            MenuItem { id: 4, label: tr("Dán", "Paste"), hint: "Ctrl+V", danger: false, enabled: has_paste, sep_before: false },
            MenuItem { id: 5, label: tr("Dừng hình 3 giây", "Freeze 3s"), hint: "", danger: false, enabled: has_main_clip, sep_before: true },
            MenuItem { id: 6, label: tr("Tua ngược", "Reverse"), hint: "", danger: false, enabled: has_main_clip, sep_before: false },
            MenuItem { id: 7, label: if muted { tr("Bật tiếng", "Unmute") } else { tr("Tắt tiếng", "Mute") }, hint: "Shift+M", danger: false, enabled: has_sel, sep_before: false },
            MenuItem { id: 8, label: tr("Thêm mốc", "Add Marker"), hint: "M", danger: false, enabled: true, sep_before: true },
            MenuItem { id: 9, label: tr("Xuất chương", "Chapters"), hint: "", danger: false, enabled: has_markers, sep_before: false },
            MenuItem { id: 10, label: tr("Đặt lại Pro", "Reset Pro"), hint: "", danger: false, enabled: has_pro, sep_before: false },
            MenuItem { id: 11, label: tr("Xóa", "Delete"), hint: "Del", danger: true, enabled: has_del, sep_before: true },
        ];

        match self.canvas.popup_menu(x, y, &items, self.canvas.w, self.canvas.h) {
            MenuAction::Pick(id) => {
                self.ctx_menu = None;
                match id {
                    1 => self.split(),
                    2 => self.duplicate(),
                    3 => self.copy(),
                    4 => self.paste(),
                    5 => self.freeze_clip(),
                    6 => self.start_reverse(),
                    7 => self.mute(),
                    8 => self.add_marker(),
                    9 => self.export_chapters_toast(),
                    10 => self.reset_pro(),
                    11 => self.delete(),
                    _ => {}
                }
            }
            MenuAction::Dismiss => self.ctx_menu = None,
            MenuAction::None => {}
        }
    }
}
impl Drop for Editor {
    fn drop(&mut self) {
        if self.recording.is_some() { platform::rec_stop(); }
        for t in self.fx_temps.drain(..) { platform::free_texture(t); }
        if self.logo_tex != 0 { platform::free_texture(self.logo_tex); }
        for t in self.sticker_tex { if t != 0 { platform::release(t); } }
    }
}

/// Which part of a box on the timeline the mouse is on.
fn part_at(b: Rect, mx: f32, k: f32) -> Part {
    let edge = if b.w > 30.0 * k { 8.0 * k } else { b.w / 4.0 };
    if mx < b.x + edge { Part::Left } else if mx >= b.x + b.w - edge { Part::Right } else { Part::Middle }
}
/// Bilingual human-readable name for a history edit. When `inverse` is true (undo stack), flips insert/delete/split/join.
fn edit_name(e: &Edit, inverse: bool) -> &'static str {
    match e {
        Edit::Insert { .. } => if inverse { tr("Xóa clip", "Delete clip") } else { tr("Thêm clip", "Add clip") },
        Edit::Delete { .. } => if inverse { tr("Thêm clip", "Add clip") } else { tr("Xóa clip", "Delete clip") },
        Edit::Move { .. } => tr("Di chuyển clip", "Move clip"),
        Edit::Trim { .. } => tr("Cắt mép clip", "Trim clip"),
        Edit::Split { .. } => if inverse { tr("Nối clip", "Join clips") } else { tr("Tách clip", "Split clip") },
        Edit::Join { .. } => if inverse { tr("Tách clip", "Split clip") } else { tr("Nối clip", "Join clips") },
        Edit::SetMuted { .. } => tr("Đổi tắt tiếng", "Toggle mute"),
        Edit::SetVolume { .. } => tr("Đổi âm lượng", "Change volume"),
        Edit::SetSpeed { .. } => tr("Đổi tốc độ", "Change speed"),
        Edit::SetViews { .. } => tr("Chỉnh hình ảnh", "Adjust picture"),
        Edit::SetJoin { .. } | Edit::SetJoins { .. } => tr("Đổi chuyển cảnh", "Change transition"),
        Edit::AddSound { .. } => if inverse { tr("Xóa âm thanh", "Delete audio") } else { tr("Thêm âm thanh", "Add audio") },
        Edit::DeleteSound { .. } => if inverse { tr("Thêm âm thanh", "Add audio") } else { tr("Xóa âm thanh", "Delete audio") },
        Edit::SetSound { .. } => tr("Chỉnh âm thanh", "Edit audio"),
        Edit::SplitSound { .. } => if inverse { tr("Nối âm thanh", "Join audio") } else { tr("Tách âm thanh", "Split audio") },
        Edit::JoinSound { .. } => if inverse { tr("Tách âm thanh", "Split audio") } else { tr("Nối âm thanh", "Join audio") },
        Edit::AddTitle { .. } => if inverse { tr("Xóa chữ", "Delete title") } else { tr("Thêm chữ", "Add title") },
        Edit::DeleteTitle { .. } => if inverse { tr("Thêm chữ", "Add title") } else { tr("Xóa chữ", "Delete title") },
        Edit::SetTitle { .. } => tr("Chỉnh chữ", "Edit title"),
        Edit::SwapTitles { .. } => tr("Cập nhật phụ đề", "Update captions"),
        Edit::AddLayer { .. } => if inverse { tr("Xóa lớp", "Delete layer") } else { tr("Thêm lớp", "Add layer") },
        Edit::DeleteLayer { .. } => if inverse { tr("Thêm lớp", "Add layer") } else { tr("Xóa lớp", "Delete layer") },
        Edit::SetLayer { .. } => tr("Chỉnh lớp", "Edit layer"),
        Edit::SplitLayer { .. } => if inverse { tr("Nối lớp", "Join layers") } else { tr("Tách lớp", "Split layer") },
        Edit::JoinLayer { .. } => if inverse { tr("Tách lớp", "Split layer") } else { tr("Nối lớp", "Join layers") },
        Edit::Batch(_) => tr("Thao tác nhiều mục", "Batch edit"),
    }
}
/// A speed as it is written: 1,5x, and 1.5x in English.
fn times(speed: u32) -> String {
    let point = tr(",", ".");
    if speed % 100 == 0 { format!("{}x", speed / 100) } else if speed % 10 == 0 { format!("{}{}{}x", speed / 100, point, speed % 100 / 10) }
    else { format!("{}{}{:02}x", speed / 100, point, speed % 100) }
}
/// 0,5 giây, or 0.5 s.
fn seconds(t: i64) -> String { let d = (t * 10 + TICKS / 2) / TICKS; format!("{}{}{} {}", d / 10, tr(",", "."), d % 10, tr("giây", "s")) }
fn limit(x: f32, low: f32, high: f32) -> f32 { if x < low { low } else if x > high { high } else { x } }

/// Where a file is, with the `\\` at the end.
fn folder(path: &str) -> String { match path.rfind('\\') { Some(i) => String::from(&path[..i + 1]), None => String::new() } }

/// Looks for a file beside the project, then in the folders below it that the file used to be in.
fn moved_with(folder: &str, path: &str) -> Option<String> {
    if folder.is_empty() { return None; }
    let mut end = path.len();
    while let Some(i) = path[..end].rfind('\\') {
        let p = format!("{}{}", folder, &path[i + 1..]);
        if std::fs::metadata(&p).is_ok() { return Some(p); }
        end = i;
    }
    None
}

static NEXT_PART: AtomicU64 = AtomicU64::new(1);

/// The old file stays whole until the new one is on the disk.
fn write_whole(path: &str, text: &str) -> std::io::Result<()> {
    let part = format!("{}.{}.{}.part", path, std::process::id(), NEXT_PART.fetch_add(1, Ordering::Relaxed));
    let written = (|| -> std::io::Result<()> {
        let mut f = std::fs::File::create(&part)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()
    })();
    if let Err(e) = written {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    if let Err(e) = std::fs::rename(&part, path) {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    Ok(())
}

fn size_res(size: Size) -> Resolution {
    let min_side = size.w.min(size.h);
    if min_side >= 2160 { Resolution::Uhd4k }
    else if min_side >= 1080 { Resolution::Hd1080 }
    else { Resolution::Sd720 }
}

fn export_ext(mode: ExportMode) -> &'static str {
    match mode {
        ExportMode::Video(_) => "mp4",
        ExportMode::AudioOnly(AudioFormat::M4a) => "m4a",
        ExportMode::AudioOnly(AudioFormat::Wav) => "wav",
        ExportMode::AudioOnly(AudioFormat::Mp3) => "mp3",
    }
}

fn format_mmss(ms: u64) -> String {
    let total_s = ms / 1000;
    let h = total_s / 3600;
    let m = (total_s / 60) % 60;
    let s = total_s % 60;
    if h > 0 { format!("{}:{:02}:{:02}", h, m, s) } else { format!("{:02}:{:02}", m, s) }
}

fn format_bytes(bytes: u64) -> String {
    if bytes >= 1_000_000_000 {
        format!("~{:.2} GB", bytes as f64 / 1_000_000_000.0)
    } else if bytes >= 1_000_000 {
        format!("~{:.1} MB", bytes as f64 / 1_000_000.0)
    } else {
        format!("~{} KB", (bytes + 500) / 1000)
    }
}

