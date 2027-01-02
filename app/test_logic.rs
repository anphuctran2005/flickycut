#![allow(dead_code)] // each test uses a part of the modules
//! Tests of the parts that need no window: the track, its history, times and project files.

mod beats;
mod compound;
mod export;
mod json;
mod lang;
mod loudness;
mod lut;
mod markers;
mod mixer;
mod motion;
mod mp3;
mod mp4;
mod platform;
mod player;
mod project;
mod queue;
mod ramp;
mod recent;
mod scopes;
mod sequence;
mod silence;
mod source;
mod srt;
mod stabilize;
mod stretch;
mod timeline;
mod title;
mod track;
mod words;

use export::{wav_header, AudioFormat, ExportMode, ExportOpts, Size, VideoCodec};
use motion::{Ease, Key, View, COLORS, MOST_KEYS, PLACE, POSE};
use project::{joined, relative, Aspect, Project, Resolution};
use sequence::plan;
use timeline::*;
use words::{lines, Line, Word};

fn clip(id: u32, len: i64) -> Clip { Clip { id, media: 1, from: 0, len: len * TICKS, muted: false, volume: 100, speed: 100, join: None, view: View::PLAIN } }
/// Changes some clips from the one at `at` on, as one step.
fn each(p: &mut Project, at: usize, n: usize, how: impl Fn(&mut View)) -> bool {
    let views = p.track.clips.iter().skip(at).take(n).map(|c| { let mut v = c.view.clone(); how(&mut v); (c.id, v) }).collect();
    p.run(Edit::SetViews { views })
}
fn looking(look: Look, pose: Pose) -> View { View { look, pose, ..View::PLAIN } }
fn key(prop: usize, at: i64, value: i32) -> Key { Key { prop, at: at * TICKS, value: value * 100, ease: Ease::STRAIGHT } }
fn sound(id: u32, start: i64, len: i64) -> Sound { Sound { id, media: 1, start: start * TICKS, from: 0, len: len * TICKS, muted: false, volume: 100, rise: 0, fade: 0, lane: 0, beats: false } }
fn title(id: u32, start: i64, len: i64) -> Title {
    Title::plain(id, start * TICKS, len * TICKS, String::from("Chào\n\"bạn\""), 90, 0xFF8000, 5000, 8000, 0, false)
}
fn layer(id: u32, start: i64, len: i64, lane: u32) -> Layer { Layer { start: start * TICKS, lane, clip: clip(id, len) } }
/// Sounds, titles and layers at 1..3 and 5..6 s, and one more layer above.
fn three() -> Track { Track { clips: vec![clip(1, 2), clip(2, 3), clip(3, 4)], music: vec![sound(11, 1, 2), sound(12, 5, 1)], titles: vec![title(21, 1, 2), title(22, 5, 1)], layers: vec![layer(31, 1, 2, 0), layer(32, 5, 1, 0), layer(33, 0, 9, 1)] } }
fn sounds(t: &Track) -> Vec<u32> { t.music.iter().map(|c| c.id).collect() }
fn ids(t: &Track) -> Vec<u32> { t.clips.iter().map(|c| c.id).collect() }

fn times() {
    assert_eq!(to_100ns(TICKS), 10_000_000);
    assert_eq!(to_100ns(TICKS * 1001 / 30000), 333_667); // 333,666.67
    assert_eq!(to_samples(TICKS), 48_000);
    assert_eq!(to_grid(GRID * 5 + GRID / 3), GRID * 5);
    for t in [0i64, 1, 333_667, 10_000_000, 36_000_000_001, 864_000_000_000_7] { assert_eq!(to_100ns(from_100ns(t)), t); }
}

fn finding() {
    let t = three();
    assert_eq!(t.duration(), 9 * TICKS);
    assert_eq!(t.start(2), 5 * TICKS);
    assert_eq!(t.find(0), Some((0, 0)));
    assert_eq!(t.find(2 * TICKS - 1), Some((0, 2 * TICKS - 1)));
    assert_eq!(t.find(2 * TICKS), Some((1, 0)));
    assert_eq!(t.find(9 * TICKS), None);
    assert_eq!(t.find(-1), None);
    assert_eq!(t.slot(0), 0);
    assert_eq!(t.slot(TICKS + 1), 1);
    assert_eq!(t.slot(99 * TICKS), 3);
}

fn each_edit() {
    let edits = [
        (Edit::Insert { at: 3, clip: clip(9, 1) }, vec![1, 2, 3, 9]),
        (Edit::Delete { at: 0 }, vec![2, 3]),
        (Edit::Move { from: 0, to: 2 }, vec![2, 3, 1]),
        (Edit::Move { from: 2, to: 0 }, vec![3, 1, 2]),
        (Edit::Trim { at: 1, from: TICKS, len: TICKS }, vec![1, 2, 3]),
        (Edit::Split { at: 1, offset: TICKS, id: 7 }, vec![1, 2, 7, 3]),
        (Edit::SetMuted { at: 1, muted: true }, vec![1, 2, 3]),
        (Edit::SetVolume { at: 2, volume: 0 }, vec![1, 2, 3]),
        (Edit::SetSpeed { at: 1, speed: 200, len: 3 * TICKS / 2 }, vec![1, 2, 3]),
    ];
    for (e, want) in edits.iter() {
        let mut t = three();
        let back = t.apply(e.clone()).unwrap();
        assert_eq!(ids(&t), *want);
        assert!(t != three());
        assert_eq!(t.apply(back), Some(e.clone()));
        assert_eq!(t, three());
    }
    let mut t = three();
    t.apply(Edit::Split { at: 1, offset: TICKS, id: 7 });
    assert_eq!(t.clips[2], Clip { id: 7, media: 1, from: TICKS, len: 2 * TICKS, muted: false, volume: 100, speed: 100, join: None, view: View::PLAIN });
    assert_eq!(t.duration(), three().duration());
}

fn each_sound_edit() {
    let edits = [
        (Edit::AddSound { sound: sound(9, 3, 2) }, vec![11, 9, 12]),
        (Edit::AddSound { sound: sound(9, 50, 2) }, vec![11, 12, 9]),
        (Edit::DeleteSound { id: 11 }, vec![12]),
        (Edit::SetSound { sound: sound(11, 7, 2) }, vec![12, 11]),
        (Edit::SetSound { sound: sound(11, 2, 3) }, vec![11, 12]), // over where it was itself
        (Edit::SetSound { sound: Sound { volume: 35, ..sound(12, 5, 1) } }, vec![11, 12]),
        (Edit::SplitSound { id: 11, offset: TICKS, new: 9 }, vec![11, 9, 12]),
    ];
    for (e, want) in edits.iter() {
        let mut t = three();
        let back = t.apply(e.clone()).unwrap();
        assert_eq!(sounds(&t), *want);
        assert!(t != three() && t.clips == three().clips);
        assert_eq!(t.apply(back), Some(e.clone()));
        assert_eq!(t, three());
    }
    let mut t = three();
    t.music[0].fade = FADE;
    let before = t.clone();
    let back = t.apply(Edit::SplitSound { id: 11, offset: TICKS, new: 9 }).unwrap();
    assert!(t.music[0].fade == 0 && t.music[1].fade == FADE); // only the end fades
    t.apply(back);
    assert_eq!(t, before);
    let t = three();
    assert_eq!(around(&t.music, 0), (0, 5 * TICKS));
    assert_eq!(around(&t.music, 1), (3 * TICKS, i64::MAX));
    for (start, len, but, want) in [(0, 1, 0, 0), (2, 1, 0, 3), (1, 1, 0, 0), (4, 2, 0, 3), (4, 3, 0, 6), (2, 2, 11, 2), (4, 2, 11, 3), (90, 5, 0, 90), (-3, 1, 0, 0)] {
        assert_eq!(room(&t.music, start * TICKS, len * TICKS, but), want * TICKS);
    }
}

fn each_title_edit() {
    let edits = [
        (Edit::AddTitle { title: title(9, 3, 2) }, vec![21, 9, 22]),
        (Edit::DeleteTitle { id: 21 }, vec![22]),
        (Edit::SetTitle { title: title(21, 7, 2) }, vec![22, 21]),
        (Edit::SetTitle { title: Title { text: String::from("Khác"), ..title(22, 5, 1) } }, vec![21, 22]),
        (Edit::SwapTitles { gone: vec![], titles: vec![title(8, 0, 1), title(9, 3, 2), Title { lane: 1, ..title(7, 1, 9) }] }, vec![8, 21, 9, 22, 7]),
        // What goes makes room for what comes, and one may come back with the same id.
        (Edit::SwapTitles { gone: vec![21], titles: vec![title(8, 0, 2), title(21, 2, 2)] }, vec![8, 21, 22]),
        (Edit::SwapTitles { gone: vec![21, 22], titles: vec![] }, vec![]),
    ];
    for (e, want) in edits.iter() {
        let mut t = three();
        let back = t.apply(e.clone()).unwrap();
        assert_eq!(t.titles.iter().map(|c| c.id).collect::<Vec<u32>>(), *want);
        assert!(e.light() && back.light() && t != three() && t.clips == three().clips && t.music == three().music);
        assert_eq!(t.apply(back), Some(e.clone()));
        assert_eq!(t, three());
    }
    let mut p = sample();
    p.run(Edit::DeleteTitle { id: p.track.titles[0].id });
    let played = p.played;
    let a = p.insert_title("Một", 0).unwrap();
    let b = p.insert_title("Hai", 3 * TICKS).unwrap();
    assert!(p.track.titles[0].id == a && p.track.titles[1].id == b && p.track.titles[1].start == 3 * TICKS);
    assert!(p.insert_title("Ba", p.track.duration()).is_none() && p.insert_title("", 9 * TICKS).is_none());
    assert!(p.undo() && p.redo() && p.played == played); // nothing for the player to load again
    assert!(!p.tall());
    p.media[0].h = 4000;
    assert!(p.tall());
    p.set_aspect(Aspect::Wide);
    assert!(!p.tall() && !Project::read(&p.write("")).unwrap().tall());
}

fn each_layer_edit() {
    let edits = [
        (Edit::AddLayer { layer: layer(9, 3, 2, 0) }, vec![31, 9, 32, 33]),
        (Edit::AddLayer { layer: layer(9, 9, 2, 1) }, vec![31, 32, 33, 9]),
        (Edit::DeleteLayer { id: 31 }, vec![32, 33]),
        (Edit::SetLayer { layer: layer(31, 7, 2, 0) }, vec![32, 31, 33]),
        (Edit::SetLayer { layer: layer(32, 9, 1, 1) }, vec![31, 33, 32]),
        (Edit::SetViews { views: vec![(32, View { keys: vec![key(2, 0, 50), key(2, 1, 90)], ..looking([1, 2, 3, 4], Pose { scale: 50, ..Pose::PLAIN }) })] }, vec![31, 32, 33]),
        (Edit::SplitLayer { id: 31, offset: TICKS, new: 9 }, vec![31, 9, 32, 33]),
    ];
    for (e, want) in edits.iter() {
        let mut t = three();
        let back = t.apply(e.clone()).unwrap();
        assert_eq!(t.layers.iter().map(|l| l.clip.id).collect::<Vec<u32>>(), *want);
        assert!(t.clips == three().clips && t.music == three().music && t.titles == three().titles && t != three());
        assert!(e.light() == back.light() && e.light() == matches!(e, Edit::SetViews { .. }));
        assert_eq!(t.apply(back), Some(e.clone()));
        assert_eq!(t, three());
    }
}

/// Where a file goes when it is dropped, and what the player is given.
fn layers() {
    let s = 10_000_000i64;
    let mut p = Project::new();
    let a = p.add_media("a", 10 * TICKS, 640, 360, true);
    let b = p.add_media("b", 4 * TICKS, 640, 360, true);
    let c = p.add_media("c", 4 * TICKS, 0, 0, true);
    let d = p.add_picture("d", 640, 480);
    assert!(p.insert_layer(b, 0, 0).is_none()); // nothing to lie over yet
    assert!(p.insert_media(a, 0) && p.insert_layer(c, 0, 0).is_none() && p.insert_layer(b, 0, LAYERS).is_none());
    for r in plan(&p).runs[1..].iter() { assert!(r.is_empty()); }
    let x = p.insert_layer(b, 2 * TICKS, 0).unwrap();
    let y = p.insert_layer(b, 3 * TICKS, 0).unwrap(); // lane 0 is busy, so it goes on another
    let y2 = p.insert_layer(b, 3 * TICKS, 2).unwrap();
    let y3 = p.insert_layer(b, 3 * TICKS, 3).unwrap();
    let z = p.insert_layer(d, 4 * TICKS, 0).unwrap(); // all LAYERS lanes are busy, so after lane 0
    let l = p.track.layers.clone();
    assert!(l.iter().map(|l| (l.clip.id, l.lane, l.start, l.clip.len)).collect::<Vec<_>>() == vec![(x, 0, 2 * TICKS, 4 * TICKS), (z, 0, 6 * TICKS, STILL_LEN), (y, 1, 3 * TICKS, 4 * TICKS), (y2, 2, 3 * TICKS, 4 * TICKS), (y3, 3, 3 * TICKS, 4 * TICKS)]);
    assert!(l.iter().all(|l| l.clip.view.pose.scale == 50) && l[1].clip.from == (STILL - STILL_LEN) / 2);
    let spans = |p: &Project, r: usize| plan(p).runs[r].iter().map(|x| (x.start, x.end, x.from, x.path.clone())).collect::<Vec<_>>();
    let none = String::new;
    assert_eq!(spans(&p, 3), vec![(0, 3 * s, 0, none()), (3 * s, 7 * s, 0, String::from("b")), (7 * s, 10 * s, 0, none())]);
    assert!(spans(&p, 2)[..2] == [(0, 2 * s, 0, none()), (2 * s, 6 * s, 0, String::from("b"))] && spans(&p, 2).len() == 4 && plan(&p).runs[2][2].still > 0);
    // The clips change and the layers stay; after the end they are not seen.
    assert!(p.run(Edit::Trim { at: 0, from: 0, len: 5 * TICKS }) && p.track.layers == l);
    assert_eq!(spans(&p, 3), vec![(0, 3 * s, 0, none()), (3 * s, 5 * s, 0, String::from("b"))]);
    assert_eq!(spans(&p, 2), vec![(0, 2 * s, 0, none()), (2 * s, 5 * s, 0, String::from("b"))]);
    assert!(p.undo());
    // Twice as fast is half as long, and slower may find something in the way.
    assert!(p.set_layer_speed(x, 200) && p.track.layers[0].clip.len == 2 * TICKS && !p.set_layer_speed(x, 80) && !p.set_layer_speed(z, 200) && !p.set_layer_speed(99, 200));
    let new = p.split_layer(x, 3 * TICKS).unwrap();
    let (m, n) = (p.track.layers[0].clone(), p.track.layers[1].clone());
    assert!(n.clip.id == new && m.end() == n.start && n.clip.from == 2 * TICKS && n.clip.view.pose == m.clip.view.pose && p.split_layer(y, 3 * TICKS).is_none());
    while p.undo() {}
    assert!(p.track.layers.is_empty() && p.track.clips.is_empty());
    // In the file: one with an id that a clip has, one over another, and one on a lane that there isn't are refused.
    let q = sample();
    let text = q.write("");
    assert!(q.track.layers.len() == 2 && Project::read(&text).unwrap().track == q.track && text.contains("\"version\": 18"));
    let line = |i: usize| text[text.find("\"layers\"").unwrap()..].lines().nth(i + 1).unwrap().trim_end_matches(',').to_string();
    let l = q.track.layers[0].clone();
    let first = format!("\"id\": {},", l.clip.id);
    assert!(Project::read(&text.replace(&line(0), &line(0).replace(&first, &format!("\"id\": {},", q.track.clips[0].id)))).is_err());
    assert!(Project::read(&text.replace(&line(0), &line(0).replace("\"lane\": 0", "\"lane\": 4"))).is_err());
    assert!(Project::read(&text.replace(&line(0), &format!("{},{}", line(0), line(0).replace(&first, "\"id\": 900,")))).is_err());
    // As version 8 wrote it, without them.
    let old = text[..text.find("\"layers\"").unwrap()].replace("\"version\": 18", "\"version\": 8") + &text[text.find("\"music\"").unwrap()..];
    let old = Project::read(&old).unwrap();
    assert!(old.track.layers.is_empty() && old.track.clips == q.track.clips && old.track.titles == q.track.titles);
}

