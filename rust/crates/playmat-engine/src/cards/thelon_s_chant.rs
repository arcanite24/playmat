//! Thelon's Chant: "Whenever a player puts a Swamp onto the battlefield, Thelon's Chant deals 3 damage to that player
//! unless they put a -1/-1 counter on a creature they control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ThelonsChant.ThelonsChantEffect", apply)];

/// Offers the triggering player the option to put a -1/-1 counter on a creature they control; otherwise Thelon's
/// Chant deals 3 damage to that player.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    let src = cx.source_id();
    let src_name = game.obj(src).name().to_string();
    let prompt = format!(
        "Put a -1/-1 counter on a creature you control? (otherwise {src_name} deals 3 damage to you)"
    );
    let mut paid = false;
    if choose_use(game, d, player, &prompt)? {
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| {
                !game.obj(id).phased_out
                    && game.obj(id).controller == player
                    && game.has_type(id, CardType::Creature)
            })
            .collect();
        if !creatures.is_empty() {
            let picked = choose_cards(game, d, player, &creatures, &creatures, 1, 1, "creature you control")?;
            if let Some(&creature) = picked.first() {
                if game.obj(creature).zone == Zone::Battlefield {
                    put_counters(game, creature, "-1/-1", 1, player);
                    paid = true;
                }
            }
        }
    }
    if !paid {
        deal_damage(game, src, Target::Player(player), 3, false);
    }
    Some(())
}
