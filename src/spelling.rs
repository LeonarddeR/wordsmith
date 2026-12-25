//! A text box that checks spelling and tells screen readers about it.
//!
//! Mistakes are underlined, and marked in the text itself, so a screen reader announces them
//! wherever it reads, as it does in a browser. Shift+F10, the Applications key or a right-click on
//! one offers suggestions, above the usual Cut, Copy and Paste.
//!
//! Windows only. This isn't a [`TextCtrl`](wxdragon::prelude::TextCtrl): NVDA doesn't use UI
//! Automation, which is what carries the mistakes, for the ordinary edit control. So the native
//! control is used under another name, with editing left to it.
//!
//! Suggestions from the `completion` module work in it too.
//!
//! ```no_run
//! # use wxdragon::prelude::*;
//! # use wordsmith::spelling::TextBox;
//! # fn build(parent: &Panel, sizer: BoxSizer) {
//! let message = TextBox::new(parent, "Message");
//! sizer.add(&message.panel(), 1, SizerFlag::Expand | SizerFlag::All, 8);
//! message.on_text_changed(move || println!("{}", message.value()));
//! # }
//! ```

// Win32 packs coordinates and indices into message words and takes raw pointers, so these would
// only flag the calls themselves.
#![allow(
	clippy::cast_possible_truncation,
	clippy::cast_possible_wrap,
	clippy::cast_precision_loss,
	clippy::cast_sign_loss,
	reason = "Win32 FFI: packed message words, coordinates and raw pointers"
)]

pub(crate) mod checker;
pub(crate) mod menu;

pub use crate::text_box::TextBox;
use crate::text_box::control;

/// How spelling is checked, in every [`TextBox`] of the thread. See [`configure`].
#[derive(Clone, Debug)]
pub struct Settings {
	/// Whether to check at all.
	pub enabled: bool,
	/// The tag of the language to check, such as "en-GB", from [`languages`]. Empty means the
	/// user's Windows language.
	pub language: String,
	/// Whether to leave a run of characters without spaces alone, whatever is wrong in it. By
	/// default [`is_link_or_tag`].
	pub skip: fn(&str) -> bool,
}

impl Default for Settings {
	fn default() -> Self {
		Self { enabled: true, language: String::new(), skip: is_link_or_tag }
	}
}

/// Applies `settings`, checking every open box again.
pub fn configure(settings: Settings) {
	checker::configure(settings);
	control::check_all_again();
}

/// The languages Windows can check, as tag and display name, sorted by name.
#[must_use]
pub fn languages() -> Vec<(String, String)> {
	checker::languages()
}

/// Whether `token` is a link, an email address, a mention or a hashtag.
#[must_use]
pub fn is_link_or_tag(token: &str) -> bool {
	let token = token.trim_start_matches(|c: char| c.is_ascii_punctuation() && !matches!(c, '@' | '#'));
	token.starts_with(['@', '#'])
		|| token.contains("://")
		|| token.get(..4).is_some_and(|start| start.eq_ignore_ascii_case("www."))
		|| token.split_once('@').is_some_and(|(_, domain)| domain.contains('.'))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn links_and_tags_are_recognised() {
		for token in
			["https://exampel.com", "(www.exampel.com)", "me@mial.com,", "@Aryn", "(@Aryn@exampel.social)", "#wrod"]
		{
			assert!(is_link_or_tag(token), "{token}");
		}
		for token in ["wrod", "wrod.", "a@b", "(wrod)", "日本語"] {
			assert!(!is_link_or_tag(token), "{token}");
		}
	}
}
