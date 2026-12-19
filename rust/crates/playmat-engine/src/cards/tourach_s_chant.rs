//! Tourach's Chant: "At the beginning of your upkeep, sacrifice Tourach's Chant unless you pay {B}.
//! Whenever a player puts a Forest onto the battlefield, Tourach's Chant deals 3 damage to that player unless they put
//! a -1/-1 counter on a creature they control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TourachsChant.TourachsChantEffect", apply)];

/// Prompts the player to put a -1/-1 counter on a creature they control; otherwise deals 3 damage from this
/// permanent to that player.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    let src = cx.source_id();
    let src_name = log::object(game, src);
    let msg = format!(
        "Put a -1/-1 counter on a creature you control? (otherwise {src_name} deals 3 damage to you)"
    );
    let mut paid = false;
    if choose_use(game, d, player, &msg)? {
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&p| {
                !game.obj(p).phased_out
                    && game.obj(p).controller == player
                    && game.has_type(p, CardType::Creature)
            })
            .collect();
        if !creatures.is_empty() {
            if let Some(&chosen) = choose_cards(game, d, player, &creatures, &creatures, 1, 1, "")?.first() {
                if game.obj(chosen).zone == Zone::Battlefield {
                    add_counters_by(game, chosen, "-1/-1", 1, Some(player));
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
