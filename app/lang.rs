//! The app's two languages. Both texts stand side by side where they are used, so that neither can be forgotten.

use crate::platform;
use std::sync::atomic::{AtomicBool, Ordering};

static ENGLISH: AtomicBool = AtomicBool::new(false);

pub fn tr(vietnamese: &'static str, english: &'static str) -> &'static str { if is_english() { english } else { vietnamese } }
pub fn is_english() -> bool { ENGLISH.load(Ordering::Relaxed) }
/// The file dialogs are the platform's, so it is told too.
pub fn choose(english: bool) {
    ENGLISH.store(english, Ordering::Relaxed);
    platform::set_language(!english);
}
