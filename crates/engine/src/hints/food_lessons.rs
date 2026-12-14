//! Contextual food & farming lessons (`FOOD-LESSONS`): teaches one working food line at a time strictly when its
//! inputs are available. Never replaces broken-belt or opening miner prompts, never forms a mandatory unlock chain,
//! respects out-of-order completion, supports skipping with guide recovery, and never recommends processing founders.

use crate::block::{DAIRY, FARM_DEPOT, FISHING_PLATFORM, FISH_HOUSE, STOVE};
use crate::farm::{FieldKind, FieldStatus};
use crate::item::{
    BRAN, CATTLE_PAIR, CHICKEN_PAIR, MANURE, MILK, OILY_FISH, PACKED_MEAL, PIG_PAIR, POTATO, SHEEP_PAIR, STRAW, WHEY,
    WHITE_FISH,
};
use crate::opening::Progress;
use crate::research::Unlock;
use crate::rest::shelter::check_shelter_loaded;
use crate::settlements::HARBOUR;
use crate::sim::{PlayerId, Sim};
use crate::stock::Species;

/// Contextual food lesson identifiers in priority order (`0..FOOD_LESSON_COUNT`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum FoodLessonId {
    PickPotatoes = 0,
    CookPotato = 1,
    InspectGrowth = 2,
    PatchRoof = 3,
    FarmDepotReserve = 4,
    HarbourPotatoes = 5,
    CookCatch = 6,
    ClosePasture = 7,
    DairyOrManure = 8,
    SecondarySpecies = 9,
    SurplusAdult = 10,
}

pub const FOOD_LESSON_COUNT: usize = 11;

impl FoodLessonId {
    pub const fn from_u8(v: u8) -> Option<FoodLessonId> {
        match v {
            0 => Some(Self::PickPotatoes),
            1 => Some(Self::CookPotato),
            2 => Some(Self::InspectGrowth),
            3 => Some(Self::PatchRoof),
            4 => Some(Self::FarmDepotReserve),
            5 => Some(Self::HarbourPotatoes),
            6 => Some(Self::CookCatch),
            7 => Some(Self::ClosePasture),
            8 => Some(Self::DairyOrManure),
            9 => Some(Self::SecondarySpecies),
            10 => Some(Self::SurplusAdult),
            _ => None,
        }
    }

    /// Guide-recoverable instruction text for this lesson (shown both live and when reviewed in the guide).
    pub const fn guide_text(self) -> &'static str {
        match self {
            Self::PickPotatoes => {
                "Pick the ripe potatoes: [Right-click] the ripe potato bed beside the hut. The sprout marks your last \
                 seed so bulk cooking keeps it safe for replanting."
            }
            Self::CookPotato => {
                "Cook one potato: put a *potato* into the *Camp Stove* (fuel is waiting). One potato cooks into *two \
                 packed meals*: put them in the *meal slot* next to your hotbar, or replant the spare seed."
            }
            Self::InspectGrowth => {
                "Inspect growth: aim at your newly sown crop to check its *growth estimate* and moisture, then return \
                 to factory work while it grows."
            }
            Self::PatchRoof => {
                "Patch the roof: fill the open roof gap above the hut's *bunk* with planks ([Shift]+[R] shapes \
                 blocks into slopes, or [V] copies a slope) to shelter it, unlock *Set home*, rest through the night, \
                 and refill your meal slot from the hut's box."
            }
            Self::FarmDepotReserve => {
                "Inspect Farm Depot reserve: your *Farm Depot* holds back enough *seed* to replant its field and sends \
                 only the surplus out on the front belt."
            }
            Self::HarbourPotatoes => {
                "Deliver four potatoes: bring *potatoes* (or any food) to the *Harbour* depot to cut its upkeep bill \
                 and carry fractional *credit* into the next minute."
            }
            Self::CookCatch => {
                "Cook the catch: cook your *fish* on the *Camp Stove*. Your first catch also reveals *Fishing Grounds* \
                 so you can build a *Fishing Platform* and *Fish House*."
            }
            Self::ClosePasture => {
                "Close a pasture: enclose grass with *Wood Fence* and place a *Pasture Gate*, then add your *breeding \
                 pair*. A healthy starter cow gives *milk* within about two minutes."
            }
            Self::DairyOrManure => {
                "Use milk and manure: belt *milk* into a *Dairy* for cheese, butter and whey (feed), or return *manure* \
                 to your fields to keep soil fertility high."
            }
            Self::SecondarySpecies => {
                "Add another herd: *bran* feeds chickens for eggs, *wool* demand pays off with sheep, and spare feed \
                 grows pigs for extra stock."
            }
            Self::SurplusAdult => {
                "Surplus adult ready: keep extra animals, crate and move them to a new paddock, or send surplus (never \
                 founders) to an *Abattoir* — route meat and fat forward and *bone meal* back to soil."
            }
        }
    }
}

