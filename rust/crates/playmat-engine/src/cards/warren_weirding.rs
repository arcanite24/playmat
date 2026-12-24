//! Warren Weirding: "Target player sacrifices a creature. If a Goblin is sacrificed this way, that player creates
//! two 1/1 black Goblin Rogue creature tokens, and those tokens gain haste until end of turn."

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("WarrenWeirding.WarrenWeirdingEffect", apply).tokens(&["GoblinRogueToken"]),
];

/// Target player sacrifices a creature; if it was a Goblin, that player creates two 1/1 black Goblin Rogue tokens
/// that gain haste until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else {
        return Some(());
    };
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
    if creatures.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let Some(&perm) = choose_cards(game, d, player, &creatures, &creatures, 1, 1, &rule)?.first() else {
        return Some(());
    };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let is_goblin = game.has_subtype(perm, "Goblin");
    sacrifice(game, perm);
    if game.obj(perm).zone == Zone::Battlefield || !is_goblin {
        return Some(());
    }
    let effect = EffectDef::CreateTokenEffect {
        token: cx.tokens[0].clone(),
        amount: Amount::Fixed(2),
        tapped_and_attacking: false,
        tapped: false,
        attacking: false,
        sacrifice_at_end_of_combat: false,
        sacrifice_at_next_end_step: false,
        haste_until_end_of_turn: true,
        also: None,
        additional_tokens: Vec::new(),
        attach_source: None,
    };
    cx.run_as(game, d, &[effect], player);
    (!d.stopped()).then_some(())
}