fn refused() {
    let edits = [
        Edit::Insert { at: 4, clip: clip(9, 1) }, Edit::Insert { at: 0, clip: clip(9, 0) }, Edit::Delete { at: 3 },
        Edit::Move { from: 1, to: 1 }, Edit::Move { from: 0, to: 3 }, Edit::Trim { at: 0, from: -1, len: TICKS },
        Edit::Trim { at: 0, from: 0, len: MIN_LEN - 1 }, Edit::Trim { at: 0, from: 0, len: 2 * TICKS },
        Edit::Split { at: 0, offset: MIN_LEN - 1, id: 7 }, Edit::Split { at: 0, offset: 2 * TICKS, id: 7 },
        Edit::Join { at: 0 }, Edit::Join { at: 2 }, Edit::SetMuted { at: 0, muted: false },
        Edit::SetVolume { at: 0, volume: 100 }, Edit::SetVolume { at: 0, volume: MAX_VOLUME + 1 }, Edit::SetVolume { at: 3, volume: 5 },
        Edit::SetSpeed { at: 0, speed: 100, len: TICKS }, Edit::SetSpeed { at: 3, speed: 200, len: TICKS }, Edit::SetSpeed { at: 0, speed: MIN_SPEED - 1, len: TICKS },
        Edit::SetSpeed { at: 0, speed: MAX_SPEED + 1, len: TICKS }, Edit::SetSpeed { at: 0, speed: 200, len: MIN_LEN - 1 }, Edit::Insert { at: 0, clip: Clip { speed: 0, ..clip(9, 1) } },
        Edit::AddSound { sound: sound(11, 20, 1) }, Edit::AddSound { sound: sound(9, 2, 1) }, Edit::AddSound { sound: sound(9, 0, 2) },
        Edit::AddSound { sound: sound(9, 0, 20) }, Edit::AddSound { sound: sound(9, -1, 1) }, Edit::AddSound { sound: sound(9, 8, 0) },
        Edit::DeleteSound { id: 1 }, Edit::SetSound { sound: sound(11, 1, 2) }, Edit::SetSound { sound: sound(11, 4, 2) },
        Edit::SetSound { sound: Sound { media: 2, ..sound(11, 1, 2) } }, Edit::SetSound { sound: sound(9, 8, 1) },
        Edit::SplitSound { id: 11, offset: 1, new: 9 }, Edit::SplitSound { id: 11, offset: TICKS, new: 12 }, Edit::JoinSound { id: 11 }, Edit::JoinSound { id: 12 },
        Edit::SetSound { sound: Sound { fade: -1, ..sound(12, 5, 1) } },
        Edit::AddTitle { title: title(21, 8, 1) }, Edit::AddTitle { title: title(9, 2, 1) }, Edit::AddTitle { title: title(9, -1, 1) }, Edit::DeleteTitle { id: 9 },
        Edit::SetTitle { title: title(21, 1, 2) }, Edit::SetTitle { title: title(21, 4, 2) }, Edit::SetTitle { title: title(9, 8, 1) },
        Edit::SetTitle { title: Title { text: String::new(), ..title(21, 1, 2) } }, Edit::SetTitle { title: Title { size: MAX_SIZE + 1, ..title(21, 1, 2) } },
        Edit::SwapTitles { gone: vec![], titles: vec![] }, Edit::SwapTitles { gone: vec![], titles: vec![title(8, 0, 1), title(9, 2, 1)] }, Edit::SwapTitles { gone: vec![], titles: vec![title(9, 7, 1), title(9, 9, 1)] },
        Edit::SwapTitles { gone: vec![], titles: vec![title(21, 9, 1)] }, Edit::SwapTitles { gone: vec![], titles: vec![title(9, 0, 1), title(8, 9, 0)] }, Edit::SwapTitles { gone: vec![21, 9], titles: vec![] }, Edit::SwapTitles { gone: vec![22], titles: vec![title(9, 1, 1)] },
        Edit::AddLayer { layer: layer(31, 8, 1, 0) }, Edit::AddLayer { layer: layer(9, 2, 1, 0) }, Edit::AddLayer { layer: layer(9, 8, 1, 1) }, Edit::AddLayer { layer: layer(9, 0, 1, LAYERS) },
        Edit::AddLayer { layer: layer(9, -1, 1, 0) }, Edit::AddLayer { layer: layer(9, 8, 0, 0) }, Edit::AddLayer { layer: Layer { clip: Clip { join: Some(Join { kind: Kind::Dissolve, len: MIN_JOIN }), ..clip(9, 1) }, ..layer(9, 8, 1, 0) } },
        Edit::AddLayer { layer: Layer { clip: Clip { volume: MAX_VOLUME + 1, ..clip(9, 1) }, ..layer(9, 8, 1, 0) } }, Edit::AddLayer { layer: Layer { clip: Clip { speed: 0, ..clip(9, 1) }, ..layer(9, 8, 1, 0) } },
        Edit::DeleteLayer { id: 1 }, Edit::SetLayer { layer: layer(31, 1, 2, 0) }, Edit::SetLayer { layer: layer(31, 4, 2, 0) }, Edit::SetLayer { layer: layer(31, 1, 2, 1) }, Edit::SetLayer { layer: layer(9, 8, 1, 0) },
        Edit::SetLayer { layer: Layer { clip: Clip { media: 2, ..clip(31, 2) }, ..layer(31, 1, 2, 0) } }, Edit::SetViews { views: vec![] }, Edit::SetViews { views: vec![(31, View::PLAIN), (1, View::PLAIN)] }, Edit::SetViews { views: vec![(9, looking([5; 4], Pose::PLAIN))] },
        Edit::SetViews { views: vec![(1, looking([5; 4], Pose::PLAIN)), (1, looking([6; 4], Pose::PLAIN))] }, Edit::Insert { at: 0, clip: Clip { view: looking([0, 101, 0, 0], Pose::PLAIN), ..clip(9, 1) } },
        Edit::SetViews { views: vec![(31, looking([101, 0, 0, 0], Pose::PLAIN))] }, Edit::SetViews { views: vec![(1, looking([5; 4], Pose::PLAIN)), (31, looking(PLAIN, Pose { scale: 0, ..Pose::PLAIN }))] },
        Edit::SplitLayer { id: 31, offset: 1, new: 9 }, Edit::SplitLayer { id: 31, offset: TICKS, new: 32 }, Edit::JoinLayer { id: 31 }, Edit::JoinLayer { id: 32 }, Edit::JoinLayer { id: 33 },
        Edit::SetTitle { title: Title { x: -1, ..title(21, 1, 2) } }, Edit::SetTitle { title: Title { y: WHOLE + 1, ..title(21, 1, 2) } },
    ];
    for e in edits.iter() {
        let mut t = three();
        assert_eq!(t.apply(e.clone()), None);
        assert_eq!(t, three());
    }
}

fn sample() -> Project {
    let mut p = Project::new();
    let a = p.add_media("D:\\Phim \"thử\"\\bãi biển\t1.mp4", 10 * TICKS, 1920, 1080, true);
    let b = p.add_media("C:/b.mp4", 5 * TICKS + 12_345, 1280, 720, false);
    assert_eq!(p.add_media("C:/b.mp4", 1, 1, 1, false), b); // the same file is added once
    let c = p.add_media("C:/nhạc.mp3", 60 * TICKS, 0, 0, true);
    assert!(p.insert_music(c, 0).is_none()); // nothing to lie under yet
    assert!(p.insert_media(a, 0) && p.insert_media(b, 1) && p.split(4 * TICKS));
    assert!(!p.insert_media(c, 0) && p.insert_music(b, 0).is_none()); // nothing to see, nothing to hear
    let m = p.insert_music(c, 6 * TICKS).unwrap();
    let s = p.track.music[0];
    assert!(s.id == m && s.start == 6 * TICKS && s.start + s.len == p.track.duration());
    p.insert_music(a, TICKS).unwrap();
    assert!(p.track.music[0].start == TICKS && p.track.music[0].len == 5 * TICKS); // up to the other one
    // With SOUNDS = 4 audio lanes, inserting at 2 s fills lanes 1..3 and only fails once all lanes are full.
    for lane in 1..SOUNDS as u32 {
        let extra = p.insert_music(c, 2 * TICKS).unwrap();
        assert_eq!(p.track.music[p.track.sound(extra).unwrap()].lane, lane);
    }
    assert!(p.insert_music(c, 2 * TICKS).is_none()); // all SOUNDS lanes full from there on
    for _ in 1..SOUNDS { assert!(p.undo()); }
    p.split_sound(m, 8 * TICKS).unwrap();
    p.run(Edit::SetSound { sound: Sound { volume: 40, muted: true, fade: FADE, ..p.track.music[0] } });
    assert!(p.set_speed(1, 80));
    p.insert_title("Tiêu đề \"1\"\ndòng hai 👋", 0).unwrap();
    let d = p.add_picture("C:/ảnh.png", 640, 480);
    assert!(p.insert_media(d, 1) && each(&mut p, 1, 1, |v| v.pose = Pose { x: -20, scale: 250, angle: -90, opacity: 40, crop: [1, 2, 3, 4], flip: [true, false], ..Pose::PLAIN }));
    let over = p.insert_layer(b, TICKS, 0).unwrap();
    assert!(p.insert_layer(d, 2 * TICKS, 1).is_some() && p.run(Edit::SetViews { views: vec![(over, View { keys: vec![key(0, 0, 100), Key { ease: Ease::Spring, ..key(0, 1, 900) }, Key { ease: Ease::Curve([1, -5, 3, 140]), ..key(3, 1, -720) }], ..looking([0, 0, -100, 5], Pose { x: 1000, opacity: 70, ..Pose::PLAIN }) })] }) && p.set_layer_speed(over, 150));
    p
}

/// At every speed: the length, the parts after a split, and how far an edge can go.
fn speeds() {
    for speed in MIN_SPEED..MAX_SPEED + 1 {
        let mut p = Project::new();
        let m = p.add_media("a", 10 * TICKS + 12_345, 640, 360, true);
        assert!(p.insert_media(m, 0) && p.run(Edit::Trim { at: 0, from: 777, len: 9 * TICKS + 1 }));
        let whole = p.track.clone();
        if speed != 100 { assert!(p.set_speed(0, speed)); }
        let c = p.track.clips[0].clone();
        assert!(c.from == 777 && c.span() <= 9 * TICKS + 1 && c.span() >= 9 * TICKS - 4 && c.len == lasting(9 * TICKS + 1, speed));
        let t = c.len / 3 + 1;
        assert!(p.split(t));
        let (a, b) = (p.track.clips[0].clone(), p.track.clips[1].clone());
        assert!(a.speed == speed && b.speed == speed && a.len + b.len == c.len && b.from == a.from + a.span());
        assert!(b.from + b.span() <= c.from + c.span());
        assert!(p.undo() && p.track.clips[0] == c);
        // As long as there is anything in the file, and no longer.
        let most = lasting(p.media[0].duration - c.from, speed);
        assert!(p.run(Edit::Trim { at: 0, from: c.from, len: most }));
        assert!(!p.run(Edit::Trim { at: 0, from: c.from, len: most + 100 / speed as i64 + 2 }));
        while p.track != whole { assert!(p.undo()); }
    }
    let mut p = Project::new();
    let m = p.add_media("a", MIN_LEN * 3, 640, 360, true);
    assert!(p.insert_media(m, 0) && !p.set_speed(0, 400) && p.set_speed(0, 300) && !p.set_speed(1, 200)); // too short to see
}

