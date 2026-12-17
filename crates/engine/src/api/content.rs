//! Content tables and balance numbers the UI shows: block names and sound materials, item names and
//! looks, tool uses, hand yield, miner recovery. Exposed as getters so TypeScript never mirrors engine constants.

use wasm_bindgen::prelude::*;

use crate::block::{self, BlockId, BLOCK_COUNT};
use crate::equipment;
use crate::factory::tiers;
use crate::factory::{Axis, Form};
use crate::item::{self, ItemId};
use crate::item_models;
use crate::tier_palette;
use crate::tools;
use crate::Game;

#[wasm_bindgen]
impl Game {
    pub fn block_count(&self) -> u32 {
        BLOCK_COUNT as u32
    }

    pub fn block_name(&self, id: BlockId) -> String {
        block::def(id).name.to_string()
    }

    /// Sound material a block uses (`block::sound`), i.e. which bank its dig/step/place sounds come from.
    pub fn block_sound(&self, id: BlockId) -> u8 {
        block::def(id).sound
    }

    /// The item id that represents `id` (the same number below 256, else its `WIDE_BLOCK_ITEMS` entry).
    pub fn block_item(&self, id: BlockId) -> u16 {
        ItemId::block(id).0
    }

    /// The first of a texture layer's three alternate looks, or 0 when it has none (`block::tex`).
    pub fn texture_alternates(&self, layer: u16) -> u16 {
        block::tex::alternates(layer)
    }

    /// Every texture layer's five other looks in turn (`texture_layers()` × 5 words, 0 where a layer has one look), for
    /// the terrain shader to pick one of six per block face (`block::looks`).
    pub fn texture_looks(&self) -> Vec<u16> {
        block::looks::table()
    }

    /// The build menu card of the building an item places (`factory/facts.rs`): one row a line, `kind<TAB>label<TAB>value`,
    /// with the kinds size, use, fuel, make, none and stat. "" for anything that is not a machine.
    pub fn item_facts(&self, id: u16) -> String {
        crate::factory::facts(ItemId(id)).map_or_else(String::new, |f| f.rows())
    }

    /// An item's name ("" for unknown ids).
    pub fn item_name(&self, id: u16) -> String {
        item::name(ItemId(id)).to_string()
    }

    /// Maximum stack size of `id` (1 for tools/gear/devices, 64 for most items).
    pub fn item_stack_size(&self, id: u16) -> u32 {
        item::stack_size(ItemId(id))
    }

    /// Sort kind label of `id` ("Buildings", "Tools", "Building blocks", "Ingredients", "Raw materials", "Natural blocks").
    pub fn item_kind_name(&self, id: u16) -> String {
        let k = crate::inventory::kinds::kind_of(ItemId(id)) as usize;
        crate::inventory::kinds::KINDS.get(k).copied().unwrap_or_default().to_string()
    }

    /// Fuel energy of `id` in kJ (0 if not burnable fuel).
    pub fn item_fuel_kj(&self, id: u16) -> u32 {
        crate::recipes::fuel_energy(ItemId(id)).unwrap_or(0)
    }

    /// Short description of `id` from its hand recipe, if any ("" otherwise).
    pub fn item_blurb(&self, id: u16) -> String {
        let item = ItemId(id);
        crate::recipes::RECIPES.iter().find(|r| r.output == item).map_or_else(String::new, |r| r.blurb.to_string())
    }

    /// The kinds the backpack and box sort orders by, in their order, lower case and comma-separated
    /// (`inventory/kinds.rs`).
    pub fn sort_kinds(&self) -> String {
        crate::inventory::kinds::KINDS.join(", ").to_lowercase()
    }

    /// How to draw an item's icon: texture layers top, side, bottom, then its box proportions x, y, z
    /// (1 = a full cube), then its fit (`item_models::icon_frame`): one cube unit as a share of the box side,
    /// the icon's centre right and down in cube units, and 1 if it is drawn flat as its side picture. Empty for
    /// unknown ids.
    pub fn item_icon(&self, id: u16) -> Vec<f32> {
        item::def(ItemId(id)).map_or_else(Vec::new, |d| {
            let fit = item_models::icon_frame(ItemId(id));
            vec![
                d.tex[0] as f32,
                d.tex[1] as f32,
                d.tex[2] as f32,
                d.size[0],
                d.size[1],
                d.size[2],
                fit.scale(),
                fit.centre[0],
                fit.centre[1],
                f32::from(u8::from(fit.flat)),
            ]
        })
    }

