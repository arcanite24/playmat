//! Vision Charm: "Choose one: Target player mills four cards; or choose a land type and a basic land type, and each
//! land of the first chosen type becomes the second chosen type until end of turn; or target artifact phases out."

use super::*;

const BASIC_LAND_TYPES: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];

const ALL_LAND_TYPES: [&str; 17] = [
    "Forest",
    "Island",
    "Mountain",
    "Plains",
    "Swamp",
    "Cave",
    "Desert",
    "Gate",
    "Lair",
    "Locus",
    "Mine",
    "Planet",
    "Power-Plant",
    "Sphere",
    "Tower",
    "Town",
    "Urza's",
];

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "VisionCharm.VisionCharmEffect",
    is_locked_land,
    Layer::SetSubTypes(set_basic_land_subtype),
)
.and_layers(&[Layer::LoseAllAbilities, Layer::Ability(basic_mana_ability)])
.on_start(choose_and_lock)];

/// Prompts for a land type and a basic land type, stores the chosen basic land type index in `cx.left`, and locks
/// the battlefield lands of the first chosen type as the effect's targets.
fn choose_and_lock(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let first_choices: Vec<String> = ALL_LAND_TYPES.iter().map(|s| (*s).to_string()).collect();
    let first_q = Query::Choice { message: "Choose a land type".into(), choices: first_choices };
    let first_type = loop {
        match ask(game, d, cx.controller, &first_q) {
            Answer::Text(t) if ALL_LAND_TYPES.contains(&t.as_str()) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };

    let second_choices: Vec<String> = BASIC_LAND_TYPES.iter().map(|s| (*s).to_string()).collect();
    let second_q = Query::Choice { message: "Choose a basic land type".into(), choices: second_choices };
    let basic_idx = loop {
        match ask(game, d, cx.controller, &second_q) {
            Answer::Text(t) => {
                if let Some(i) = BASIC_LAND_TYPES.iter().position(|s| *s == t) {
                    break i;
                }
            }
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };

    cx.set_left(game, basic_idx as i32);
    let locked: Vec<(Target, u32)> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.has_type(id, CardType::Land) && game.has_subtype(id, &first_type))
        .map(|id| (Target::Obj(id), game.obj(id).zcc))
        .collect();
    Some(locked)
}

/// Matches only the lands that were locked in when Vision Charm resolved.
fn is_locked_land(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield
        && cx.targets.iter().any(|(t, zcc)| *t == Target::Obj(id) && game.obj(id).zcc == *zcc)
}

/// Replaces all land subtypes with the chosen basic land type while retaining any non-land subtypes.
fn set_basic_land_subtype(game: &Game, cx: &StaticCx, id: ObjId) -> Option<Vec<String>> {
    let basic = BASIC_LAND_TYPES[cx.left(game, 0).clamp(0, 4) as usize];
    let mut out: Vec<String> = game
        .obj(id)
        .def
        .subtypes
        .iter()
        .filter(|s| !ALL_LAND_TYPES.contains(&s.as_str()))
        .cloned()
        .collect();
    out.push(basic.into());
    Some(out)
}

/// Grants the intrinsic mana ability of the chosen basic land type at the same timestamp as `Layer::LoseAllAbilities`.
fn basic_mana_ability(game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let ability = match cx.left(game, 0).clamp(0, 4) {
        0 => AbilityDef::WhiteManaAbility { effects: Vec::new(), cost: Vec::new() },
        1 => AbilityDef::BlueManaAbility { effects: Vec::new(), cost: Vec::new() },
        2 => AbilityDef::BlackManaAbility { effects: Vec::new(), cost: Vec::new() },
        3 => AbilityDef::RedManaAbility { effects: Vec::new(), cost: Vec::new() },
        _ => AbilityDef::GreenManaAbility { effects: Vec::new(), cost: Vec::new() },
    };
    vec![ability]
}
