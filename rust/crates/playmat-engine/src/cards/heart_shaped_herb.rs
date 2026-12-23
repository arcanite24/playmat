//! Heart-Shaped Herb: "If a source an opponent controls would deal damage to you, prevent 1 of that damage.
//! {2}, {T}, Sacrifice this artifact: You may sacrifice a creature. If you do, return that card to the battlefield
//! under its owner's control with three +1/+1 counters on it and you become the monarch."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::replacement(
        "HeartShapedHerb.HeartShapedHerbPreventionEffect",
        &[EventType::DamagePlayer],
        prevent_applies,
        prevent_replace,
    ),
    Handler::effect("HeartShapedHerb.HeartShapedHerbOneShotEffect", sacrifice_return),
];

fn prevent_applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !cx.preventable(ev, false) || ev.player != cx.controller {
        return false;
    }
    let Some(dmg_src) = ev.source else { return false };
    cx.opponent(game.obj(dmg_src).controller)
}

fn prevent_replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, 1);
    false
}

fn sacrifice_return(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let candidates: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == you && game.has_type(id, CardType::Creature))
        .collect();
    if candidates.is_empty() {
        return Some(());
    }
    if !choose_use(game, d, you, "Sacrifice a creature?")? {
        return Some(());
    }
    let chosen = pick_objects(game, d, you, &candidates, 1, 1)?;
    let Some(&perm) = chosen.first() else {
        return Some(());
    };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let is_token = game.obj(perm).token;
    sacrifice(game, perm);
    if !is_token && game.obj(perm).zone == Zone::Graveyard {
        let owner = game.obj(perm).owner;
        if !put_cards(game, d, owner, &[perm], crate::card::PutCards::Battlefield) {
            return None;
        }
        if game.obj(perm).zone == Zone::Battlefield {
            add_counters_by(game, perm, "+1/+1", 3, Some(you));
        }
    }
    set_monarch(game, you);
    Some(())
}