fn history() {
    let mut p = sample();
    assert_eq!(p.media[0].name(), "bãi biển\t1.mp4");
    let before = p.track.clone();
    assert!(!p.run(Edit::Trim { at: 0, from: 7 * TICKS, len: 4 * TICKS })); // past the end of the media
    assert!(p.run(Edit::Delete { at: 0 }) && p.undo());
    assert_eq!(p.track, before);
    assert!(p.history.can_redo() && p.run(Edit::SetMuted { at: 0, muted: true }) && !p.history.can_redo());
    for i in 0..MAX_UNDO + 50 { assert!(p.run(Edit::SetMuted { at: 1, muted: i % 2 == 0 })); }
    let mut n = 0;
    while p.undo() { n += 1; }
    assert_eq!(n, MAX_UNDO);
}

struct Random(u64);
impl Random {
    fn below(&mut self, n: i64) -> i64 {
        self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17;
        (self.0 >> 1) as i64 % n
    }
}

fn random_edits() {
    for seed in 1..41u64 {
        let mut r = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut p = Project::new();
        for i in 0..3 { p.add_media(&format!("m{}", i), (i + 1) * 3 * TICKS + i, 640, 360, true); }
        let first = p.track.clone();
        let mut done = 0;
        for _ in 0..480 {
            let n = p.track.clips.len() as i64 + 1; // one too many, so that some edits are refused
            let at = r.below(n) as usize;
            let ok = match r.below(16) {
                0 => { let m = 1 + r.below(4) as u32; p.insert_media(m, at) }
                1 => p.run(Edit::Delete { at }),
                2 => { let to = r.below(n) as usize; p.run(Edit::Move { from: at, to }) }
                3 => { let (from, len) = (r.below(9 * TICKS) - TICKS, r.below(6 * TICKS)); p.run(Edit::Trim { at, from, len }) }
                4 => { let t = r.below(p.track.duration() + 10); p.split(t) }
                5 => p.run(Edit::SetMuted { at, muted: r.below(2) == 0 }),
                6 => p.run(Edit::SetVolume { at, volume: r.below(220) as u32 }),
                12 => p.set_speed(at, r.below(450) as u32),
                13 => { let m = 1 + r.below(4) as u32; let t = r.below(20 * TICKS); p.insert_layer(m, t, r.below(3) as u32).is_some() }
                14 | 15 => {
                    let i = r.below(p.track.layers.len() as i64 + 1) as usize;
                    if i == p.track.layers.len() { p.run(Edit::DeleteLayer { id: 9999 }) }
                    else {
                        let l = p.track.layers[i].clone();
                        let t = r.below(20 * TICKS) - TICKS;
                        match r.below(6) {
                            0 => p.run(Edit::DeleteLayer { id: l.clip.id }),
                            1 => p.split_layer(l.clip.id, t).is_some(),
                            2 => p.set_layer_speed(l.clip.id, r.below(450) as u32),
                            3 => { let v = l.clip.view.keyed(r.below(9 * TICKS), &POSE[..r.below(5) as usize]); let id = l.clip.id; p.run(Edit::SetViews { views: vec![(id, View { look: [r.below(120) as i32, 0, 0, 0], ..v })] }) },
                            _ => p.run(Edit::SetLayer { layer: Layer { start: t, lane: r.below(3) as u32, clip: Clip { from: r.below(3 * TICKS), len: r.below(6 * TICKS), ..l.clip } } }),
                        }
                    }
                }
                7 => { let m = 1 + r.below(4) as u32; let t = r.below(20 * TICKS); p.insert_music(m, t).is_some() }
                8 => { let t = r.below(20 * TICKS); p.insert_title("chữ", t).is_some() }
                9 => {
                    let i = r.below(p.track.titles.len() as i64 + 1) as usize;
                    if i == p.track.titles.len() { p.run(Edit::DeleteTitle { id: 9999 }) }
                    else {
                        let old = p.track.titles[i].clone();
                        let t = r.below(20 * TICKS) - TICKS;
                        if r.below(3) == 0 { p.run(Edit::DeleteTitle { id: old.id }) }
                        else { p.run(Edit::SetTitle { title: Title { start: t, len: r.below(6 * TICKS), size: r.below(320) as u32, lane: r.below(4) as u32, x: r.below(10_100) as i32, ..old } }) }
                    }
                }
                k => {
                    let i = r.below(p.track.music.len() as i64 + 1) as usize;
                    if i == p.track.music.len() { p.run(Edit::DeleteSound { id: 9999 }) }
                    else {
                        let s = p.track.music[i];
                        let t = r.below(20 * TICKS) - TICKS;
                        match r.below(4) {
                            0 => p.run(Edit::DeleteSound { id: s.id }),
                            1 => p.split_sound(s.id, t).is_some(),
                            2 => { let start = room(&p.track.sound_lane(s.lane), t, s.len, s.id); let moved = p.run(Edit::SetSound { sound: Sound { start, ..s } }); assert!(moved || start == s.start); moved }
                            _ => p.run(Edit::SetSound { sound: Sound { start: t, from: r.below(3 * TICKS), len: r.below(6 * TICKS), volume: k as u32, ..s } }),
                        }
                    }
                }
            };
            if ok { done += 1; }
            for (i, c) in p.track.clips.iter().enumerate() {
                let m = p.find(c.media).unwrap();
                assert!(c.from >= 0 && c.len >= MIN_LEN && c.from + c.span() <= m.duration);
                assert_eq!(p.track.find(p.track.start(i)), Some((i, 0)));
                assert!(p.track.clips.iter().filter(|o| o.id == c.id).count() == 1);
            }
            let mut free = (0, 0);
            for s in p.track.music.iter() {
                assert!((s.lane as usize) < SOUNDS && (s.lane, s.start) >= free && s.from >= 0 && s.len >= MIN_LEN && s.from + s.len <= p.find(s.media).unwrap().duration);
                assert!(p.track.music.iter().filter(|o| o.id == s.id).count() == 1);
                free = (s.lane, s.end());
            }
            let mut free = (0, 0);
            for l in p.track.layers.iter() {
                let c = l.clip.clone();
                assert!(l.lane < LAYERS && (l.lane, l.start) >= free && c.from >= 0 && c.len >= MIN_LEN && c.from + c.span() <= p.find(c.media).unwrap().duration);
                assert!(p.track.layers.iter().filter(|o| o.clip.id == c.id).count() == 1 && p.track.clips.iter().all(|o| o.id != c.id));
                free = (l.lane, l.end());
            }
            for r in plan(&p).runs[2..].iter() { let mut t = 0; for x in r.iter() { assert!(x.start == t && x.end > t); t = x.end; } }
            let mut free = (0, 0);
            for s in p.track.titles.iter() { assert!(s.lane < LANES && (s.lane, s.start) >= free && s.len >= MIN_LEN); free = (s.lane, s.end()); }
        }
        assert!(done > 100 && done < MAX_UNDO);
        let last = p.track.clone();
        let mut undone = 0;
        while p.undo() { undone += 1; }
        assert_eq!(undone, done);
        assert_eq!(p.track, first);
        while p.redo() {}
        assert_eq!(p.track, last);
        let q = match Project::read(&p.write("")) { Ok(q) => q, Err(e) => panic!("{}: {}", e, p.write("")) };
        assert!(q.track == p.track && q.media == p.media);
    }
}

fn files() {
    let p = sample();
    let text = p.write("");
    let mut q = Project::read(&text).unwrap();
    assert!(q.track == p.track && q.media == p.media);
    let id = q.id();
    assert!(q.media.iter().all(|m| m.id < id) && q.track.clips.iter().all(|c| c.id < id) && q.track.music.iter().all(|c| c.id < id) && q.track.titles.iter().all(|c| c.id < id) && q.track.layers.iter().all(|l| l.clip.id < id));
    // As phase 2 wrote it.
    let old = Project::read("{\"version\": 1, \"media\": [{\"id\": 1, \"path\": \"a\", \"duration\": 999999999, \"width\": 2, \"height\": 2, \"audio\": true}], \"clips\": [{\"id\": 2, \"media\": 1, \"from\": 0, \"length\": 999999999, \"muted\": false}]}").unwrap();
    assert!(old.track.clips[0].volume == 100 && old.track.music.is_empty());
    // As the first part of phase 3 wrote it.
    let old = Project::read("{\"version\": 2, \"media\": [{\"id\": 1, \"path\": \"a\", \"duration\": 999999999, \"width\": 2, \"height\": 2, \"audio\": true}], \"clips\": [], \"music\": [{\"id\": 2, \"media\": 1, \"start\": 0, \"from\": 0, \"length\": 999999999, \"muted\": false, \"volume\": 50}]}").unwrap();
    assert!(old.track.music[0].fade == 0 && old.track.music[0].volume == 50 && old.track.titles.is_empty() && old.frame.is_none());
    // As the second part of phase 3 wrote it, and with speeds that make no sense.
    let clip = |version: u32, speed: &str| Project::read(&format!("{{\"version\": {}, \"frame\": \"auto\", \"media\": [{{\"id\": 1, \"path\": \"a\", \"duration\": 999999999, \"width\": 2, \"height\": 2, \"audio\": true}}], \"clips\": [{{\"id\": 2, \"media\": 1, \"from\": 0, \"length\": 99999999, \"muted\": false, \"volume\": 100{}}}], \"music\": [], \"titles\": []}}", version, speed));
    assert!(clip(3, "").unwrap().track.clips[0].speed == 100 && clip(4, ", \"speed\": 400").unwrap().track.clips[0].speed == 400);
    for bad in ["", ", \"speed\": 0", ", \"speed\": 24", ", \"speed\": 401", ", \"speed\": -100"] { assert!(clip(4, bad).is_err()); }
    // Cut short anywhere: refused.
    let body = text.trim_end();
    for i in 0..body.len() { if body.is_char_boundary(i) { assert!(Project::read(&body[..i]).is_err()); } }
    // Any one byte replaced: an answer, whichever, and no panic.
    for i in 0..body.len() {
        for c in [b'"', b'{', b'9', b'-', b'\\', b','] {
            let mut b = body.as_bytes().to_vec();
            b[i] = c;
            if let Ok(s) = String::from_utf8(b) {
                if let Ok(p) = Project::read(&s) { p.track.duration(); }
            }
        }
    }
    for bad in ["", "[]", "{\"version\": 99}", "{\"version\": 1}", "{\"version\": 1, \"media\": [], \"clips\": [{\"id\": 1, \"media\": 5, \"from\": 0, \"length\": 999999999, \"muted\": false}]}"] {
        assert!(Project::read(bad).is_err());
    }
    let mut deep = String::new();
    for _ in 0..100_000 { deep.push('['); }
    assert!(Project::read(&deep).is_err());
}

fn paths() {
    for (folder, path, want) in [("D:\\a\\b\\", "D:\\a\\b\\x.mp4", "x.mp4"), ("D:\\a\\b\\", "d:\\A\\Phim hè\\x.mp4", "..\\Phim hè\\x.mp4"), ("D:\\", "D:\\v\\x.mp4", "v\\x.mp4"),
        ("D:\\a\\", "D:\\x.mp4", "..\\x.mp4"), ("\\\\pc\\s\\a\\", "\\\\pc\\s\\x.mp4", "..\\x.mp4"), ("D:\\a\\b\\", "D:\\a\\b", "..\\b")] {
        assert_eq!(relative(folder, path).unwrap(), want);
        assert_eq!(joined(folder, want).unwrap().to_lowercase(), path.to_lowercase());
    }
    for (folder, path) in [("D:\\a\\", "C:\\a\\x.mp4"), ("", "C:\\x.mp4"), ("D:\\a\\", "x.mp4"), ("\\\\pc\\s\\", "\\\\pc\\other\\x.mp4"), ("D:\\a\\", "\\\\pc\\s\\x.mp4")] { assert!(relative(folder, path).is_none()); }
    for (folder, r) in [("", "x"), ("D:\\a\\", ""), ("D:\\a\\", "..\\..\\..\\x"), ("D:\\a\\", "C:\\x"), ("D:\\a\\", "\\\\pc\\s\\x")] { assert!(joined(folder, r).is_none()); }
    let mut p = Project::new();
    let a = p.add_media("D:\\phim\\v\\x.mp4", TICKS, 2, 2, true);
    p.add_media("E:\\y.mp4", TICKS, 2, 2, true);
    let q = Project::read(&p.write("D:\\phim\\")).unwrap();
    assert!(q.media == p.media && q.beside.len() == 1 && q.beside[0].0 == a && q.beside[0].1.as_str() == "v\\x.mp4");
    assert!(Project::read(&p.write("")).unwrap().beside.is_empty());
}

