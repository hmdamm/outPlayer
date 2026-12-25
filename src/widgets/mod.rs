//! Custom Cairo-drawn chrome widgets matching the original player skin.

pub mod badges;
pub mod bubble;
pub mod control_bar;
pub mod icon_button;
pub mod logo;
pub mod modern_hud;
pub mod osd;
pub mod seek_bar;
pub mod time_label;
pub mod title_bar;
pub mod volume_bar;

pub use badges::InfoBadges;
pub use bubble::SeekBubble;
pub use control_bar::ControlBar;
pub use icon_button::IconButton;
pub use logo::Logo;
pub use modern_hud::{ModernBottomDeck, ModernTopBar, ModernVignette};
pub use osd::Osd;
pub use seek_bar::SeekBar;
pub use time_label::TimeLabel;
pub use title_bar::{MenuButton, TitleBar};
pub use volume_bar::VolumeBar;
