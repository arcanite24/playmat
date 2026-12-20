//! Golgothian Sylex: "{1}, {T}: Each nontoken permanent from the Antiquities expansion is sacrificed by its
//! controller."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GolgothianSylex.GolgothianSylexEffect", apply)];

// Antiquities names per CR 206.3b (matching GolgothianSylex.java).
const ANTIQUITIES_NAMES: &[&str] = &[
    "Amulet of Kroog",
    "Argivian Archaeologist",
    "Argivian Blacksmith",
    "Argothian Pixies",
    "Argothian Treefolk",
    "Armageddon Clock",
    "Artifact Blast",
    "Artifact Possession",
    "Artifact Ward",
    "Ashnod's Altar",
    "Ashnod's Battle Gear",
    "Ashnod's Transmogrant",
    "Atog",
    "Battering Ram",
    "Bronze Tablet",
    "Candelabra of Tawnos",
    "Circle of Protection: Artifacts",
    "Citanul Druid",
    "Clay Statue",
    "Clockwork Avian",
    "Colossus of Sardia",
    "Coral Helm",
    "Crumble",
    "Cursed Rack",
    "Damping Field",
    "Detonate",
    "Drafna's Restoration",
    "Dragon Engine",
    "Dwarven Weaponsmith",
    "Energy Flux",
    "Feldon's Cane",
    "Gaea's Avenger",
    "Gate to Phyrexia",
    "Goblin Artisans",
    "Golgothian Sylex",
    "Grapeshot Catapult",
    "Haunting Wind",
    "Hurkyl's Recall",
    "Ivory Tower",
    "Jalum Tome",
    "Martyrs of Korlis",
    "Mightstone",
    "Millstone",
    "Mishra's Factory",
    "Mishra's War Machine",
    "Mishra's Workshop",
    "Obelisk of Undoing",
    "Onulet",
    "Orcish Mechanics",
    "Ornithopter",
    "Phyrexian Gremlins",
    "Power Artifact",
    "Powerleech",
    "Priest of Yawgmoth",
    "Primal Clay",
    "The Rack",
    "Rakalite",
    "Reconstruction",
    "Reverse Polarity",
    "Rocket Launcher",
    "Sage of Lat-Nam",
    "Shapeshifter",
    "Shatterstorm",
    "Staff of Zegon",
    "Strip Mine",
    "Su-Chi",
    "Tablet of Epityr",
    "Tawnos's Coffin",
    "Tawnos's Wand",
    "Tawnos's Weaponry",
    "Tetravus",
    "Titania's Song",
    "Transmute Artifact",
    "Triskelion",
    "Urza's Avenger",
    "Urza's Chalice",
    "Urza's Mine",
    "Urza's Miter",
    "Urza's Power Plant",
    "Urza's Tower",
    "Wall of Spears",
    "Weakstone",
    "Xenic Poltergeist",
    "Yawgmoth Demon",
    "Yotian Soldier",
];

/// Sacrifices each nontoken permanent whose name is in the Antiquities expansion list.
fn apply(game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let perms: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            let o = game.obj(p);
            !o.token && ANTIQUITIES_NAMES.contains(&o.name())
        })
        .collect();
    for p in perms {
        if game.obj(p).zone == Zone::Battlefield {
            sacrifice(game, p);
        }
    }
    Some(())
}