/// Transitions: how far they reach, what they do to the two runs, and the file.
fn joins() {
    let mut p = Project::new();
    let m = p.add_media("a", 20 * TICKS, 2, 2, true);
    for i in 0..4 { assert!(p.insert_media(m, i) && p.run(Edit::Trim { at: i, from: 5 * TICKS, len: 4 * TICKS })); }
    assert!(plan(&p).runs[1].is_empty() && plan(&p).crosses.is_empty());
    let j = |kind: Kind, len: i64| Some(Join { kind, len });
    for bad in [0, MIN_JOIN - 1, MAX_JOIN + 1, -TICKS] { assert!(!p.run(Edit::SetJoin { at: 1, join: j(Kind::Dissolve, bad) })); }
    assert!(!p.run(Edit::SetJoin { at: 4, join: j(Kind::Black, TICKS) }) && !p.run(Edit::SetJoin { at: 1, join: None }));
    assert!(p.run(Edit::SetJoin { at: 0, join: j(Kind::Dissolve, TICKS) }) && p.track.joined(0).is_none()); // nothing before it
    assert!(p.run(Edit::SetJoin { at: 1, join: j(Kind::Dissolve, TICKS) }) && p.run(Edit::SetJoin { at: 2, join: j(Kind::Black, TICKS) }));
    let q = plan(&p);
    let s = 10_000_000;
    let spans = |r: usize| q.runs[r].iter().map(|x| (x.start, x.end, x.from, x.path.is_empty())).collect::<Vec<_>>();
    assert_eq!(spans(0), vec![(0, 45 * s / 10, 5 * s, false), (45 * s / 10, 16 * s, 0, true)]);
    assert_eq!(spans(1), vec![(0, 35 * s / 10, 0, true), (35 * s / 10, 8 * s, 45 * s / 10, false), (8 * s, 12 * s, 5 * s, false), (12 * s, 16 * s, 5 * s, false)]);
    assert!(q.runs[1][2].continues(&q.runs[1][3]) == false && p.track.duration() == 16 * TICKS);
    assert!(q.order(0) == (Some(0), None) && q.order(4 * s) == (Some(0), Some(1)) && q.order(45 * s / 10) == (Some(1), None) && q.order(16 * s) == (None, None));
    assert!(q.crosses.len() == 2 && (q.crosses[1].start, q.crosses[1].end) == (75 * s / 10, 85 * s / 10));
    let a = &q.runs[0][0];
    let b = &q.runs[1][1];
    assert!(a.rise == 0 && a.fade == 48_000 && a.round_end && b.rise == 48_000 && b.round && b.fade == 24_000 && !b.round_end && b.s_from == 45 * 4_800);
    // At another speed as much of the file goes by as is needed.
    assert!(p.set_speed(1, 200));
    let q = plan(&p);
    assert!(q.runs[1][1].from == 4 * s && q.runs[1][1].in_file(s / 2) == 5 * s);
    p.undo();
    // It never reaches further than the middle of a clip, so that two of them can't meet.
    assert!(p.run(Edit::SetJoin { at: 2, join: j(Kind::Dissolve, 2 * TICKS) }) && p.run(Edit::Trim { at: 1, from: 5 * TICKS, len: TICKS / 2 }));
    assert!(p.track.joined(1) == Some((Kind::Dissolve, TICKS / 4)) && p.track.joined(2) == Some((Kind::Dissolve, TICKS / 4)));
    for r in plan(&p).runs[..2].iter() { let mut t = 0; for x in r.iter() { assert!(x.start == t && x.end > t); t = x.end; } assert!(t == plan(&p).runs[0].last().unwrap().end); }
    p.undo();
    // The second part of a split has none, and joining the parts again gives back what was.
    let was = p.track.clone();
    assert!(p.split(5 * TICKS) && p.track.clips[1].join == j(Kind::Dissolve, TICKS) && p.track.clips[2].join.is_none());
    assert!(p.undo() && p.track == was && p.redo() && p.undo() && p.track == was);
    let text = p.write("");
    assert!(Project::read(&text).unwrap().track == p.track);
    for (from, to) in [("\"dissolve\"", "\"unknown_join\""), ("\"dissolve\"", "3"), ("\"join_length\": 705600000", "\"join_length\": 1"), ("\"join_length\": 705600000", "\"x\": 1")] {
        assert!(text.contains(from) && Project::read(&text.replacen(from, to, 1)).is_err());
    }
    while p.undo() {}
    assert!(p.track.clips.is_empty());
}

/// Colors: one step for however many clips, and the file.
fn looks() {
    let mut p = Project::new();
    let m = p.add_media("a", 20 * TICKS, 2, 2, true);
    for i in 0..3 { assert!(p.insert_media(m, i)); }
    let played = p.played;
    let warm = [10, -20, 100, -100];
    assert!(each(&mut p, 1, 1, |v| v.look = warm) && !each(&mut p, 1, 1, |v| v.look = warm));
    for bad in [[0, 101, 0, 0], [-101, 0, 0, 0]] { assert!(!each(&mut p, 0, 3, |v| v.look = bad)); }
    assert!(each(&mut p, 0, 3, |v| v.look = warm) && p.played == played && p.track.clips[2].view.look == warm);
    assert!(p.split(TICKS) && p.track.clips[1].view.look == warm);
    let text = p.write("");
    assert!(Project::read(&text).unwrap().track == p.track);
    for bad in ["[10, -20, 100]", "[10, -20, 101, 0]", "7", "[1, 2, 3, null]"] { assert!(Project::read(&text.replacen("[10, -20, 100, -100]", bad, 1)).is_err()); }
    assert!(p.undo() && p.undo() && p.track.clips[0].view.look == PLAIN && p.track.clips[1].view.look == warm && p.undo() && p.track.clips[1].view.look == PLAIN);
}

/// Keys: the curves, what a change does to them, and that a cut or another speed leaves the picture as it was.
fn keys() {
    let curves = [Ease::STRAIGHT, Ease::Curve([65, 0, 35, 100]), Ease::Curve([34, 156, 64, 100]), Ease::Curve([87, 0, 13, 100]), Ease::Spring, Ease::Bounce, Ease::Hold];
    for e in curves {
        assert!(e.at(0.0) == 0.0 && e.at(1.0) == 1.0 && e.at(-1.0) == 0.0 && e.at(2.0) == 1.0);
        let mut last = 0.0;
        for i in 1..1000 { // nowhere a jump, but in the one that is made to
            let y = e.at(i as f64 / 1000.0);
            assert!(e == Ease::Hold && y == 0.0 || (y - last).abs() < 0.02, "{:?} at {}: {} after {}", e, i, y, last);
            last = y;
        }
    }
    assert!((Ease::STRAIGHT.at(0.3) - 0.3).abs() < 1e-9 && (curves[1].at(0.5) - 0.5).abs() < 1e-6 && curves[1].at(0.1) < 0.02 && curves[2].at(0.6) > 1.05);

    let v = View { keys: vec![key(0, 1, 0), key(0, 3, 1000), key(3, 1, 0), key(3, 2, 720)], ..View::PLAIN };
    assert!(v.valid() && v.moves(&PLACE) && !v.moves(&COLORS) && v.moments() == vec![TICKS, 2 * TICKS, 3 * TICKS]);
    let x = |t: i64| v.values(t)[0];
    assert!(x(0) == 0.0 && x(TICKS) == 0.0 && x(2 * TICKS) == 500.0 && x(3 * TICKS) == 1000.0 && x(9 * TICKS) == 1000.0 && (x(TICKS + TICKS / 1000) - 0.5).abs() < 1e-3);
    assert!(v.values(TICKS * 3 / 2)[1..9] == [5000.0, 100.0, 360.0, 100.0, 0.0, 0.0, 0.0, 0.0]);
    assert!(View { keys: vec![Key { ease: Ease::Curve([34, 200, 64, 200]), ..key(4, 0, 0) }, key(4, 1, 100)], ..View::PLAIN }.values(TICKS / 2)[4] == 100.0); // no more than all of it
    for bad in [vec![key(0, 2, 0), key(0, 1, 0)], vec![key(0, 1, 0), key(0, 1, 1)], vec![key(15, 1, 0)], vec![key(2, 1, 9)], vec![key(3, 1, 3601)], vec![key(0, -1, 0)], vec![Key { ease: Ease::Curve([101, 0, 0, 0]), ..key(0, 1, 0) }],
        vec![Key { ease: Ease::Curve([0, 201, 0, 0]), ..key(0, 1, 0) }], (0..MOST_KEYS as i64 + 1).map(|i| key(0, i, 0)).collect()] { assert!(!View { keys: bad, ..View::PLAIN }.valid()); }

    // What moves gets a key where it is changed, and the rest is changed for all of the clip.
    let old = v.pose_at(2 * TICKS);
    assert!(old.x == 500 && old.angle == 720);
    let w = v.posed(2 * TICKS, &old, &Pose { y: 7000, scale: 200, angle: 800, flip: [true, false], ..old });
    assert!(w.valid() && w.pose.scale == 200 && w.pose.flip[0] && w.of(1).is_empty() && w.pose.y == 7000 && w.of(3)[1].value == 80_000 && w.of(0).len() == 3 && w.of(0)[1].value == 50_000);
    let w = v.keyed(2 * TICKS, &POSE);
    assert!(w.valid() && POSE.iter().all(|p| w.has(*p, 2 * TICKS)) && (0..40).all(|i| w.values(i * TICKS / 10) == v.values(i * TICKS / 10)));
    assert!(w.unkeyed(2 * TICKS, &POSE).keys == vec![key(0, 1, 0), key(0, 3, 1000), key(3, 1, 0)]);
    let one = View::PLAIN.keyed(5, &COLORS);
    assert!(one.colored(5, &[0; 4], &[0, 9, 0, 0]).unkeyed(5, &COLORS) == View { look: [0, 9, 0, 0], ..View::PLAIN }); // it stays as it was
    assert!(v.moved(2 * TICKS, 5 * TICKS).values(4 * TICKS)[3] == 540.0 && v.reset(&POSE) == View::PLAIN && v.eased(Some(TICKS), Ease::Hold).values(2 * TICKS)[0] == 0.0 && v.eased(None, Ease::Hold).of(3)[1].ease == Ease::Hold);

    // A picture lies the same at the same moment of its file, however the clip is cut; and the file has all of it.
    let mut p = Project::new();
    let m = p.add_media("a", 20 * TICKS, 1920, 1080, true);
    assert!(p.insert_media(m, 0) && each(&mut p, 0, 1, |w| *w = v.keyed(TICKS, &COLORS).colored(2 * TICKS, &PLAIN, &[50, 0, 0, 0]).eased(Some(TICKS), Ease::Spring)));
    let first = p.track.clips[0].clone();
    assert!(p.run(Edit::Trim { at: 0, from: TICKS / 2, len: 5 * TICKS }) && p.split(TICKS) && p.set_speed(1, 250));
    for i in 0..100 {
        let t = p.track.duration() * i / 100;
        let (at, into) = p.track.find(t).unwrap();
        let c = &p.track.clips[at];
        assert!(c.view == first.view);
        let q = plan(&p);
        let s = q.on(0, to_100ns(t)).unwrap();
        assert!((s.view.values(from_100ns(s.in_file(to_100ns(t) - s.start)))[0] - first.view.values(c.at(into))[0]).abs() < 0.01);
    }
    let text = p.write("");
    assert!(Project::read(&text).unwrap().track == p.track);
    for (from, to) in [("\"ease\": \"spring\"", "\"ease\": \"none\""), ("\"of\": \"x\"", "\"of\": \"z\""), ("\"of\": \"x\", \"at\": 705600000", "\"of\": \"x\", \"at\": 2116800000"), ("\"value\": 72000", "\"value\": 9999999999"), ("\"value\": 72000", "\"value\": 999999")] {
        assert!(text.contains(from) && Project::read(&text.replacen(from, to, 1)).is_err());
    }
    while p.undo() {}
    assert!(p.track.clips.is_empty());
}

/// How pictures lie: one step for however many clips, only what makes sense, and the file.
fn poses() {
    let mut p = Project::new();
    let m = p.add_media("a", 20 * TICKS, 2, 2, true);
    for i in 0..3 { assert!(p.insert_media(m, i)); }
    let played = p.played;
    let far = Pose { x: 2 * WHOLE, y: -WHOLE, scale: MAX_SCALE, angle: 180, opacity: 0, crop: [WHOLE - MIN_CROP, 0, 0, WHOLE - MIN_CROP], flip: [true, false] };
    assert!(each(&mut p, 1, 1, |v| v.pose = far) && !each(&mut p, 1, 1, |v| v.pose = far));
    let wrong = [Pose { x: 2 * WHOLE + 1, ..far }, Pose { y: i32::MIN, ..far }, Pose { scale: 9, ..far }, Pose { scale: 1001, ..far }, Pose { angle: 181, ..far }, Pose { angle: -181, ..far },
        Pose { opacity: 101, ..far }, Pose { opacity: -1, ..far }, Pose { crop: [5000, 0, 4501, 0], ..far }, Pose { crop: [0, -1, 0, 0], ..far }, Pose { crop: [i32::MAX, 0, i32::MAX, 0], ..far }];
    for w in wrong { assert!(!each(&mut p, 0, 1, |v| v.pose = w)); }
    assert!(p.split(21 * TICKS) && p.track.clips[2].view.pose == far); // both parts lie as the whole did
    let text = p.write("");
    assert!(Project::read(&text).unwrap().track == p.track);
    assert!(p.undo() && p.undo() && p.track.clips[1].view.pose == Pose::PLAIN && p.played == played + 2);
    for (from, to) in [("\"scale\": 1000", "\"scale\": 1001"), ("\"scale\": 1000", "\"scale\": 99999999999"), ("\"flip\": [true, false]", "\"flip\": [true]"), ("\"opacity\": 0, ", ""), ("[9500, 0, 0, 9500]", "[9500, 0, 1, 9500]")] {
        assert!(text.contains(from) && Project::read(&text.replacen(from, to, 1)).is_err());
    }
    assert!(Project::read(&text.replace("\"version\": 18", "\"version\": 19")).is_err());
    // A picture: some seconds from the middle of its long time, so that both ends can be pulled; and no speed.
    let mut p = Project::new();
    let s = p.add_picture("b.jpg", 3000, 4000);
    assert!(p.insert_media(s, 0) && p.track.duration() == STILL_LEN && p.tall() && !p.set_speed(0, 200) && p.insert_music(s, 0).is_none());
    let c = p.track.clips[0].clone();
    assert!(p.run(Edit::Trim { at: 0, from: c.from - 600 * TICKS, len: 3000 * TICKS }) && p.split(1000 * TICKS) && p.undo() && p.track.clips.len() == 1);
    assert!(!p.run(Edit::Trim { at: 0, from: 1, len: STILL }));
    let text = p.write("");
    let q = Project::read(&text).unwrap();
    assert!(q.media == p.media && q.media[0].still && q.track == p.track);
    assert!(Project::read(&text.replace("\"speed\": 100", "\"speed\": 200")).is_err());
}

