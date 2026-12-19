//! Indominus Rex, Alpha: "As this creature enters, discard any number of creature cards. It enters with a flying
//! counter on it if a card discarded this way has flying. The same is true for first strike, double strike,
//! deathtouch, hexproof, haste, indestructible, lifelink, menace, reach, trample, and vigilance."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("IndominusRexAlpha.IndominusRexAlphaCountersEffect", apply)];

/// Note: parameterized `HexproofFromAbility` counters are not represented by the engine's string-keyed counter map.
const COPYABLE_KEYWORDS: &[(AbilityDef, &str)] = &[
    (AbilityDef::FlyingAbility, "flying"),
    (AbilityDef::FirstStrikeAbility, "first strike"),
    (AbilityDef::DoubleStrikeAbility, "double strike"),
    (AbilityDef::DeathtouchAbility, "deathtouch"),
    (AbilityDef::HexproofAbility, "hexproof"),
    (AbilityDef::HasteAbility, "haste"),
    (AbilityDef::IndestructibleAbility, "indestructible"),
    (AbilityDef::LifelinkAbility, "lifelink"),
    (AbilityDef::MenaceAbility, "menace"),
    (AbilityDef::ReachAbility, "reach"),
    (AbilityDef::TrampleAbility, "trample"),
    (AbilityDef::VigilanceAbility, "vigilance"),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let ctrl = cx.controller();
    let id = cx.source_id();
    let hand = game.player(ctrl).hand.clone();
    let creatures: Vec<ObjId> = hand.iter().copied().filter(|&c| game.has_type(c, CardType::Creature)).collect();
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, ctrl, &hand, &creatures, 0, usize::MAX, &rule)?;
    if chosen.is_empty() {
        return Some(());
    }
    for &c in &chosen {
        discard_card(game, ctrl, c);
    }
    game.discarded_cards();
    // Check abilities after discarding so graveyard ability-removing effects apply, matching Java.
    let mut to_add: Vec<&'static str> = Vec::new();
    for (ability, name) in COPYABLE_KEYWORDS {
        if chosen.iter().any(|&c| game.has_ability(c, ability)) && !to_add.contains(name) {
            to_add.push(name);
        }
    }
    for name in to_add {
        add_entering_counters_by(game, id, name, 1, Some(ctrl));
    }
    Some(())
}
