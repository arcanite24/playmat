//! Gerrard's Hourglass Pendant: "{4}, {T}, Exile Gerrard's Hourglass Pendant: Return to the battlefield tapped all
//! artifact, creature, enchantment, and land cards in your graveyard that were put there from the battlefield this
//! turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect(
    "GerrardsHourglassPendant.GerrardsHourglassPendantReanimateEffect",
    apply,
)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|&id| {
            let zcc = game.obj(id).zcc;
            let from_bf_this_turn = game
                .watch
                .left_battlefield
                .iter()
                .any(|l| l.id == id && l.died && !l.token && l.zcc + 1 == zcc);
            from_bf_this_turn
                && (game.has_type(id, CardType::Artifact)
                    || game.has_type(id, CardType::Creature)
                    || game.has_type(id, CardType::Enchantment)
                    || game.has_type(id, CardType::Land))
        })
        .collect();
    for card in cards {
        if game.obj(card).zone == Zone::Graveyard {
            game.obj_mut(card).tapped = true;
            enter_battlefield(game, d, card, you, false);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