/// Titles on several lanes: where new ones go, moving between lanes, and the file.
fn lanes() {
    let mut p = Project::new();
    let m = p.add_media("a", 10 * TICKS, 2, 2, true);
    assert!(p.insert_media(m, 0));
    let put = |p: &mut Project, t: i64| { let id = p.insert_title("x", t).unwrap(); let t = &p.track.titles[p.track.title(id).unwrap()]; (t.lane, t.start, t.len) };
    let s = TICKS;
    assert!(put(&mut p, 2 * s) == (0, 2 * s, 3 * s) && put(&mut p, 2 * s) == (1, 2 * s, 3 * s) && put(&mut p, 3 * s) == (2, 3 * s, 3 * s));
    assert!(put(&mut p, 4 * s) == (0, 5 * s, 3 * s)); // all three are taken: after the first
    assert!(put(&mut p, 3 * s / 2) == (2, 3 * s / 2, 3 * s / 2)); // half a second is too short on the others
    assert!(put(&mut p, 19 * s / 2) == (0, 19 * s / 2, s / 2)); // but not at the end
    let first = p.track.titles[0].clone();
    assert!(!p.run(Edit::SetTitle { title: Title { lane: 1, ..first.clone() } }) && !p.run(Edit::SetTitle { title: Title { lane: LANES, ..first.clone() } }));
    assert!(!p.run(Edit::AddTitle { title: Title { id: 999, lane: LANES, ..first.clone() } }));
    let was = p.track.clone();
    assert!(p.run(Edit::SetTitle { title: Title { lane: 1, start: 6 * s, ..first.clone() } }) && p.track.titles.iter().map(|t| t.lane).collect::<Vec<_>>() == vec![0, 0, 1, 1, 2, 2]);
    let text = p.write("");
    assert!(Project::read(&text).unwrap().track == p.track && p.undo() && p.track == was);
    for bad in ["\"lane\": 3", "\"lane\": -1", "\"x\": 1", "\"lane\": 1"] { assert!(Project::read(&text.replace("\"lane\": 2", bad)).is_err()); }
    // Before version 7 all of them were on one lane, and the file didn't say so.
    while p.track.titles.len() > 1 { let id = p.track.titles.last().unwrap().id; p.run(Edit::DeleteTitle { id }); }
    let old = p.write("").replace("\"version\": 18", "\"version\": 6").replace(", \"lane\": 0", "");
    assert!(!old.contains("lane") && Project::read(&old).unwrap().track == p.track);
}

/// Words of 0.3 s, each so many tenths after the one before.
fn said(all: &[(i64, &str)]) -> Vec<Word> {
    let mut t = 0;
    all.iter().map(|(gap, s)| { let start = t + gap * TICKS / 10; t = start + TICKS * 3 / 10; Word { start, end: t, text: String::from(*s) } }).collect()
}
fn caption_lines() {
    let text = |words: &Vec<Word>, room| lines(words, room).iter().map(|l| l.text.clone()).collect::<Vec<_>>();
    assert!(lines(&Vec::new(), 28).is_empty());
    // A pause ends a line, and what follows it begins with a capital.
    assert_eq!(text(&said(&[(0, "ĐÂY"), (0, "LÀ"), (6, "ỨNG"), (1, "DỤNG")]), 28), ["Đây là", "Ứng dụng"]);
    // Too long: it is cut at the longest pause, and what follows goes on in small letters.
    assert_eq!(text(&said(&[(0, "MỘT"), (0, "HAI"), (0, "BA"), (3, "BỐN"), (0, "NĂM"), (0, "SÁU"), (0, "BẢY")]), 16), ["Một hai ba", "bốn năm sáu bảy"]);
    let many = said(&vec![(1, "NGHIÊNG"); 200]);
    let all = lines(&many, 28);
    assert_eq!(all.iter().map(|l| l.text.split(' ').count()).sum::<usize>(), 200);
    for l in all.iter() { assert!(l.text.chars().count() <= 28 && l.end - l.start <= 5 * TICKS && l.end > l.start); }
    for w in all.windows(2) { assert!(w[0].end == w[1].start); } // no flicker between lines that follow at once
    // The last one stays a little, and one word is on for half a second at least.
    assert_eq!(lines(&said(&[(10, "XIN")]), 28)[0], Line { start: TICKS, end: TICKS * 16 / 10, text: String::from("Xin"), words: vec![Word { start: TICKS, end: TICKS * 13 / 10, text: String::from("Xin") }] });

    let mut p = sample();
    while let Some(t) = p.track.titles.first() { let id = t.id; p.run(Edit::DeleteTitle { id }); }
    let (was, last) = (p.track.clone(), p.track.duration());
    let own = p.insert_title("Của tôi", 0).unwrap();
    let words = said(&[(0, "MỘT"), (9, "HAI"), (40, "BA")]);
    let n = p.insert_captions(&lines(&words, 28), false);
    assert!(n == 3 && p.track.titles.len() == 4);
    for t in p.track.titles.iter() { assert!(t.end() <= last && (t.id == own || t.lane == if t.start < 3 * TICKS { 1 } else { 0 })); }
    assert!(Project::read(&p.write("")).unwrap().track == p.track);
    assert!(p.undo() && p.track.titles.len() == 1 && p.redo() && p.track.titles.len() == 4 && p.undo() && p.undo() && p.track == was);
    // Again: they take the place of the first ones, one of which was edited, but not of a title of one's own; or lie above.
    let own = p.insert_title("Của tôi", 0).unwrap();
    assert!(p.insert_captions(&lines(&words, 28), true) == 3 && p.captions() == 3);
    let old = p.track.titles.iter().find(|t| t.caption).unwrap().clone();
    assert!(p.run(Edit::SetTitle { title: Title { text: String::from("Đã sửa"), ..old } }) && p.captions() == 3);
    let mut p = Project::read(&p.write("")).unwrap();
    let first = p.track.clone();
    assert!(p.insert_captions(&Vec::new(), true) == 0 && p.track == first);
    assert!(p.insert_captions(&lines(&words[..1].to_vec(), 28), true) == 1 && p.captions() == 1 && p.track.titles.len() == 2 && p.track.title(own).is_some());
    assert!(p.undo() && p.track == first && p.redo() && p.captions() == 1 && p.undo());
    assert!(p.insert_captions(&lines(&words, 28), false) == 3 && p.captions() == 6 && p.track.titles.len() == 7 && p.undo() && p.track == first);
    p = sample();
    while let Some(t) = p.track.titles.first() { let id = t.id; p.run(Edit::DeleteTitle { id }); }
    // Nothing is put after the end of the clips.
    let late = vec![Line { start: last, end: last + TICKS, text: String::from("muộn"), words: Vec::new() }];
    assert!(p.insert_captions(&late, false) == 0 && p.insert_captions(&Vec::new(), false) == 0 && p.track == was);
}

/// Clip animations and motion blur: split/undo, speed changes, short clips, dissolves, save/load, and version 10 files.
fn motion_anim() {
    use motion::{Anim, AnimKind, View, MAX_ANIM, MIN_ANIM};
    let mut p = Project::new();
    let m = p.add_media("a", 20 * TICKS, 1920, 1080, true);
    assert!(p.insert_media(m, 0) && p.run(Edit::Trim { at: 0, from: 0, len: 4 * TICKS }));
    let id = p.track.clips[0].id;
    let enter = Some(Anim { kind: AnimKind::SlideLeft, len: TICKS });
    let leave = Some(Anim { kind: AnimKind::FadeOut, len: TICKS });
    let loop_ = Some(Anim { kind: AnimKind::Pulse, len: TICKS });
    let view = View { enter, leave, loop_, blur: 60, ..View::PLAIN };
    assert!(p.run(Edit::SetViews { views: vec![(id, view.clone())] }));

    // Split clip: first half keeps enter, second keeps leave, both keep loop & blur; undo restores both.
    let before = p.track.clone();
    assert!(p.split(2 * TICKS));
    assert_eq!(p.track.clips.len(), 2);
    assert_eq!(p.track.clips[0].view.enter, enter);
    assert_eq!(p.track.clips[0].view.leave, None);
    assert_eq!(p.track.clips[0].view.loop_, loop_);
    assert_eq!(p.track.clips[0].view.blur, 60);
    assert_eq!(p.track.clips[1].view.enter, None);
    assert_eq!(p.track.clips[1].view.leave, leave);
    assert_eq!(p.track.clips[1].view.loop_, loop_);
    assert_eq!(p.track.clips[1].view.blur, 60);
    assert!(p.undo() && p.track == before);
    assert!(p.redo() && p.track.clips[0].view.leave.is_none() && p.track.clips[1].view.leave == leave);
    assert!(p.undo() && p.track == before);

    // Same for a layer: SplitLayer and JoinLayer.
    let lid = p.insert_layer(m, 0, 0).unwrap();
    assert!(p.run(Edit::SetViews { views: vec![(lid, view.clone())] }));
    let before_l = p.track.clone();
    assert!(p.split_layer(lid, 2 * TICKS).is_some());
    assert_eq!(p.track.layers[0].clip.view.enter, enter);
    assert_eq!(p.track.layers[0].clip.view.leave, None);
    assert_eq!(p.track.layers[1].clip.view.enter, None);
    assert_eq!(p.track.layers[1].clip.view.leave, leave);
    assert!(p.undo() && p.track == before_l);

    // Speed change: clip animation is in timeline ticks, so its duration does not scale with speed.
    assert!(p.set_speed(0, 200));
    assert_eq!(p.track.clips[0].len, 2 * TICKS);
    let d_half = p.track.clips[0].view.delta(TICKS / 2, p.track.clips[0].len);
    assert!((d_half.dx - 10_000.0 * 0.125).abs() < 1.0); // SlideLeft out3(0.5) = 0.875 -> 0.125 left
    assert!(p.undo());

    // Very short clip: enter + leave > clip.len are scaled proportionally without mutating saved lengths.
    assert!(p.run(Edit::Trim { at: 0, from: 0, len: TICKS / 2 }));
    let v = &p.track.clips[0].view;
    assert_eq!(v.enter.unwrap().len, TICKS); // untouched
    let mid = v.delta(TICKS / 4, TICKS / 2); // right at boundary between scaled enter (0.25s) and leave (0.25s)
    assert!(mid.dx.abs() < 0.01 && (mid.opacity - 1.0).abs() < 0.01);
    let d_in = v.delta(TICKS / 8, TICKS / 2); // halfway through scaled enter
    assert!((d_in.dx - 10_000.0 * 0.125).abs() < 1.0 && (d_in.opacity - 1.0).abs() < 0.01);
    let d_out = v.delta(TICKS * 3 / 8, TICKS / 2); // halfway through scaled leave
    assert!(d_out.dx.abs() < 0.01 && (d_out.opacity - 0.5).abs() < 0.01);
    assert!(p.undo());

    // Dissolve: Segment.clip_start and clip_end stay on the real clip even when start/end extend.
    assert!(p.insert_media(m, 1) && p.run(Edit::Trim { at: 1, from: 0, len: 4 * TICKS }));
    assert!(p.run(Edit::SetJoin { at: 1, join: Some(Join { kind: Kind::Dissolve, len: TICKS }) }));
    let pl = plan(&p);
    let s0 = &pl.runs[0][0];
    let s1 = pl.runs[1].iter().find(|s| s.clip != 0).unwrap();
    assert!(s0.end > s0.clip_end && s0.clip_start == 0 && s0.clip_end == to_100ns(4 * TICKS));
    assert!(s1.start < s1.clip_start && s1.clip_start == to_100ns(4 * TICKS) && s1.clip_end == to_100ns(8 * TICKS));

    // Save & reload all 22 kinds, and reject invalid animation/blur data.
    for kind in AnimKind::ENTER.into_iter().chain(AnimKind::LEAVE).chain(AnimKind::LOOP) {
        let v = View::PLAIN.with_anim(kind.group(), Some(Anim { kind, len: MIN_ANIM }));
        assert!(v.valid() && AnimKind::from_id(kind.id()) == Some(kind));
        assert!(p.run(Edit::SetViews { views: vec![(id, View { blur: 75, ..v })] }));
        let text = p.write("");
        let q = Project::read(&text).unwrap();
        assert_eq!(q.track, p.track);
    }
    let text = p.write("");
    assert!(Project::read(&text.replace("\"blur\": 75", "\"blur\": 101")).is_err());
    assert!(Project::read(&text.replace("\"blur\": 75", "\"blur\": -1")).is_err());
    assert!(!View { enter: Some(Anim { kind: AnimKind::FadeOut, len: TICKS }), ..View::PLAIN }.valid());
    assert!(!View { enter: Some(Anim { kind: AnimKind::FadeIn, len: MIN_ANIM - 1 }), ..View::PLAIN }.valid());
    assert!(!View { enter: Some(Anim { kind: AnimKind::FadeIn, len: MAX_ANIM + 1 }), ..View::PLAIN }.valid());
    assert!(!View { blur: 101, ..View::PLAIN }.valid());

    // Open a version 10 file (with keyframes, no enter/leave/loop/blur fields).
    let v10 = "{\"version\": 10, \"frame\": \"16:9\", \"media\": [{\"id\": 1, \"path\": \"a\", \"duration\": 7056000000, \"width\": 1920, \"height\": 1080, \"audio\": true}], \"clips\": [{\"id\": 2, \"media\": 1, \"from\": 0, \"length\": 2116800000, \"muted\": false, \"volume\": 100, \"speed\": 100, \"keys\": [{\"of\": \"x\", \"at\": 0, \"value\": 200000}, {\"of\": \"x\", \"at\": 1411200000, \"value\": 800000}]}], \"layers\": [], \"music\": [], \"titles\": []}";
    let q = Project::read(v10).unwrap();
    let v = &q.track.clips[0].view;
    assert!(v.keys.len() == 2 && v.enter.is_none() && v.leave.is_none() && v.loop_.is_none() && v.blur == 0);
}

