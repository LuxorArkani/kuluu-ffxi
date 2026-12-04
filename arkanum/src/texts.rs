//! The texts of the game files, for each window of the kit. Tier: client-only.

use std::sync::Arc;

use bevy::prelude::*;
use ffxi_dat::item_dat::ItemTable;
use ffxi_dat::menu_text::{Entry, Log, MenuTexts};
use kuluu_render::hud::item_dat_root::{ItemDatRoot, ItemIconCache};
use kuluu_render::hud::item_ui::item_text;
use kuluu_snapshot::SceneSnapshot;

#[derive(Resource, Default)]
pub struct Texts {
    items: Option<Arc<ItemTable>>,
    /// The quests, the missions and the key items.
    logs: Option<MenuTexts>,
}

impl Texts {
    /// The name of an item and the lines about it.
    pub fn item(&self, item_no: u16, snap: &SceneSnapshot) -> (String, Vec<String>) {
        item_text(item_no, None, snap, self.items.as_deref())
    }

    /// A character can wear the item.
    pub fn is_worn(&self, item_no: u16) -> bool {
        self.items
            .as_deref()
            .and_then(|items| items.lookup(item_no))
            .is_some_and(|item| item.slot_mask != 0)
    }

    pub fn entry(&self, log: Log, id: u16) -> Option<&Entry> {
        self.logs.as_ref()?.get(log, id)
    }
}

/// The name of an item. An item with no name has its number.
pub fn item_name(item_no: u16) -> String {
    ffxi_vocab::item_names::lookup(item_no)
        .map_or_else(|| format!("Item {item_no}"), str::to_string)
}

/// Opens the files one time.
pub fn open_texts_system(
    dat_root: Res<ItemDatRoot>,
    mut cache: ResMut<ItemIconCache>,
    mut texts: ResMut<Texts>,
) {
    if texts.items.is_none() && !cache.unavailable() {
        texts.items = cache.table(&dat_root);
    }
    if texts.logs.is_none() {
        texts.logs = dat_root.0.as_deref().map(MenuTexts::open);
    }
}
