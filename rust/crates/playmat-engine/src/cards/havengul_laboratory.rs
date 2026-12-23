//! Havengul Laboratory / Havengul Mystery:
//! Front: "At the beginning of your end step, if you sacrificed three or more Clues this turn, transform Havengul Laboratory."
//! Back: "When this land transforms into Havengul Mystery, return target creature card from your graveyard to the
//! battlefield. When the creature put onto the battlefield with Havengul Mystery leaves the battlefield, transform
//! Havengul Mystery."

use super::*;

const KEY_PREFIX: &str = "__havengul_mystery:";

pub const HANDLERS: &[Handler] = &[
    Handler::condition("HavengulLaboratory.HavengulLaboratoryCondition", sacrificed_three_clues),
    Handler::effect("HavengulLaboratory.HavengulMysteryEffect", return_and_track),
    Handler::trigger(
        "HavengulLaboratory.HavengulMysteryLeavesAbility",
        "new LeavesBattlefieldAllTriggeredAbility(new TransformSourceEffect(), StaticFilters.FILTER_PERMANENT_CREATURE)",
        tracked_creature_left,
    ),
];

fn sacrificed_three_clues(game: &Game, you: Seat, _source: ObjId) -> bool {
    let mut n = 0usize;
    for &(seat, id, zcc) in &game.watch.sacrificed_objs {
        if seat != you {
            continue;
        }
        let is_clue = game
            .watch
            .left_battlefield
            .iter()
            .rev()
            .find(|l| l.id == id && l.zcc == zcc)
            .is_some_and(|l| l.subtypes.iter().any(|s| s == "Clue"));
        if is_clue {
            n += 1;
        }
    }
    n >= 3
}

fn return_and_track(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    put_onto_battlefield(game, d, card, you);
    if d.stopped() {
        return None;
    }
    if game.obj(card).zone == Zone::Battlefield {
        let src = cx.source_id();
        let src_zcc = game.obj(src).zcc;
        let card_zcc = game.obj(card).zcc;
        let key = format!("{KEY_PREFIX}{src_zcc}:{}:{}", card.0, card_zcc);
        game.names_chosen.push((src, key));
    }
    Some(())
}

fn tracked_creature_left(game: &Game, item: &StackItem) -> bool {
    let Some(left_id) = item.left else { return false };
    let src = item.card;
    let src_zcc = game.obj(src).zcc;
    let prefix = format!("{KEY_PREFIX}{src_zcc}:");
    game.names_chosen.iter().any(|(o, s)| {
        if *o != src {
            return false;
        }
        let Some(rest) = s.strip_prefix(&prefix) else { return false };
        let Some((id_s, zcc_s)) = rest.split_once(':') else { return false };
        let Ok(id_num) = id_s.parse::<u32>() else { return false };
        let Ok(zcc_num) = zcc_s.parse::<u32>() else { return false };
        id_num == left_id.0
            && game
                .watch
                .left_battlefield
                .iter()
                .rev()
                .find(|l| l.id == left_id)
                .is_some_and(|l| l.zcc == zcc_num)
    })
}