/// Visual effects: stacking limit (3), no duplicates, split/undo, save/load all 12 kinds, and version 11 files.
fn fx_logic() {
    use motion::{Effect, FxKind, View};
    let mut p = Project::new();
    let m = p.add_media("a", 10 * TICKS, 1920, 1080, true);
    assert!(p.insert_media(m, 0) && p.run(Edit::Trim { at: 0, from: 0, len: 4 * TICKS }));
    let id = p.track.clips[0].id;
    let mut v = View::PLAIN;
    for kind in [FxKind::Bloom, FxKind::Vignette, FxKind::Grain] { v = v.with_effect(kind, Some(60)).unwrap(); }
    assert!(v.with_effect(FxKind::Glitch, Some(50)).is_none()); // max 3
    assert!(v.with_effect(FxKind::Bloom, Some(80)).unwrap().effect(FxKind::Bloom).unwrap().strength == 80);
    assert!(p.run(Edit::SetViews { views: vec![(id, v.clone())] }));

    // Split keeps effects on both halves; undo restores cleanly.
    let before = p.track.clone();
    assert!(p.split(2 * TICKS));
    assert_eq!(p.track.clips[0].view.effects, v.effects);
    assert_eq!(p.track.clips[1].view.effects, v.effects);
    assert!(p.undo() && p.track == before);

    // Save & reload every kind, and reject invalid files.
    for kind in FxKind::ALL {
        let v = View::PLAIN.with_effect(kind, Some(55)).unwrap();
        assert!(v.valid() && FxKind::from_id(kind.id()) == Some(kind));
        assert!(p.run(Edit::SetViews { views: vec![(id, v)] }));
        assert_eq!(Project::read(&p.write("")).unwrap().track, p.track);
    }
    let text = p.write("");
    assert!(Project::read(&text.replace("\"strength\": 55", "\"strength\": 0")).is_err());
    assert!(Project::read(&text.replace("\"strength\": 55", "\"strength\": 101")).is_err());
    assert!(!View { effects: vec![Effect { kind: FxKind::Bloom, strength: 50 }, Effect { kind: FxKind::Bloom, strength: 30 }], ..View::PLAIN }.valid());
    assert!(!View { effects: vec![Effect { kind: FxKind::Bloom, strength: 50 }, Effect { kind: FxKind::Vignette, strength: 50 }, Effect { kind: FxKind::Grain, strength: 50 }, Effect { kind: FxKind::Blur, strength: 50 }], ..View::PLAIN }.valid());

    // Version 11 file (with anim + blur, no effects) opens cleanly.
    let v11 = "{\"version\": 11, \"frame\": \"16:9\", \"media\": [{\"id\": 1, \"path\": \"a\", \"duration\": 7056000000, \"width\": 1920, \"height\": 1080, \"audio\": true}], \"clips\": [{\"id\": 2, \"media\": 1, \"from\": 0, \"length\": 2116800000, \"muted\": false, \"volume\": 100, \"speed\": 100, \"enter\": {\"kind\": \"fade_in\", \"length\": 352800000}, \"blur\": 50}], \"layers\": [], \"music\": [], \"titles\": []}";
    let q = Project::read(v11).unwrap();
    assert!(q.track.clips[0].view.effects.is_empty() && q.track.clips[0].view.blur == 50 && q.track.clips[0].view.enter.is_some());

    // All 12 transition kinds: save/load, overlap runs, SetJoins undo, and version 12 files.
    let mut pj = Project::new();
    let mj = pj.add_media("a", 10 * TICKS, 1920, 1080, true);
    for i in 0..3 { assert!(pj.insert_media(mj, i) && pj.run(Edit::Trim { at: i, from: 0, len: 2 * TICKS })); }
    for kind in Kind::ALL {
        assert!(Kind::from_id(kind.id()) == Some(kind));
        assert!(pj.run(Edit::SetJoin { at: 1, join: Some(Join { kind, len: TICKS / 2 }) }));
        let pl = plan(&pj);
        assert_eq!(!pl.runs[1].is_empty(), kind.overlaps());
        assert_eq!(Project::read(&pj.write("")).unwrap().track, pj.track);
    }
    let before = pj.track.clone();
    let all_j = Some(Join { kind: Kind::SlideLeft, len: TICKS / 2 });
    assert!(pj.run(Edit::SetJoins { joins: vec![(1, all_j), (2, all_j)] }));
    assert!(pj.track.clips[1].join == all_j && pj.track.clips[2].join == all_j);
    assert!(pj.undo() && pj.track == before);
    let v12 = pj.write("").replace("\"version\": 18", "\"version\": 12");
    assert_eq!(Project::read(&v12).unwrap().track, pj.track);
}

/// Pure-Rust beat detection on synthetic kick tracks (90, 120, 140 BPM), silence, and version 14 Sound.beats.
fn beat_detection() {
    // Silent audio produces no beats.
    let mut col = beats::Collector::new();
    let quiet = vec![0.0f32; 4800 * 2];
    for c in 0..40 { col.push(c * 4800, &quiet, 4800); }
    assert!(col.finish().is_empty());

    // Synthetic 8-second kick tracks at 90, 120 and 140 BPM: every beat detected within 20 ms.
    for bpm in [90.0f64, 120.0, 140.0] {
        let mut col = beats::Collector::new();
        let period = 60.0 / bpm;
        let total = 8 * 48_000usize;
        let mut pcm = vec![0.0f32; total * 2];
        let mut t = 0.5f64;
        let mut expected = Vec::new();
        while t < 7.5 {
            expected.push((t * TICKS as f64).round() as i64);
            let s0 = (t * 48_000.0) as usize;
            for k in 0..2400usize {
                if s0 + k >= total { break; }
                let x = k as f64 / 48_000.0;
                let env = (-x * 45.0).exp();
                let v = (env * (std::f64::consts::TAU * (90.0 * x - 30.0 * x * x)).sin() * 0.8) as f32;
                pcm[(s0 + k) * 2] += v;
                pcm[(s0 + k) * 2 + 1] += v;
            }
            t += period;
        }
        col.push(0, &pcm, total);
        let got = col.finish();
        assert!(got.len() >= expected.len() - 2, "bpm {}: got {} beats, expected ~{}", bpm, got.len(), expected.len());
        let mut worst_ms = 0.0f64;
        for &e in &expected[1..expected.len() - 1] {
            let best = got.iter().map(|&g| (g - e).abs()).min().unwrap();
            worst_ms = worst_ms.max(best as f64 * 1000.0 / TICKS as f64);
        }
        assert!(worst_ms <= 20.0, "bpm {}: worst beat error {:.1} ms", bpm, worst_ms);
    }

    // Sound.beats round-trip in version 14 and version 13 compatibility.
    let mut p = Project::new();
    let v = p.add_media("v", 10 * TICKS, 1920, 1080, true);
    let m = p.add_media("m", 10 * TICKS, 0, 0, true);
    assert!(p.insert_media(v, 0));
    let sid = p.insert_music(m, 0).unwrap();
    let s = p.track.music[p.track.sound(sid).unwrap()];
    assert!(!s.beats && !p.write("").contains("\"beats\""));
    assert!(p.run(Edit::SetSound { sound: Sound { beats: true, ..s } }));
    let text = p.write("");
    assert!(text.contains("\"beats\": true"));
    assert_eq!(Project::read(&text).unwrap().track, p.track);
    let v13 = text.replace("\"version\": 18", "\"version\": 13").replace(", \"beats\": true", "");
    assert!(!Project::read(&v13).unwrap().track.music[0].beats);
}

/// Phase 7 Part 1: styled titles (font, bold, italic, align, stroke, shadow, bg) v15 round-trip & v14 compat.
fn styled_titles() {
    let mut p = Project::new();
    let v = p.add_media("v", 10 * TICKS, 1920, 1080, true);
    assert!(p.insert_media(v, 0));
    let _id = p.insert_title("Tiếng Việt có dấu", TICKS).unwrap();
    let t = p.track.titles[0].clone();
    assert!(t.font.is_empty() && t.bold && !t.italic && t.align == 0 && t.stroke_color == STROKE_AUTO && t.stroke_width == DEFAULT_STROKE && t.shadow == 0 && t.bg_alpha == 0);
    // Default title writes none of the optional v15 style keys.
    let plain = p.write("");
    assert!(!plain.contains("\"font\"") && !plain.contains("\"shadow\"") && !plain.contains("\"bg_alpha\""));
    // Custom styled title round-trips cleanly.
    let styled = Title {
        font: String::from("Georgia"), bold: false, italic: true, align: 2,
        stroke_color: 0x00_0000, stroke_width: 55, shadow: 60, bg_color: 0x10_2030, bg_alpha: 80, ..t.clone()
    };
    assert!(p.run(Edit::SetTitle { title: styled.clone() }));
    let text = p.write("");
    assert!(text.contains("\"version\": 18") && text.contains("\"font\": \"Georgia\"") && text.contains("\"bg_alpha\": 80"));
    assert_eq!(Project::read(&text).unwrap().track, p.track);
    // Validation rejects out-of-range fields.
    assert!(!p.run(Edit::SetTitle { title: Title { align: 3, ..styled.clone() } }));
    assert!(!p.run(Edit::SetTitle { title: Title { stroke_width: 101, ..styled.clone() } }));
    assert!(!p.run(Edit::SetTitle { title: Title { shadow: 101, ..styled.clone() } }));
    assert!(!p.run(Edit::SetTitle { title: Title { bg_alpha: 101, ..styled.clone() } }));
    assert!(Project::read(&text.replace("\"bg_alpha\": 80", "\"bg_alpha\": 120")).is_err());
    // Backward compatibility: version 14 project opens with default title style.
    let v14 = plain.replace("\"version\": 18", "\"version\": 14");
    let q = Project::read(&v14).unwrap();
    assert_eq!(q.track.titles[0], t);

    // Phase 7 Part 2: text animations (Typewriter, FadeOut, Pulse) + karaoke words v16 round-trip & v15 compat.
    use motion::{Anim, AnimKind, DEFAULT_ANIM, DEFAULT_LOOP};
    let mut anim_t = styled.clone();
    anim_t.enter = Some(Anim { kind: AnimKind::Typewriter, len: DEFAULT_ANIM });
    anim_t.leave = Some(Anim { kind: AnimKind::FadeOut, len: DEFAULT_ANIM });
    anim_t.loop_ = Some(Anim { kind: AnimKind::Pulse, len: DEFAULT_LOOP });
    anim_t.highlight = Some(0xFF_D60A);
    anim_t.words = words::even_words(&anim_t.text, anim_t.len);
    assert_eq!(anim_t.words.len(), 4);
    assert!(p.run(Edit::SetTitle { title: anim_t.clone() }));
    let v16_text = p.write("");
    assert!(v16_text.contains("\"typewriter\"") && v16_text.contains("\"highlight\": 16766474") && v16_text.contains("\"words\":"));
    assert_eq!(Project::read(&v16_text).unwrap().track, p.track);
    assert!(!p.run(Edit::SetTitle { title: Title { enter: Some(Anim { kind: AnimKind::FadeOut, len: DEFAULT_ANIM }), ..anim_t.clone() } }));
    let v15 = text.replace("\"version\": 18", "\"version\": 15");
    assert_eq!(Project::read(&v15).unwrap().track.titles[0].enter, None);
    // Active word byte range matches exact occurrence even with repeated words.
    let rep = "là một là hai";
    let rw = words::even_words(rep, 4 * TICKS);
    let r0 = title::active_word_range(rep, &rw, TICKS / 2);
    let r2 = title::active_word_range(rep, &rw, TICKS * 5 / 2);
    assert_eq!(&rep[r0.0..r0.1], "là");
    assert_eq!(&rep[r2.0..r2.1], "là");
    assert!(r2.0 > r0.1);

    // Recent projects list: push, case-insensitive deduplication, cap at MAX_RECENT, round-trip JSON, remove.
    let mut rec = Vec::new();
    for i in 0..10u32 {
        recent::push(&mut rec, recent::Recent {
            path: format!("D:\\Videos\\Proj{}.flicky", i), name: format!("Proj{}", i),
            aspect: String::from(if i % 2 == 1 { "9:16" } else { "16:9" }), duration: i as i64 * TICKS, clips: i, opened: 1_700_000_000 + i as u64 * 60,
        });
    }
    assert_eq!(rec.len(), recent::MAX_RECENT);
    assert_eq!(rec[0].name, "Proj9");
    recent::push(&mut rec, recent::Recent {
        path: String::from("d:\\videos\\proj5.flicky"), name: String::from("Proj5"),
        aspect: String::from("4:5"), duration: 5 * TICKS, clips: 5, opened: 1_700_009_999,
    });
    assert_eq!(rec.len(), recent::MAX_RECENT);
    assert_eq!(rec[0].name, "Proj5");
    assert_eq!(recent::parse(&recent::format(&rec)), rec);
    recent::remove(&mut rec, "D:\\VIDEOS\\PROJ5.FLICKY");
    assert_eq!(rec.len(), recent::MAX_RECENT - 1);

    // Phase 7 Part 3: LAYERS = 4 and virtual sticker media round-trip.
    assert_eq!(LAYERS, 4);
    let mut ps = Project::new();
    let v = ps.add_media("v", 10 * TICKS, 1920, 1080, true);
    assert!(ps.insert_media(v, 0));
    let st = ps.add_picture("sticker:4", 512, 512);
    for lane in 0..LAYERS {
        let lid = ps.insert_layer(st, 0, lane).unwrap();
        assert_eq!(ps.track.layers[ps.track.layer(lid).unwrap()].lane, lane);
    }
    assert_eq!(ps.track.layers.len(), 4);
    assert_eq!(Project::read(&ps.write("")).unwrap().track, ps.track);

    // Phase 7 Part 4: SRT parser (UTF-8 BOM, CRLF, dot/comma ms, multi-line, HTML/SSA tags, malformed cues) & formatter round-trip.
    let raw_srt = "\u{FEFF}1\r\n00:00:01,250 --> 00:00:03,500\r\n<i>Xin chào</i> {\\an8}Việt Nam!\r\nDòng thứ hai\r\n\r\nBAD BLOCK\r\nnot a timestamp\r\n\r\n2\n00:01:02.50 --> 00:01:05.000\n<font color=\"#fff\">Tiếp theo</font>\n\n3\n00:00:05,000 --> 00:00:02,000\nReversed ignored\n";
    let parsed = srt::parse(raw_srt);
    assert_eq!(parsed.len(), 2);
    assert_eq!(parsed[0].text, "Xin chào Việt Nam!\nDòng thứ hai");
    assert_eq!(parsed[0].start, 1250 * (TICKS / 1000));
    assert_eq!(parsed[0].end, 3500 * (TICKS / 1000));
    assert_eq!(parsed[1].text, "Tiếp theo");
    assert_eq!(parsed[1].start, 62_500 * (TICKS / 1000));
    assert_eq!(parsed[1].end, 65_000 * (TICKS / 1000));
    let mut psrt = Project::new();
    let mv = psrt.add_media("v", 120 * TICKS, 1920, 1080, true);
    assert!(psrt.insert_media(mv, 0));
    assert_eq!(psrt.insert_captions(&parsed, false), 2);
    let exported = srt::format(&psrt.track.titles);
    let reparsed = srt::parse(&exported);
    assert_eq!(reparsed.len(), 2);
    assert_eq!(reparsed[0].text, parsed[0].text);
    assert_eq!(reparsed[1].text, parsed[1].text);
    // Tolerance <= 1 grid frame (~16.7 ms) because insert_captions snaps to 60fps grid.
    assert!((reparsed[0].start - parsed[0].start).abs() <= GRID);
    assert!((reparsed[1].end - parsed[1].end).abs() <= GRID);

    // Phase 8 Part 1: 1:1 (Square) and 4:5 (Portrait) aspect ratios, export sizes, and v17 round-trip.
    let mut pa = Project::new();
    let ma = pa.add_media("v", 10 * TICKS, 1920, 1080, true);
    assert!(pa.insert_media(ma, 0));
    for a in Aspect::ALL {
        pa.set_aspect(a);
        assert_eq!(pa.aspect(), a);
        let (w1, h1) = a.size(true);
        let (w2, h2) = a.size(false);
        assert!(w1 % 2 == 0 && h1 % 2 == 0 && w2 % 2 == 0 && h2 % 2 == 0);
        let txt = pa.write("");
        assert!(txt.contains(&format!("\"frame\": \"{}\"", a.id())));
        assert_eq!(Project::read(&txt).unwrap().aspect(), a);
    }
    assert_eq!(Aspect::Square.size(true), (1080, 1080));
    assert_eq!(Aspect::Portrait.size(true), (1080, 1350));
    assert_eq!(Aspect::Portrait.size(false), (720, 900));

    // Phase 8 Part 2: Edit::Batch atomic multi-delete/paste, undo/redo, and rollback on failure.
    let mut pb = Project::new();
    let mb = pb.add_media("v", 10 * TICKS, 1920, 1080, true);
    assert!(pb.insert_media(mb, 0) && pb.insert_media(mb, 1));
    let t1 = pb.insert_title("A", 0).unwrap();
    let t2 = pb.insert_title("B", 4 * TICKS).unwrap();
    let before = pb.track.clone();
    // Rollback when one sub-edit fails (deleting nonexistent title 9999).
    assert!(!pb.run(Edit::Batch(vec![Edit::DeleteTitle { id: t1 }, Edit::DeleteTitle { id: 9999 }])));
    assert_eq!(pb.track, before);
    // Atomic multi-delete of 2 titles + 1 clip in a single undo step.
    assert!(pb.run(Edit::Batch(vec![Edit::DeleteTitle { id: t1 }, Edit::DeleteTitle { id: t2 }, Edit::Delete { at: 1 }])));
    assert!(pb.track.titles.is_empty() && pb.track.clips.len() == 1);
    assert!(pb.undo() && pb.track == before);
    assert!(pb.redo() && pb.track.titles.is_empty() && pb.track.clips.len() == 1);

    // Phase 8 Part 3: multi-track audio (SOUNDS = 4) + fade-in (rise) round-trip & split behavior.
    assert_eq!(SOUNDS, 4);
    let mut pm = Project::new();
    let mv = pm.add_media("v", 10 * TICKS, 1920, 1080, true);
    let ma = pm.add_media("a", 10 * TICKS, 0, 0, true);
    assert!(pm.insert_media(mv, 0));
    let mut ids = Vec::new();
    for lane in 0..SOUNDS as u32 {
        let sid = pm.insert_music(ma, 0).unwrap();
        assert_eq!(pm.track.music[pm.track.sound(sid).unwrap()].lane, lane);
        ids.push(sid);
    }
    let s0 = pm.track.music[pm.track.sound(ids[0]).unwrap()];
    assert!(pm.run(Edit::SetSound { sound: Sound { rise: FADE, fade: FADE, ..s0 } }));
    let saved = pm.write("");
    assert!(saved.contains("\"rise\":") && saved.contains("\"lane\": 3"));
    assert_eq!(Project::read(&saved).unwrap().track, pm.track);
    // Split keeps rise on first half and fade on second half.
    let second = pm.split_sound(ids[0], 5 * TICKS).unwrap();
    let a = pm.track.music[pm.track.sound(ids[0]).unwrap()];
    let b = pm.track.music[pm.track.sound(second).unwrap()];
    assert!(a.rise == FADE && a.fade == 0 && b.rise == 0 && b.fade == FADE);
    assert!(pm.undo() && pm.track.music[pm.track.sound(ids[0]).unwrap()].fade == FADE);
}

