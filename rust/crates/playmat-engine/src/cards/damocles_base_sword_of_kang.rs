//! Damocles Base, Sword of Kang: "Flying. Deathtouch. Whenever Damocles Base deals combat damage to a player, that
//! player faces a villainous choice -- They sacrifice a nontoken creature of their choice, or they lose 2 life and you
//! draw two cards. Crew 3."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DamoclesBaseSwordOfKang.DamoclesBaseSwordOfKangEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(player) = cx.player(0) else { return Some(()) };
    let msg = "Choose one: Sacrifice a nontoken creature (Yes), or lose 2 life and opponent draws two cards (No)?";
    let chose_first = choose_use(game, d, player, msg)?;
    if chose_first {
        let cands: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| {
                let o = game.obj(id);
                o.controller == player
                    && !o.token
                    && !o.phased_out
                    && game.has_type(id, CardType::Creature)
            })
            .collect();
        if !cands.is_empty() {
            let chosen = choose_cards(
                game,
                d,
                player,
                &cands,
                &cands,
                1,
                1,
                "a nontoken creature to sacrifice",
            )?;
            if let Some(&target) = chosen.first() {
                if game.obj(target).zone == Zone::Battlefield {
                    sacrifice(game, target);
                }
            }
        }
    } else {
        lose_life_by(game, player, 2, Some(cx.source_id()), false);
        draw(game, you, 2);
    }
    Some(())
}
