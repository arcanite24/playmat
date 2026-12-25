//! Nautiloid Ship: "Flying. When Nautiloid Ship enters, exile target player's graveyard. Whenever Nautiloid Ship
//! deals combat damage to a player, you may put a creature card exiled with Nautiloid Ship onto the battlefield
//! under your control. Crew 3."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NautiloidShip.NautiloidShipEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let mut candidates: Vec<ObjId> = game
        .exiled_for_source
        .iter()
        .filter_map(|&(s, z, c)| {
            if s == src && z == zcc && game.obj(c).zone == Zone::Exile && game.obj(c).def.is(CardType::Creature) {
                Some(c)
            } else {
                None
            }
        })
        .collect();
    for &c in game.exile.iter() {
        if game.obj(c).exiled_with == Some((src, zcc))
            && game.obj(c).def.is(CardType::Creature)
            && !candidates.contains(&c)
        {
            candidates.push(c);
        }
    }
    if candidates.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(
        game,
        d,
        you,
        &candidates,
        &candidates,
        0,
        1,
        "a creature card exiled with Nautiloid Ship",
    )?;
    if let Some(&card) = chosen.first() {
        if game.obj(card).zone == Zone::Exile {
            enter_battlefield(game, d, card, you, false);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