/// Phase 9.2 Export Pro: Resolution matrix (12 even pairs), bitrate/audio_bitrate, estimated_bytes, and WAV header.
fn export_pro() {
    let expected = [
        (Aspect::Wide, (1280, 720), (1920, 1080), (3840, 2160)),
        (Aspect::Tall, (720, 1280), (1080, 1920), (2160, 3840)),
        (Aspect::Square, (720, 720), (1080, 1080), (2160, 2160)),
        (Aspect::Portrait, (720, 900), (1080, 1350), (2160, 2700)),
    ];
    for (aspect, sd, hd, uhd) in expected {
        assert_eq!(aspect.size_for(Resolution::Sd720), sd);
        assert_eq!(aspect.size_for(Resolution::Hd1080), hd);
        assert_eq!(aspect.size_for(Resolution::Uhd4k), uhd);
        assert_eq!(aspect.size(false), sd);
        assert_eq!(aspect.size(true), hd);
        for (w, h) in [sd, hd, uhd] {
            assert!(w % 2 == 0 && h % 2 == 0, "{:?} {}x{} must be even", aspect, w, h);
        }
    }

    let h264 = ExportOpts::DEFAULT;
    let hevc = ExportOpts { bitrate: 0, mode: ExportMode::Video(VideoCodec::Hevc) };
    let custom = ExportOpts { bitrate: 25_000_000, mode: ExportMode::Video(VideoCodec::H264) };
    let wav = ExportOpts { bitrate: 0, mode: ExportMode::AudioOnly(AudioFormat::Wav) };
    let m4a = ExportOpts { bitrate: 0, mode: ExportMode::AudioOnly(AudioFormat::M4a) };
    let mp3 = ExportOpts { bitrate: 0, mode: ExportMode::AudioOnly(AudioFormat::Mp3) };

    assert_eq!(Size { w: 1280, h: 720, fps: 30 }.effective_bitrate(h264), 6_000_000);
    assert_eq!(Size { w: 1280, h: 720, fps: 60 }.effective_bitrate(h264), 9_000_000);
    assert_eq!(Size { w: 1920, h: 1080, fps: 30 }.effective_bitrate(h264), 12_000_000);
    assert_eq!(Size { w: 1920, h: 1080, fps: 60 }.effective_bitrate(h264), 18_000_000);
    assert_eq!(Size { w: 3840, h: 2160, fps: 30 }.effective_bitrate(h264), 40_000_000);
    assert_eq!(Size { w: 3840, h: 2160, fps: 60 }.effective_bitrate(h264), 60_000_000);
    assert_eq!(Size { w: 3840, h: 2160, fps: 24 }.effective_bitrate(hevc), 35_000_000);
    assert_eq!(Size { w: 3840, h: 2160, fps: 50 }.effective_bitrate(hevc), 50_000_000);
    assert_eq!(Size { w: 2160, h: 3840, fps: 30 }.effective_bitrate(hevc), 35_000_000);
    assert_eq!(Size { w: 3840, h: 2160, fps: 30 }.effective_bitrate(custom), 25_000_000);
    assert_eq!(Size { w: 1920, h: 1080, fps: 30 }.effective_bitrate(wav), 0);
    assert_eq!(Size { w: 1920, h: 1080, fps: 30 }.effective_bitrate(m4a), 0);
    assert_eq!(Size { w: 1920, h: 1080, fps: 30 }.effective_bitrate(mp3), 0);

    let s = Size { w: 1920, h: 1080, fps: 30 };
    assert_eq!(s.audio_bitrate(h264), 192_000);
    assert_eq!(s.audio_bitrate(m4a), 192_000);
    assert_eq!(s.audio_bitrate(mp3), 192_000);
    assert_eq!(s.audio_bitrate(wav), 1_536_000);

    let ten_sec = 10 * 10_000_000i64;
    assert_eq!(s.estimated_bytes(h264, 0), 0);
    assert_eq!(s.estimated_bytes(h264, -100), 0);
    assert_eq!(s.estimated_bytes(h264, ten_sec), (12_000_000 + 192_000) * 10 / 8);
    assert_eq!(s.estimated_bytes(wav, ten_sec), 1_536_000 * 10 / 8);
    assert_eq!(s.estimated_bytes(m4a, ten_sec), 192_000 * 10 / 8);

    // 44-byte RIFF/WAVE header for 48 kHz stereo pcm_s16le
    let data_len = 48_000u32 * 4; // 1 second
    let hdr = wav_header(data_len);
    assert_eq!(&hdr[0..4], b"RIFF");
    assert_eq!(u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]), 36 + data_len);
    assert_eq!(&hdr[8..12], b"WAVE");
    assert_eq!(&hdr[12..16], b"fmt ");
    assert_eq!(u32::from_le_bytes([hdr[16], hdr[17], hdr[18], hdr[19]]), 16);
    assert_eq!(u16::from_le_bytes([hdr[20], hdr[21]]), 1);
    assert_eq!(u16::from_le_bytes([hdr[22], hdr[23]]), 2);
    assert_eq!(u32::from_le_bytes([hdr[24], hdr[25], hdr[26], hdr[27]]), 48_000);
    assert_eq!(u32::from_le_bytes([hdr[28], hdr[29], hdr[30], hdr[31]]), 192_000);
    assert_eq!(u16::from_le_bytes([hdr[32], hdr[33]]), 4);
    assert_eq!(u16::from_le_bytes([hdr[34], hdr[35]]), 16);
    assert_eq!(&hdr[36..40], b"data");
    assert_eq!(u32::from_le_bytes([hdr[40], hdr[41], hdr[42], hdr[43]]), data_len);
}

fn make_cube(size: u32, title: &str, domain_min: [f64; 3], domain_max: [f64; 3]) -> String {
    let mut s = format!("# generated test cube\nTITLE \"{}\"\nLUT_3D_SIZE {}\n", title, size);
    if domain_min != [0.0, 0.0, 0.0] || domain_max != [1.0, 1.0, 1.0] {
        s.push_str(&format!("DOMAIN_MIN {} {} {}\n", domain_min[0], domain_min[1], domain_min[2]));
        s.push_str(&format!("DOMAIN_MAX {} {} {}\n", domain_max[0], domain_max[1], domain_max[2]));
    }
    let denom = (size - 1) as f64;
    for b in 0..size {
        for g in 0..size {
            for r in 0..size {
                let rv = domain_min[0] + (r as f64 / denom) * (domain_max[0] - domain_min[0]);
                let gv = domain_min[1] + (g as f64 / denom) * (domain_max[1] - domain_min[1]);
                let bv = domain_min[2] + (b as f64 / denom) * (domain_max[2] - domain_min[2]);
                s.push_str(&format!("{:.6} {:.6} {:.6}\n", rv, gv, bv));
            }
        }
    }
    s
}

fn lut_tests() {
    // Valid sizes: 2, 17, 33 with comments, TITLE, and DOMAIN_MIN/DOMAIN_MAX.
    for size in [2u32, 17, 33] {
        let domain_min = if size == 17 { [0.0, -0.5, 0.1] } else { [0.0, 0.0, 0.0] };
        let domain_max = if size == 17 { [2.0, 0.5, 0.9] } else { [1.0, 1.0, 1.0] };
        let text = make_cube(size, &format!("Test {}", size), domain_min, domain_max);
        let parsed = lut::parse_cube(&text).expect("valid cube must parse");
        assert_eq!(parsed.size, size);
        assert_eq!(parsed.title, format!("Test {}", size));
        assert_eq!(parsed.rgba.len(), (size as usize).pow(3) * 4);
        assert_eq!(&parsed.rgba[0..4], &[0, 0, 0, 255]);
        let last = parsed.rgba.len() - 4;
        assert_eq!(&parsed.rgba[last..last + 4], &[255, 255, 255, 255]);
        // Check a mid-gradient red channel entry stays ordered.
        let r1 = parsed.rgba[4];
        assert!(r1 > 0 && (size == 2 || r1 < 255));
    }

    // Rejections: size > 65, size < 2, LUT_1D_SIZE, wrong entry count, NaN, oversized input.
    assert!(lut::parse_cube("LUT_3D_SIZE 66\n").is_err());
    assert!(lut::parse_cube("LUT_3D_SIZE 1\n").is_err());
    assert!(lut::parse_cube("LUT_1D_SIZE 4\n0 0 0\n").is_err());
    assert!(lut::parse_cube("LUT_3D_SIZE 2\n0 0 0\n1 0 0\n").is_err());
    assert!(lut::parse_cube(
        "LUT_3D_SIZE 2\nNaN 0 0\n1 0 0\n0 1 0\n1 1 0\n0 0 1\n1 0 1\n0 1 1\n1 1 1\n"
    ).is_err());
    let oversized = " ".repeat(lut::MAX_CUBE_BYTES + 1);
    assert!(lut::parse_cube(&oversized).is_err());

    // bake_curves_rgba: identity for empty Grade, length 1024.
    let g_default = lut::Grade::default();
    assert!(g_default.is_default() && g_default.is_valid());
    let id_lut = lut::bake_curves_rgba(&g_default);
    assert_eq!(id_lut.len(), 1024);
    for i in 0..256 {
        assert_eq!(&id_lut[i * 4..i * 4 + 4], &[i as u8, i as u8, i as u8, i as u8]);
    }

    // Monotone S-curve on Master channel stays monotone in 0..=255.
    let mut g_s = lut::Grade::default();
    g_s.curves[0] = vec![(0, 0), (250, 120), (750, 880), (1000, 1000)];
    assert!(g_s.is_valid() && !g_s.is_default());
    let s_lut = lut::bake_curves_rgba(&g_s);
    assert_eq!(s_lut.len(), 1024);
    assert_eq!(s_lut[3], 0);
    assert_eq!(s_lut[255 * 4 + 3], 255);
    for i in 1..256 {
        assert!(s_lut[i * 4 + 3] >= s_lut[(i - 1) * 4 + 3], "S-curve must be monotone at {}", i);
        // R/G/B untouched (identity).
        assert_eq!(s_lut[i * 4], i as u8);
        assert_eq!(s_lut[i * 4 + 1], i as u8);
        assert_eq!(s_lut[i * 4 + 2], i as u8);
    }
}