    /// Parts for a manufactured item's icon, `item_model_floats()` each: centre xyz, size xyz (the box it fills), yaw,
    /// top/side/bottom layers, then its form (0 a box; a round body along 1 y, 2 x, 3 z; 4 a leaned box) and the round
    /// body's taper (its far end's width as a share of its near end's) or the leaned box's pitch. Empty means the ordinary `item_icon` box is the model.
    pub fn item_model(&self, id: u16) -> Vec<f32> {
        let mut out = Vec::new();
        for p in item_models::parts(ItemId(id)) {
            let (form, taper) = match p.form {
                Form::Box => (0.0, 1.0),
                Form::Lean(pitch) => (4.0, pitch),
                Form::Round(Axis::Up, t) => (1.0, t),
                Form::Round(Axis::X, t) => (2.0, t),
                Form::Round(Axis::Z, t) => (3.0, t),
            };
            out.extend_from_slice(&[
                p.center[0],
                p.center[1],
                p.center[2],
                p.size[0],
                p.size[1],
                p.size[2],
                p.yaw,
                p.tex[0] as f32,
                p.tex[1] as f32,
                p.tex[2] as f32,
                form,
                taper,
            ]);
        }
        out
    }

    /// Floats per part of `item_model`.
    pub fn item_model_floats(&self) -> usize {
        12
    }

    /// A tool's uses when new, which is also its stack size (its count is the uses left); 0 for
    /// anything that isn't a tool or doesn't wear (the prospecting devices).
    pub fn tool_uses(&self, id: u16) -> u32 {
        tools::tool(ItemId(id)).filter(|t| tools::device(t.item).is_none()).map_or(0, |t| t.tier.uses)
    }

    /// The tier (0 is Mk1) of a tiered machine's or gear's item (`equipment::LADDERS`), or -1 for other items.
    pub fn item_tier(&self, item: u16) -> i32 {
        let item = ItemId(item);
        tiers::placed_by(item).map(|(_, t)| t).or_else(|| equipment::ladder_tier(item)).map_or(-1, i32::from)
    }

    /// The colour of a tiered item as 0xRRGGBB (0 for other items): the colour of the kit that makes its tier, red,
    /// green, blue, violet or gold (a pumpjack's Mk2 is gold: `Family::colour`), in the chosen palette.
    pub fn item_tier_colour(&self, item: u16) -> u32 {
        let item = ItemId(item);
        let machine = tiers::placed_by(item).map(|(block, tier)| tiers::family(block).map_or(tier, |f| f.colour(tier)));
        machine.or_else(|| equipment::ladder_tier(item)).map_or(0, |c| self.tier_colour(c))
    }

    /// Every tier ladder (machine families, then gear), each as its length and then its items Mk1 first: the pairs the
    /// icon check (`web/src/ui/icon-check.ts`) compares.
    pub fn tier_ladders(&self) -> Vec<u16> {
        let machines = tiers::FAMILIES.iter().map(|f| f.items);
        let mut out = Vec::new();
        for ladder in machines.chain(equipment::LADDERS) {
            out.push(ladder.len() as u16);
            out.extend(ladder.iter().map(|i| i.0));
        }
        out
    }

    /// Whether `item` works from the left hand (`G`: `left_hand.rs`), for the dashed corner on its icon.
    pub fn item_left_hand(&self, item: u16) -> bool {
        crate::left_hand::left_use_of(ItemId(item)) != crate::left_hand::LEFT_NONE
    }

    /// Chooses the tier-colour palette (`tier_palette.rs`: 0 standard, 1 colour-blind). Presentation only, not saved.
    pub fn set_tier_palette(&mut self, palette: u8) {
        self.tier_palette = palette;
    }

    /// The five tier colours (0xRRGGBB, Mk1 first) of a palette, for the host to recolour the baked layers.
    pub fn tier_palette_colours(&self, palette: u8) -> Vec<u32> {
        tier_palette::colours(palette).to_vec()
    }

    /// The five colours the tier layers are painted in (`tier_palette::PAINTED`): what the host recolours from.
    pub fn tier_painted_colours(&self) -> Vec<u32> {
        tier_palette::PAINTED.to_vec()
    }

    /// Whether item icons show the Mk number on their tier chip: with the colour-blind palette only (the standard one
    /// assumes normal colour sight).
    pub fn tier_numbers_shown(&self) -> bool {
        self.tier_palette == tier_palette::COLOUR_BLIND
    }

    /// The texture layers that wear a tier colour, three numbers each: the layer, the tier (0 is Mk1) and what it is
    /// (0 a stripe, 1 a stud's paint, 2 a kit's case): the layers the host recolours for a palette.
    pub fn tier_layers(&self) -> Vec<u16> {
        tier_palette::layers()
    }
}
