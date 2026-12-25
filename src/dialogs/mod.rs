//! Dialogs: Go-to-time, Open URL, Control Panel, Preferences, and Info/About text dialogs.

pub mod control_panel;
pub mod goto;
pub mod preferences;
pub mod text;
pub mod url;
pub mod welcome;

pub use control_panel::{ControlPanel, EQ_FREQS, EQ_PRESETS};
pub use goto::show_goto_dialog;
pub use preferences::show_preferences_dialog;
pub use text::show_text_dialog;
pub use url::show_url_dialog;
pub use welcome::show_welcome_dialog;