fn ramp_and_stretch_tests() {
    use ramp::{RampPoint, RampTable, SpeedRamp};

    let good = SpeedRamp {
        points: vec![
            RampPoint { u: 0, speed: 50 },
            RampPoint { u: 4000, speed: 200 },
            RampPoint { u: 7000, speed: 25 },
            RampPoint { u: 10000, speed: 400 },
        ],
        smooth: true,
    };
    assert!(good.is_valid());

    // Invalid ramps: <2 points, wrong endpoints, non-increasing u, out-of-range speed.
    assert!(!SpeedRamp { points: vec![RampPoint { u: 0, speed: 100 }], smooth: false }.is_valid());
    assert!(!SpeedRamp { points: vec![RampPoint { u: 100, speed: 100 }, RampPoint { u: 10000, speed: 100 }], smooth: false }.is_valid());
    assert!(!SpeedRamp { points: vec![RampPoint { u: 0, speed: 100 }, RampPoint { u: 9999, speed: 100 }], smooth: false }.is_valid());
    assert!(!SpeedRamp { points: vec![RampPoint { u: 0, speed: 100 }, RampPoint { u: 5000, speed: 100 }, RampPoint { u: 5000, speed: 200 }, RampPoint { u: 10000, speed: 100 }], smooth: false }.is_valid());
    assert!(!SpeedRamp { points: vec![RampPoint { u: 0, speed: 24 }, RampPoint { u: 10000, speed: 100 }], smooth: false }.is_valid());
    assert!(!SpeedRamp { points: vec![RampPoint { u: 0, speed: 100 }, RampPoint { u: 10000, speed: 401 }], smooth: false }.is_valid());

    let span = 10 * TICKS;
    let tbl = RampTable::build(&good, span);
    let out_len = tbl.timeline_len();
    assert!(out_len > 0);
    assert_eq!(tbl.file_at(0), 0);
    assert_eq!(tbl.file_at(out_len), span);
    assert_eq!(tbl.time_at(0), 0);
    assert_eq!(tbl.time_at(span), out_len);

    // Strict monotonicity and round-trip accuracy.
    let steps = 50i64;
    let mut prev_f = -1i64;
    let mut prev_t = -1i64;
    for i in 0..=steps {
        let t_out = out_len * i / steps;
        let f = tbl.file_at(t_out);
        assert!(f > prev_f, "file_at must strictly increase: {} <= {}", f, prev_f);
        prev_f = f;
        let t_back = tbl.time_at(f);
        let tol = out_len / 200 + 2;
        assert!((t_back - t_out).abs() <= tol, "round-trip drift {} vs {}", t_back, t_out);

        let t_src = span * i / steps;
        let t_mapped = tbl.time_at(t_src);
        assert!(t_mapped > prev_t, "time_at must strictly increase: {} <= {}", t_mapped, prev_t);
        prev_t = t_mapped;
        let spd = tbl.speed_at_file(t_src);
        assert!((25..=400).contains(&spd), "speed_at_file {} out of bounds", spd);
    }
    assert!((25..=400).contains(&tbl.speed_at_file(-1000)));
    assert!((25..=400).contains(&tbl.speed_at_file(span + 1000)));

    // Stretch::set_speed across the 50% threshold without seeking or clearing buffer.
    struct SineInput { pos: i64, seeks: usize }
    impl stretch::Input for SineInput {
        fn seek(&mut self, sample: i64) { self.pos = sample; self.seeks += 1; }
        fn read(&mut self, out: &mut Vec<f32>, at: usize, n: usize) {
            for i in 0..n {
                let s = ((self.pos + i as i64) as f32 * 0.05).sin() * 0.5;
                out[(at + i) * 2] = s;
                out[(at + i) * 2 + 1] = s;
            }
            self.pos += n as i64;
        }
    }
    let mut inp = SineInput { pos: 0, seeks: 0 };
    let mut st = stretch::Stretch::new();
    st.start(&mut inp, 0, 100);
    assert_eq!(inp.seeks, 1);
    let mut buf = vec![0.0f32; 2048 * 2];
    st.read(&mut inp, &mut buf, 0, 512);
    st.set_speed(40); // crosses below 50% (half: 960 -> 480)
    assert_eq!(inp.seeks, 1);
    st.read(&mut inp, &mut buf, 512, 512);
    st.set_speed(200); // crosses back above 50% (half: 480 -> 960)
    assert_eq!(inp.seeks, 1);
    st.read(&mut inp, &mut buf, 1024, 512);
    st.set_speed(5); // clamps to 25
    st.read(&mut inp, &mut buf, 1536, 512);
    assert_eq!(inp.seeks, 1);
    assert!(buf.iter().all(|v| v.is_finite()));
    let energy: f32 = buf.iter().map(|v| v * v).sum();
    assert!(energy > 1.0, "expected continuous non-silent audio after set_speed transitions");
}

fn motion_mask_tests() {
    assert_eq!(motion::PROPS, 15);
    assert_eq!(motion::PLACE, [0, 1]);
    assert_eq!(motion::POSE, [0, 1, 2, 3, 4]);
    assert_eq!(motion::COLORS, [5, 6, 7, 8]);
    assert_eq!(motion::MASK, [9, 10, 11, 12, 13, 14]);
    let defaults = View::PLAIN.values(0);
    assert_eq!(defaults[9], 5000.0);
    assert_eq!(defaults[10], 5000.0);
    assert_eq!(defaults[11], 3000.0);
    assert_eq!(defaults[12], 3000.0);
    assert_eq!(defaults[13], 0.0);
    assert_eq!(defaults[14], 10.0);

    let mut v = View::PLAIN;
    v.keys.push(Key { prop: 9, at: 0, value: 5000 * motion::PARTS, ease: Ease::STRAIGHT });
    v.keys.push(Key { prop: 14, at: TICKS, value: 50 * motion::PARTS, ease: Ease::STRAIGHT });
    assert!(v.valid());
    let vals = v.values(TICKS / 2);
    assert_eq!(vals[9], 5000.0);
    assert_eq!(vals[14], 50.0);

    // Out-of-bounds mask feather (>100) must be rejected by View::valid().
    let mut bad = View::PLAIN;
    bad.keys.push(Key { prop: 14, at: 0, value: 101 * motion::PARTS, ease: Ease::STRAIGHT });
    assert!(!bad.valid());
}

fn project_v18_tests() {
    use project::{AdjustmentLayer, BlendMode, ChromaKey, ClipPro, LutRef, Mask, MaskKind};
    use ramp::{RampPoint, SpeedRamp};

    let mut p = Project::new();
    p.media.push(project::Media {
        id: 1,
        path: String::from("C:\\video\\clip.mp4"),
        duration: 10 * TICKS,
        w: 1920,
        h: 1080,
        audio: true,
        still: false,
        missing: false,
    });
    p.track.clips.push(clip(1, 5));
    p.track.layers.push(layer(2, 1, 3, 0));

    let mut grade = lut::Grade::default();
    grade.curves[0] = vec![(0, 0), (500, 620), (1000, 1000)];
    grade.hsl[0] = [10, -20, 15];
    grade.wheels[1] = [5, 0, -5, 10];

    let pro = ClipPro {
        blend: BlendMode::SoftLight,
        mask: Some(Mask { kind: MaskKind::Circle, x: 4500, y: 5500, w: 3000, h: 2500, angle: 15, feather: 20, invert: true }),
        chroma: Some(ChromaKey { color: 0x00AA44, similarity: 40, smoothness: 12, spill: 60 }),
        lut: Some(LutRef { path: String::from("C:\\luts\\film.cube"), relative: Some(String::from("luts/film.cube")), strength: 75 }),
        grade: Some(grade.clone()),
        speed_ramp: Some(SpeedRamp {
            points: vec![RampPoint { u: 0, speed: 50 }, RampPoint { u: 5000, speed: 200 }, RampPoint { u: 10000, speed: 100 }],
            smooth: true,
        }),
    };
    p.set_clip_pro(1, pro.clone());
    p.set_clip_pro(2, ClipPro { blend: BlendMode::Multiply, ..ClipPro::default() });
    p.adjustments.push(AdjustmentLayer {
        id: 50,
        start: 0,
        len: 4 * TICKS,
        lane: 0,
        opacity: 80,
        blend: BlendMode::Overlay,
        mask: Some(Mask { kind: MaskKind::Linear, x: 5000, y: 5000, w: 3000, h: 3000, angle: 45, feather: 30, invert: false }),
        look: [10, 5, -5, 0],
        grade: Some(grade),
        lut: Some(LutRef { path: String::from("C:\\luts\\warm.cube"), relative: None, strength: 50 }),
        effects: vec![motion::Effect { kind: motion::FxKind::Vignette, strength: 40 }],
    });

    let saved = p.write("");
    assert!(saved.contains("\"version\":18") || saved.contains("\"version\": 18"));
    let loaded = Project::read(&saved).expect("v18 project must round-trip");
    assert_eq!(loaded.clip_pro(1), Some(&pro));
    assert_eq!(loaded.clip_pro(2).map(|x| x.blend), Some(BlendMode::Multiply));
    assert_eq!(loaded.adjustments, p.adjustments);

    // Verify v17 text loads cleanly with defaults.
    let mut p17 = Project::new();
    p17.media.push(project::Media {
        id: 1,
        path: String::from("C:\\video\\old.mp4"),
        duration: 5 * TICKS,
        w: 1280,
        h: 720,
        audio: true,
        still: false,
        missing: false,
    });
    p17.track.clips.push(clip(1, 5));
    let v17_text = p17
        .write("")
        .replace("\"version\":18", "\"version\":17")
        .replace("\"version\": 18", "\"version\": 17");
    let loaded17 = Project::read(&v17_text).expect("v17 project must load cleanly");
    assert!(loaded17.clip_pro(1).is_none());
    assert!(loaded17.adjustments.is_empty());

    // CompParams ABI layout check.
    assert_eq!(std::mem::size_of::<platform::CompParams>(), 232);
    assert_eq!(std::mem::align_of::<platform::CompParams>(), 8);
}

fn smart_tools_tests() {
    // Silence detection + saved ratio: 1 s silence, 1 s 100 Hz tone, 1 s silence.
    let sr = 1000u32;
    let mut pcm = vec![0.0f32; 3000];
    for i in 1000..2000 {
        pcm[i] = 0.25 * (2.0 * std::f32::consts::PI * 100.0 * i as f32 / sr as f32).sin();
    }
    let spans = silence::detect_keep_spans(&pcm, 1, sr, &silence::SilenceConfig::default());
    assert_eq!(spans.len(), 1);
    let saved = silence::saved_ratio(&spans, pcm.len());
    assert!(saved > 0.5 && saved < 0.75, "unexpected saved_ratio: {saved}");

    // Loudness measurement + duck envelope.
    let rep = loudness::measure_loudness(&pcm, 1, sr, loudness::TARGET_SOCIAL_LUFS);
    assert!(rep.lufs > -70.0 && rep.gain_lin.is_finite());
    let env = loudness::duck_envelope(&pcm, 1, sr, 50, -30.0, -12.0, 20, 100);
    assert_eq!(env.len(), 60);
    assert!(env[0] > 0.99 && env[30] < 0.5);

    // Beat markers + chapter export (markers use 100 ns units).
    let beats = [to_100ns(2 * TICKS), to_100ns(4 * TICKS), to_100ns(6 * TICKS), to_100ns(8 * TICKS)];
    let list = markers::MarkerList::from_beats(&beats, 2, markers::MARKER_COLORS[0]);
    assert_eq!(list.items().len(), 2);
    let chapters = list.export_chapters();
    assert_eq!(chapters, "00:00 Intro\n00:02 Beat 1\n00:06 Beat 2");
}

fn scopes_tests() {
    let mut img = vec![0u8; 8 * 4 * 4];
    for i in 0..(8 * 4) {
        let v = if i < 16 { 0 } else { 255 };
        img[i * 4..i * 4 + 4].copy_from_slice(&[v, v, v, 255]);
    }
    let s = scopes::analyze_rgba(&img, 8, 4);
    assert_eq!(s.samples, 32);
    assert_eq!(s.hist_y[0], 16);
    assert_eq!(s.hist_y[scopes::HIST_BINS - 1], 16);
    assert!((s.clip_high_ratio() - 0.5).abs() < 1e-6);
    assert!((s.clip_low_ratio() - 0.5).abs() < 1e-6);
    assert!(s.wave_max() > 0 && s.vector_max() > 0);
}

fn main() {
    caption_lines();
    lanes();
    looks();
    poses();
    keys();
    motion_anim();
    fx_logic();
    beat_detection();
    styled_titles();
    export_pro();
    lut_tests();
    ramp_and_stretch_tests();
    motion_mask_tests();
    project_v18_tests();
    smart_tools_tests();
    scopes_tests();
    joins();
    paths();
    times();
    finding();
    each_edit();
    each_sound_edit();
    each_title_edit();
    each_layer_edit();
    layers();
    refused();
    speeds();
    history();
    random_edits();
    files();
    println!("logic ok");
}
