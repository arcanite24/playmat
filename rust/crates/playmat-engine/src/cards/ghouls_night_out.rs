//! Ghouls' Night Out: "For each player, choose a creature card in that player's graveyard. Put those cards onto the
//! battlefield under your control. They're black Zombies in addition to their other colors and types and they gain
//! decayed."

use super::*;
use crate::state::Grant;

pub const HANDLERS: &[Handler] = &[Handler::effect("GhoulsNightOut.GhoulsNightOutEffect", apply)];

/// Chooses a creature card in each player's graveyard, puts them onto the battlefield under your control, makes them
/// black Zombies in addition to their other colors and types, and grants them decayed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut chosen_all: Vec<ObjId> = Vec::new();
    for k in 0..game.seats() {
        let p = (you + k) % game.seats();
        if game.player(p).lost {
            continue;
        }
        let gy = game.player(p).graveyard.clone();
        let creatures: Vec<ObjId> = gy.iter().copied().filter(|&c| game.has_type(c, CardType::Creature)).collect();
        if creatures.is_empty() {
            continue;
        }
        let rule = format!("creature card in {}'s graveyard", crate::log::player(p));
        let chosen = choose_cards(game, d, you, &gy, &creatures, 1, 1, &rule)?;
        if let Some(&card) = chosen.first() {
            chosen_all.push(card);
        }
    }
    if chosen_all.is_empty() {
        return Some(());
    }
    if !put_cards(game, d, you, &chosen_all, crate::card::PutCards::Battlefield) {
        return None;
    }
    for card in chosen_all {
        if game.obj(card).zone != Zone::Battlefield {
            continue;
        }
        let zcc = game.obj(card).zcc;
        game.color_overrides.push((card, zcc, vec![Color::B], true, false));
        game.subtypes_while_there.push((card, zcc, "Zombie".into()));
        Arc::make_mut(&mut game.grants).push(Grant {
            target: card,
            zcc,
            ability: AbilityDef::DecayedAbility,
            until_end_of_turn: false,
            until_turn_of: None,
        });
    }
    Some(())
}