/// Evaluates the highest-priority actionable food lesson for `player`, skipping any bit set in `dismissed_mask`.
/// Returns `None` while the opening belt/miner lesson is still active, or when no optional branch has its inputs ready.
pub fn next_food_lesson(sim: &Sim, player: PlayerId, dismissed_mask: u32) -> Option<(FoodLessonId, &'static str)> {
    // Never interrupt or replace the opening broken-belt / coal-miner lesson.
    if sim.opening.is_some_and(|o| o.progress != Progress::Over) {
        return None;
    }
    let core = sim.player(player)?;
    let inv = &core.inventory;
    let f = &sim.factory;
    let s = &sim.settlements;
    let hut = sim.opening.and_then(|o| o.hut);

    let active = |id: FoodLessonId| (dismissed_mask & (1u32 << (id as u8))) == 0;
    let roof_open = active(FoodLessonId::PatchRoof)
        && core.hunger.home.is_none()
        && hut.is_some_and(|h| {
            let st = check_shelter_loaded(sim, h.bunk);
            !st.sheltered && !st.has_roof
        });

    // At night, prioritize sheltering the hut bunk so the player learns to patch the roof and rest through the dark.
    if roof_open && crate::daytime::is_dark(sim.tick) {
        return Some((FoodLessonId::PatchRoof, FoodLessonId::PatchRoof.guide_text()));
    }

    // 1. Miners running -> pick ripe starter potatoes (only if ripe potatoes stand and player hasn't harvested yet).
    if active(FoodLessonId::PickPotatoes)
        && !sim.codex.has(POTATO)
        && hut.is_some_and(|h| sim.farms.field_at(h.garden).is_some_and(|fld| fld.status == FieldStatus::Ripe))
    {
        return Some((FoodLessonId::PickPotatoes, FoodLessonId::PickPotatoes.guide_text()));
    }

    // 2. First harvest -> cook one potato (needs potato held + stove placed or craftable; done once stove cooked or >=3 meals).
    let has_stove = f.processors_of(STOVE) > 0 || f.research.has(Unlock::Recipe(crate::item::STOVE_ITEM));
    let cooked_once = f.processors().iter().any(|p| p.spec.block == STOVE && p.shown.is_some())
        || inv.count(PACKED_MEAL) >= 3
        || core.hunger.reserve.count >= 3;
    if active(FoodLessonId::CookPotato) && has_stove && !cooked_once && inv.count(POTATO) > 0 {
        return Some((FoodLessonId::CookPotato, FoodLessonId::CookPotato.guide_text()));
    }

    // 3. First sowing -> inspect growth estimate (needs an actively growing hand-sown field).
    if active(FoodLessonId::InspectGrowth)
        && sim
            .farms
            .fields
            .iter()
            .any(|fld| fld.kind == FieldKind::Hand && matches!(fld.status, FieldStatus::Growing | FieldStatus::Waiting))
    {
        return Some((FoodLessonId::InspectGrowth, FoodLessonId::InspectGrowth.guide_text()));
    }

    // 4. Bunk in view -> patch the roof (needs an unsheltered hut bunk with open roof and no home set yet).
    if roof_open {
        return Some((FoodLessonId::PatchRoof, FoodLessonId::PatchRoof.guide_text()));
    }

    // 5. First harvest at scale -> inspect Farm Depot reserve (needs a built Farm Depot).
    if active(FoodLessonId::FarmDepotReserve) && f.processors_of(FARM_DEPOT) > 0 {
        return Some((FoodLessonId::FarmDepotReserve, FoodLessonId::FarmDepotReserve.guide_text()));
    }

    // 6. Harbour camp -> deliver four potatoes (needs an awake built harbour camp + potatoes available + not yet fed).
    let awake_harbour = s.towns.iter().any(|t| !t.dormant && t.kind == HARBOUR && t.built >= 1);
    if active(FoodLessonId::HarbourPotatoes)
        && awake_harbour
        && !sim.codex.fed
        && (inv.count(POTATO) >= 4 || f.has_item(POTATO))
    {
        return Some((FoodLessonId::HarbourPotatoes, FoodLessonId::HarbourPotatoes.guide_text()));
    }

    // 7. First rod catch -> cook the catch & reveal Fishing Grounds.
    let has_fish = sim.codex.has(WHITE_FISH) || sim.codex.has(OILY_FISH);
    if active(FoodLessonId::CookCatch)
        && has_fish
        && f.processors_of(FISHING_PLATFORM) == 0
        && f.processors_of(FISH_HOUSE) == 0
    {
        return Some((FoodLessonId::CookCatch, FoodLessonId::CookCatch.guide_text()));
    }

    // 8. Grass + breeding pair -> close pasture and place gate (needs a breeding pair held or in factory, no stocked pen yet).
    let has_pair =
        [CATTLE_PAIR, SHEEP_PAIR, PIG_PAIR, CHICKEN_PAIR].iter().any(|&it| inv.count(it) > 0 || f.has_item(it));
    let any_herd = sim.stock.pens.iter().any(|p| !p.animals.is_empty());
    if active(FoodLessonId::ClosePasture) && has_pair && !any_herd {
        return Some((FoodLessonId::ClosePasture, FoodLessonId::ClosePasture.guide_text()));
    }

    // 9. Milk or manure backs up -> connect Dairy or return manure to fields.
    let milk_or_manure = inv.count(MILK) >= 4 || inv.count(MANURE) >= 4 || f.has_item(MILK) || f.has_item(MANURE);
    if active(FoodLessonId::DairyOrManure) && milk_or_manure && f.processors_of(DAIRY) == 0 {
        return Some((FoodLessonId::DairyOrManure, FoodLessonId::DairyOrManure.guide_text()));
    }

    // 10. Bran, wool demand, or spare feed -> offer chickens, sheep, or pigs respectively (only when harbour is ready).
    if active(FoodLessonId::SecondarySpecies) && awake_harbour {
        let keeps = |sp: Species| sim.stock.pens.iter().any(|p| p.species == Some(sp) && !p.animals.is_empty());
        if (inv.count(BRAN) > 0 || f.has_item(BRAN)) && !keeps(Species::Chicken) {
            return Some((
                FoodLessonId::SecondarySpecies,
                "Use bran for chickens: your Mill's *bran* feeds *chickens* for steady *eggs* — order a starter pair \
                 from the Harbour.",
            ));
        }
        if s.towns.iter().any(|t| !t.dormant && t.built >= 1) && !keeps(Species::Sheep) && keeps(Species::Cattle) {
            return Some((
                FoodLessonId::SecondarySpecies,
                "Add sheep for wool: towns pay a wool discount on top of food — graze *sheep* in a fenced pasture.",
            ));
        }
        if (inv.count(WHEY) > 0 || f.has_item(WHEY) || inv.count(STRAW) >= 10) && !keeps(Species::Pig) {
            return Some((
                FoodLessonId::SecondarySpecies,
                "Turn spare feed into pigs: *whey*, bran and spare crops feed *pigs* for extra livestock.",
            ));
        }
    }

    // 11. Surplus adult available -> keep, relocate, or send surplus to Abattoir (NEVER triggers on founders).
    if active(FoodLessonId::SurplusAdult) && sim.stock.pens.iter().any(|p| p.has_surplus_adults()) {
        return Some((FoodLessonId::SurplusAdult, FoodLessonId::SurplusAdult.guide_text()));
    }

    None
}
