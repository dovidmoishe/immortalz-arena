//! The studio typeface, Oxanium (SIL OFL 1.1, see `assets/fonts/SOURCES.md`), installed as
//! Bevy's default font so every text uses it from the first frame.
use bevy::prelude::*;

pub(crate) struct TypefacePlugin;

const OXANIUM: &[u8] = include_bytes!("../assets/fonts/Oxanium-Variable.ttf");

impl Plugin for TypefacePlugin {
    fn build(&self, app: &mut App) {
        if let Some(mut fonts) = app.world_mut().get_resource_mut::<Assets<Font>>() {
            let _ = fonts.insert(AssetId::default(), Font::from_bytes(OXANIUM.to_vec()));
        }
    }
}
