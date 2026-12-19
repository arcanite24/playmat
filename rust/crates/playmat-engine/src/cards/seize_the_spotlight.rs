//! Seize the Spotlight: "Each opponent chooses fame or fortune. For each player who chose fame, gain control of a
//! creature that player controls until end of turn. Untap those creatures and they gain haste until end of turn. For
//! each player who chose fortune, you draw a card and create a Treasure token."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("SeizeTheSpotlight.SeizeTheSpotlightEffect", apply).tokens(&["TreasureToken"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut fame = Vec::new();
    let mut fortune = 0usize;
    for opp in game.opponents_of(you) {
        let chose_fame =
            choose_use(game, d, opp, "Choose fame (give a creature) or fortune (give a card and a treasure)")?;
        if log::kept(game) {
            let choice = if chose_fame { "fame" } else { "fortune" };
            log::inform(game, format!("{} chooses {}", log::player(opp), choice));
        }
        if chose_fame {
            fame.push(opp);
        } else {
            fortune += 1;
        }
    }
    let mut chosen_permanents = Vec::new();
    for opp in fame {
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| game.obj(id).controller == opp && game.has_type(id, CardType::Creature))
            .collect();
        if creatures.is_empty() {
            continue;
        }
        let chosen = choose_cards(game, d, you, &creatures, &creatures, 1, 1, "")?;
        if let Some(&p) = chosen.first() {
            chosen_permanents.push(p);
        }
    }
    if !chosen_permanents.is_empty() {
        for &p in &chosen_permanents {
            if game.obj(p).zone != Zone::Battlefield {
                continue;
            }
            let before = game.obj(p).controller;
            let zcc = game.obj(p).zcc;
            game.control_changes.push(crate::state::ControlChange {
                target: p,
                zcc,
                to: you,
                before,
                until: crate::state::ControlUntil::EndOfTurn,
            });
            if before != you {
                set_controller(game, p, you);
            }
        }
        refresh_control(game);
        for &p in &chosen_permanents {
            if game.obj(p).zone == Zone::Battlefield {
                untap(game.obj_mut(p));
            }
        }
        for &p in &chosen_permanents {
            if game.obj(p).zone == Zone::Battlefield {
                grant(game, p, &AbilityDef::HasteAbility);
            }
        }
    }
    if fortune > 0 {
        draw(game, you, fortune);
        if let Some(treasure) = cx.tokens.first() {
            cx.create_tokens(game, d, treasure, fortune as i32);
        }
    }
    Some(())
}
