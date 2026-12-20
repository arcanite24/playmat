//! Minn, Wily Illusionist: "Whenever you draw your second card each turn, create a 1/1 blue Illusion creature token
//! with 'This creature gets +1/+0 for each other Illusion you control.' Whenever an Illusion you control dies, you
//! may put a permanent card with mana value less than or equal to that creature's power from your hand onto the
//! battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MinnWilyIllusionist.MinnWilyIllusionistEffect", apply)];

/// Lets the controller put a permanent card with mana value less than or equal to the dying Illusion's last known
/// power from their hand onto the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some((died, _)) = cx.item.died else {
        return Some(());
    };
    let power = game.obj(died).power_lki.unwrap_or(game.obj(died).def.power);
    let hand = game.player(you).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let possible: Vec<ObjId> = hand
        .iter()
        .copied()
        .filter(|&c| {
            let def = &game.obj(c).def;
            def.is_permanent_card() && def.mana_value() as i32 <= power
        })
        .collect();
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &hand, &possible, 0, 1, &rule)?;
    let Some(card) = chosen.first().copied() else {
        return Some(());
    };
    if game.obj(card).zone == Zone::Hand {
        put_onto_battlefield(game, d, card, you);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
