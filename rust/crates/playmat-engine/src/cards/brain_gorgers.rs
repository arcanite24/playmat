//! Brain Gorgers: "When you cast this spell, any player may sacrifice a creature. If a player does, counter Brain
//! Gorgers."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BrainGorgers.BrainGorgersCounterSourceEffect", apply)];

/// In turn order starting with the controller, each player may sacrifice a creature to counter the source spell.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let src = cx.source_id();
    let source_name = game.obj(src).def.name.clone();
    let seats = game.seats();
    let order: Vec<Seat> = (0..seats).map(|k| (controller + k) % seats).collect();
    for seat in order {
        if game.player(seat).lost {
            continue;
        }
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| {
                let o = game.obj(id);
                o.controller == seat && !o.phased_out && game.has_type(id, CardType::Creature)
            })
            .collect();
        if creatures.is_empty() {
            continue;
        }
        let prompt = format!("Sacrifice a creature to counter {}?", source_name);
        if !choose_use(game, d, seat, &prompt)? {
            continue;
        }
        let chosen = choose_cards(game, d, seat, &creatures, &creatures, 1, 1, "creature to sacrifice")?;
        let Some(&sac) = chosen.first() else {
            continue;
        };
        sacrifice(game, sac);
        if crate::log::kept(game) {
            let line = format!(
                "{} sacrifices a creature to counter {}.",
                crate::log::player(seat),
                crate::log::object(game, src)
            );
            crate::log::inform(game, line);
        }
        if game.obj(src).zone == Zone::Stack
            && game.stack.iter().any(|i| i.card == src && i.ability.is_none() && i.delayed.is_none())
            && !cant_be_countered(game, src)
        {
            note_countered(game, src, src, controller);
            Arc::make_mut(&mut game.stack).retain(|i| i.card != src || i.ability.is_some() || i.delayed.is_some());
            game.move_to(src, Zone::Graveyard);
        }
    }
    Some(())
}
