//! Ydwen Efreet: "Whenever Ydwen Efreet blocks, flip a coin. If you lose the flip, remove Ydwen Efreet from combat and
//! it can't block this turn. Creatures it was blocking that had become blocked by only Ydwen Efreet this combat become
//! unblocked."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("YdwenEfreet.YdwenEfreetEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let creature = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let chosen = choose_use(game, d, controller, "Heads or tails?")?;
    let mut result = game.rng.next_boolean();
    if cards::any_replacement(game, cards::EventType::FlipCoins) {
        let mut ev = cards::Event {
            amount: i32::from(result),
            combat: chosen,
            source: Some(creature),
            ..cards::Event::new(cards::EventType::FlipCoins, controller)
        };
        if cards::replace_event(game, &mut ev, 0) {
            result = chosen;
        } else {
            result = ev.amount != 0;
        }
    }
    if log::kept(game) {
        let name = |b: bool| if b { "Heads" } else { "Tails" };
        let from = log::source(game).map(|s| format!(" (source: {})", log::object(game, s))).unwrap_or_default();
        let p = log::player(controller);
        log::inform(game, format!("{p} chose {}", name(chosen)));
        log::inform(game, format!("{p} flipped {}{from}", name(result)));
        let outcome = if result == chosen { "won" } else { "lost" };
        log::inform(game, format!("{p} {outcome} the flip{from}"));
    }
    if result != chosen {
        let blocking = game.obj(creature).blocking.clone();
        let cz = game.obj(creature).zcc;
        remove_from_combat(game, creature);
        grant(game, creature, &AbilityDef::CantBlockAbility);
        for a in blocking {
            if game.obj(a).zone != Zone::Battlefield || game.obj(a).attacking.is_none() {
                continue;
            }
            let az = game.obj(a).zcc;
            let mut saw_this = false;
            let mut saw_other = false;
            for &((blocker, bz), (att, att_z)) in &game.watch.blocks {
                if att == a && att_z == az {
                    if blocker == creature && bz == cz {
                        saw_this = true;
                    } else {
                        saw_other = true;
                    }
                }
            }
            if saw_this && !saw_other && game.obj(a).blocked_by.is_empty() {
                game.obj_mut(a).blocked = false;
            }
        }
    }
    Some(())
}
