//! Der Vertrag: Typen, Befehle, Ereignisse, Stilwerte und Texte. Alle anderen Crates kennen nur dieses.
pub mod color;
pub mod ids;
pub mod model;
pub mod msg;
pub mod settings;
pub mod shelf;
pub mod state;
pub mod style;
pub mod text;

pub use color::{ColorMode, ColorSettings, Combo, HueSat, Oklab, PRESETS, Palette, SavedCombo, resolve_palette};
pub use ids::{Id, Kind, Uri};
pub use model::*;
pub use msg::*;
pub use settings::{CalmLight, CalmSettings, SeeThrough, Settings};
pub use shelf::{ShelfSettings, Sort};
pub use state::*;
pub use text::Lang;
