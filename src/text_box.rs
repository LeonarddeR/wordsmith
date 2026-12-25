//! A text box that decides for itself what screen readers read, through UI Automation.
//!
//! With the `code-points` feature, it can stop at every code point. Windows moves over a letter and
//! the marks on it in one step, so in scripts such as Hebrew and Arabic there's no way to hear which
//! vowel points a word has, or to correct one. With [`TextBox::set_code_point_navigation`], the
//! arrow keys stop at each mark, Shift selects and Delete removes it by itself, and screen readers
//! read it.
//!
//! With the `spelling` feature, it marks mistakes. See the `spelling` module.
//!
//! Windows only. This isn't a [`TextCtrl`]: NVDA doesn't use UI
//! Automation for the ordinary edit control. So the native control is used under another name, with
//! editing left to it.
//!
//! ```no_run
//! # #[cfg(feature = "code-points")] {
//! # use wxdragon::prelude::*;
//! # use wordsmith::text_box::TextBox;
//! # fn build(parent: &Panel, sizer: BoxSizer) {
//! let word = TextBox::single_line(parent, "Word");
//! word.set_code_point_navigation(true);
//! sizer.add(&word.panel(), 0, SizerFlag::Expand | SizerFlag::All, 8);
//! # }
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

pub(crate) mod control;
pub(crate) mod text;

use std::ops::Range;

use wxdragon::prelude::*;

#[cfg(feature = "completion")]
use crate::completion::Field;
use crate::text_pos;

/// A text box, which checks spelling if the `spelling` feature is on. Copies refer to the same box,
/// and once it has been destroyed they do nothing.
#[derive(Clone, Copy)]
pub struct TextBox {
	panel: Option<Panel>,
	control: control::Control,
}

impl TextBox {
	/// Creates an empty box for any number of lines. Screen readers call it `label`.
	///
	/// # Panics
	///
	/// If Windows can't create the control.
	#[must_use]
	pub fn new(parent: &dyn WxWidget, label: &str) -> Self {
		Self::create(parent, label, true)
	}

	/// Creates an empty box for one line, as high as an ordinary one. Screen readers call it `label`.
	///
	/// # Panics
	///
	/// If Windows can't create the control.
	#[must_use]
	pub fn single_line(parent: &dyn WxWidget, label: &str) -> Self {
		let text_box = Self::create(parent, label, false);
		// Only wxWidgets knows how high that is, so it's asked by way of a real one.
		let ordinary = TextCtrl::builder(&text_box.panel()).build();
		text_box.panel().set_min_size(Size::new(-1, ordinary.get_best_size().height));
		ordinary.destroy();
		text_box
	}

	/// Creates an empty box as the text field of `combo`, which must have the style
	/// [`ComboBoxStyle::ReadOnly`], so that it has none of its own. Screen readers call it what they
	/// call the combo box.
	///
	/// The list stays that of the combo box, and works as usual. Choosing an item makes it the text,
	/// and any other change to the text leaves no item chosen.
	///
	/// # Panics
	///
	/// If Windows can't create the control.
	#[must_use]
	pub fn in_combo_box(combo: &ComboBox) -> Self {
		Self { panel: None, control: control::Control::in_combo_box(combo.get_handle()) }
	}

	fn create(parent: &dyn WxWidget, label: &str, multiline: bool) -> Self {
		let panel = Panel::builder(parent).build();
		Self { panel: Some(panel), control: control::Control::new(panel.get_handle(), label, multiline) }
	}

	/// Sets whether the caret stops at every code point, such as each vowel point in Hebrew, and
	/// screen readers read them one by one. It doesn't at first.
	#[cfg(feature = "code-points")]
	pub fn set_code_point_navigation(&self, enabled: bool) {
		self.control.set_code_point_navigation(enabled);
	}

	/// What to add to a sizer. The box fills it, and showing, enabling or focusing it does the same
	/// to the box.
	///
	/// # Panics
	///
	/// If the box is in a combo box, which is then what to add.
	#[must_use]
	pub const fn panel(&self) -> Panel {
		self.panel.expect("a text box in a combo box has no panel")
	}

	/// The text, with "\n" between lines.
	#[must_use]
	pub fn value(&self) -> String {
		String::from_utf16_lossy(&self.control.text()).replace("\r\n", "\n")
	}

	/// Replaces all the text, and puts the caret at its start.
	pub fn set_value(&self, value: &str) {
		self.control.set_text(&to_native_lines(value));
	}

	/// Like [`Self::set_value`], but without calling what [`Self::on_text_changed`] set.
	pub fn change_value(&self, value: &str) {
		self.control.quietly(|| self.set_value(value));
	}

	/// Moves the caret after the last character.
	pub fn set_caret_to_end(&self) {
		self.control.set_caret(self.control.text().len());
	}

	/// Where the caret is, as a char index into [`Self::value`].
	#[must_use]
	pub fn caret(&self) -> usize {
		text_pos::to_char(&self.value(), self.control.caret() as i64)
	}

	/// Replaces a range of char indices into [`Self::value`], leaving the caret after what's put
	/// there. It can be undone.
	pub fn replace(&self, range: Range<usize>, with: &str) {
		let text = self.value();
		let at = |index| text_pos::to_native(&text, index) as usize;
		self.control.replace(at(range.start), at(range.end), &to_native_lines(with));
	}

	/// Moves the keyboard focus here.
	pub fn set_focus(&self) {
		self.control.set_focus();
	}

	/// Whether the keyboard focus is here.
	#[must_use]
	pub fn has_focus(&self) -> bool {
		self.control.has_focus()
	}

	/// Calls `changed` whenever the text changes, whoever changed it. Replaces any earlier one.
	pub fn on_text_changed(&self, changed: impl Fn() + 'static) {
		self.control.on_text_changed(changed);
	}

	/// Calls `typed` with each character that is typed here, and enters the text it returns instead,
	/// if any. Undoing takes that text away again. Replaces any earlier one.
	///
	/// Characters outside the basic plane, such as emoji, are entered as they are.
	pub fn on_char(&self, typed: impl Fn(char) -> Option<String> + 'static) {
		self.control.on_char(typed);
	}

	/// Calls `enter` when Enter is pressed here without modifiers. If it returns true, the key does
	/// nothing else. Replaces any earlier one.
	///
	/// Once this is set, Enter no longer presses the default button from a box for one line.
	pub fn on_enter(&self, enter: impl Fn() -> bool + 'static) {
		self.control.on_enter(enter);
	}
}

/// Ends lines the way the native control wants.
fn to_native_lines(text: &str) -> String {
	text.replace("\r\n", "\n").replace('\n', "\r\n")
}

#[cfg(feature = "completion")]
impl Field for TextBox {
	fn text(&self) -> String {
		self.value()
	}

	fn caret(&self) -> usize {
		Self::caret(self)
	}

	fn replace(&self, range: Range<usize>, with: &str) {
		Self::replace(self, range, with);
	}

	fn has_focus(&self) -> bool {
		Self::has_focus(self)
	}

	fn set_focus(&self) {
		Self::set_focus(self);
	}
}
