//! Kathril, Aspect Warper: "When Kathril, Aspect Warper enters, put a flying counter on any creature you control if a
//! creature card in your graveyard has flying. Repeat this process for first strike, double strike, deathtouch,
//! hexproof, indestructible, lifelink, menace, reach, trample, and vigilance. Then put a +1/+1 counter on Kathril for
//! each counter put on a creature this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KathrilAspectWarper.KathrilAspectWarperEffect", apply)];

const KEYWORDS: &[&str] = &[
    "flying",
    "first strike",
    "double strike",
    "deathtouch",
    "hexproof",
    "indestructible",
    "lifelink",
    "menace",
    "reach",
    "trample",
    "vigilance",
];

fn keyword_of(ability: &AbilityDef) -> Option<&'static str> {
    match ability {
        AbilityDef::FlyingAbility => Some("flying"),
        AbilityDef::FirstStrikeAbility => Some("first strike"),
        AbilityDef::DoubleStrikeAbility => Some("double strike"),
        AbilityDef::DeathtouchAbility => Some("deathtouch"),
        AbilityDef::HexproofAbility | AbilityDef::HexproofFromAbility { .. } => Some("hexproof"),
        AbilityDef::IndestructibleAbility => Some("indestructible"),
        AbilityDef::LifelinkAbility => Some("lifelink"),
        AbilityDef::MenaceAbility => Some("menace"),
        AbilityDef::ReachAbility => Some("reach"),
        AbilityDef::TrampleAbility => Some("trample"),
        AbilityDef::VigilanceAbility => Some("vigilance"),
        _ => None,
    }
}

/// Checks creature cards in the controller's graveyard for the eleven keyword abilities, lets the controller place
/// each corresponding keyword counter on a creature they control, then adds that many +1/+1 counters to Kathril.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let has_creature = game
        .battlefield
        .iter()
        .any(|&o| game.obj(o).controller == you && game.has_type(o, CardType::Creature));
    if !has_creature {
        return Some(());
    }
    let mut found = [false; KEYWORDS.len()];
    for &c in &game.player(you).graveyard {
        if !game.has_type(c, CardType::Creature) {
            continue;
        }
        for ab in &game.obj(c).def.abilities {
            if let Some(kw) = keyword_of(ab) {
                if let Some(idx) = KEYWORDS.iter().position(|&k| k == kw) {
                    found[idx] = true;
                }
            }
        }
    }
    if !found.iter().any(|&b| b) {
        return Some(());
    }
    let mut counters_added = 0;
    for (idx, &kw) in KEYWORDS.iter().enumerate() {
        if !found[idx] {
            continue;
        }
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| game.obj(o).controller == you && game.has_type(o, CardType::Creature))
            .collect();
        if creatures.is_empty() {
            break;
        }
        let rule = format!("creature to give a {kw} counter");
        let picked = choose_cards(game, d, you, &creatures, &creatures, 1, 1, &rule)?;
        if let Some(&perm) = picked.first() {
            if add_counters_by(game, perm, kw, 1, Some(you)) > 0 {
                counters_added += 1;
            }
        }
    }
    if counters_added > 0 && cx.source_on_battlefield(game) {
        add_counters_by(game, cx.source_id(), "+1/+1", counters_added, Some(you));
    }
    Some(())
}
