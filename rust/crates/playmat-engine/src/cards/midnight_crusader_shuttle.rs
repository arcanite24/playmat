//! Midnight Crusader Shuttle: "Midnight Entity -- Whenever Midnight Crusader Shuttle attacks, defending player faces
//! a villainous choice -- That player sacrifices a creature, or you gain control of a creature of your choice that
//! player controls until end of turn. If you gain control of a creature this way, tap it, and it's attacking that
//! player. Crew 2."

use super::*;
use crate::state::{ControlChange, ControlUntil};

pub const HANDLERS: &[Handler] = &[Handler::effect("MidnightCrusaderShuttle.MidnightCrusaderShuttleEffect", apply)];

/// Defending player chooses between sacrificing a creature of their choice, or letting the controller gain control of
/// a creature of their choice defending player controls until end of turn, tapped and attacking that player.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(defender) = cx.player(0) else { return Some(()) };
    if game.player(defender).lost {
        return Some(());
    }
    let msg = format!(
        "Choose one: Sacrifice a creature (Yes), or {} gains control of one of your creatures and it attacks you (No)?",
        log::player(you)
    );
    if choose_use(game, d, defender, &msg)? {
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&p| game.obj(p).controller == defender && game.has_type(p, CardType::Creature))
            .collect();
        if creatures.is_empty() {
            return Some(());
        }
        let chosen =
            choose_cards(game, d, defender, &creatures, &creatures, 1, 1, "Sacrifice a creature")?.first().copied();
        if let Some(c) = chosen {
            if game.obj(c).zone == Zone::Battlefield && game.obj(c).controller == defender {
                sacrifice(game, c);
            }
        }
    } else {
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&p| game.obj(p).controller == defender && game.has_type(p, CardType::Creature))
            .collect();
        if creatures.is_empty() {
            return Some(());
        }
        let Some(&chosen) =
            choose_cards(game, d, you, &creatures, &creatures, 1, 1, "creature defending player controls")?.first()
        else {
            return Some(());
        };
        if game.obj(chosen).zone != Zone::Battlefield {
            return Some(());
        }
        let before = game.obj(chosen).controller;
        let zcc = game.obj(chosen).zcc;
        if before != you {
            game.control_changes.push(ControlChange {
                target: chosen,
                zcc,
                to: you,
                before,
                until: ControlUntil::EndOfTurn,
            });
            set_controller(game, chosen, you);
            refresh_control(game);
        }
        if game.obj(chosen).zone == Zone::Battlefield && game.obj(chosen).controller == you {
            tap(game, chosen);
            if game.active == Some(you) {
                let o = game.obj_mut(chosen);
                o.attacking = Some(defender);
                o.attacking_pw = None;
                join_combat(game, chosen);
            }
        }
    }
    Some(())
}
