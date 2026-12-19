//! Anrakyr the Traveller: "Whenever Anrakyr the Traveller attacks, you may cast an artifact spell from your hand or
//! graveyard by paying life equal to its mana value rather than paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AnrakyrTheTraveller.AnrakyrTheTravellerEffect", apply)];

/// Lets you choose an artifact card from your hand or graveyard and cast it by paying life equal to its mana value
/// instead of its mana cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let candidates: Vec<ObjId> = game
        .player(you)
        .hand
        .iter()
        .chain(game.player(you).graveyard.iter())
        .copied()
        .filter(|&c| game.has_type(c, CardType::Artifact))
        .collect();
    if candidates.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let picked = choose_cards(game, d, you, &candidates, &candidates, 0, 1, &rule)?;
    let Some(&card) = picked.first() else { return Some(()) };
    let msg = format!(
        "Cast spell by paying life equal to its mana value rather than paying its mana cost ({})?",
        game.obj(card).name()
    );
    if !choose_use(game, d, you, &msg)? {
        return Some(());
    }
    let before = game.clone();
    let mv = game.obj(card).def.mana_value() as i32;
    game.cast_permit = Some((
        card,
        PlayWay {
            mana: Some(crate::card::ManaCost::default()),
            costs: vec![CostDef::PayLifeCost { amount: mv }],
        },
    ));
    if !cast_free(game, d, you, card) {
        *game = before;
    }
    game.cast_permit = None;
    if d.stopped() {
        return None;
    }
    Some(())
}
