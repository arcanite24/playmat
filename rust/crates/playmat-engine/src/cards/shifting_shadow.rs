//! Shifting Shadow: "Enchanted creature has haste and 'At the beginning of your upkeep, destroy this creature.
//! Reveal cards from the top of your library until you reveal a creature card. Put that card onto the battlefield and
//! attach Shifting Shadow to it, then put all other cards revealed this way on the bottom of your library in a random
//! order.'"

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::continuous("ShiftingShadow.ShiftingShadowGainEffect", attached_creature, Layer::Ability(granted))
        .abilities(&[
            "new HasteAbility()",
            "new BeginningOfUpkeepTriggeredAbility(new ShiftingShadowEffect())",
        ]),
    Handler::effect("ShiftingShadow.ShiftingShadowEffect", apply),
];

fn attached_creature(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield && game.attached(cx.source) == Some(id)
}

fn granted(game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let aura_name = game.obj(cx.source).name();
    let rule = format!(
        "At the beginning of your upkeep, destroy this creature. Reveal cards from the top of your library until you reveal a creature card. Put that card onto the battlefield and attach {aura_name} to it, then put all other cards revealed this way on the bottom of your library in a random order."
    );
    cx.abilities
        .iter()
        .cloned()
        .map(|mut a| {
            if let AbilityDef::TriggeredAbility { rule: r, .. } = &mut a {
                *r = rule.clone();
            }
            a
        })
        .collect()
}

/// Destroys the creature, reveals from top until a creature card, puts it onto the battlefield, attaches Shifting
/// Shadow to it, and puts the rest on the bottom in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (creature, creature_zcc) = cx.source;
    let aura = game
        .battlefield
        .iter()
        .copied()
        .find(|&a| game.obj(a).attached_to == Some((creature, creature_zcc)) && game.obj(a).name() == "Shifting Shadow")
        .map(|a| (a, game.obj(a).zcc));

    if game.obj(creature).zone == Zone::Battlefield && game.obj(creature).zcc == creature_zcc {
        destroy(game, creature);
    }

    let mut revealed: Vec<ObjId> = Vec::new();
    let mut found: Option<ObjId> = None;
    for &c in game.player(you).library.iter() {
        revealed.push(c);
        if game.obj(c).is(CardType::Creature) {
            found = Some(c);
            break;
        }
    }

    if !revealed.is_empty() {
        let zcc = game.obj(creature).zcc;
        let shown = revealed.iter().map(|&c| (c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed { source: creature, zcc, paren: false, cards: shown });
    }

    if let Some(c) = found {
        if !put_cards(game, d, you, &[c], crate::card::PutCards::Battlefield) {
            return None;
        }
        if let Some((aura_id, aura_zcc)) = aura {
            if game.obj(aura_id).zone == Zone::Battlefield
                && game.obj(aura_id).zcc == aura_zcc
                && game.obj(c).zone == Zone::Battlefield
            {
                let tz = game.obj(c).zcc;
                game.attach_to(aura_id, c, tz);
            }
        }
    }

    let rest: Vec<ObjId> = revealed
        .into_iter()
        .filter(|&c| Some(c) != found && game.obj(c).zone == Zone::Library)
        .collect();
    if !rest.is_empty() && !put_on_library(game, d, you, &rest, false, false) {
        return None;
    }
    Some(())
}
