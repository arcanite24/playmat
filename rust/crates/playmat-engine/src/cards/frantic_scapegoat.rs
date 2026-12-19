//! Frantic Scapegoat: "Haste. When Frantic Scapegoat enters, suspect it. Whenever one or more other creatures you
//! control enter, if Frantic Scapegoat is suspected, you may suspect one of those creatures. If you do, Frantic
//! Scapegoat is no longer suspected."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "FranticScapegoat.FranticScapegoatTriggeredAbility",
        "new ZoneChangeBatchTriggeredAbility(new FranticScapegoatSuspectEffect(), null, Zone.BATTLEFIELD, StaticFilters.FILTER_PERMANENT_CREATURE, TargetController.YOU, false, true)",
        check_suspected,
    ),
    Handler::effect("FranticScapegoat.FranticScapegoatSuspectEffect", apply_suspect),
];

/// Intervening if: source is still on the battlefield as the same permanent and is suspected.
/// When triggering (not resolving), also requires at least one creature in the batch other than source.
fn check_suspected(game: &Game, t: &StackItem) -> bool {
    let Some((_, src_zcc)) = t.ability else { return false };
    let src = game.obj(t.card);
    if src.zone != Zone::Battlefield || src.zcc != src_zcc || !src.suspected() {
        return false;
    }
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    t.batch.iter().any(|(o, _, _)| *o != t.card)
}

/// Suspects one of the other entering creatures from the batch (prompting when more than one entered),
/// and if one is suspected, removes suspected from Frantic Scapegoat.
fn apply_suspect(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let entries: Vec<(ObjId, u32)> = cx
        .item
        .batch
        .iter()
        .filter(|(o, _, _)| *o != src)
        .map(|(o, zcc, _)| (*o, *zcc))
        .collect();
    if entries.is_empty() {
        return Some(());
    }
    let candidates: Vec<ObjId> = entries
        .iter()
        .filter_map(|(o, zcc)| {
            let obj = game.obj(*o);
            (obj.zone == Zone::Battlefield && obj.zcc == *zcc && game.has_type(*o, CardType::Creature)).then_some(*o)
        })
        .collect();
    if candidates.is_empty() {
        return Some(());
    }
    let chosen = if entries.len() > 1 {
        game.set_card_prompt("Choose one of those creatures", &candidates);
        let mut selected = None;
        while selected.is_none() {
            match ask(game, d, you, &Query::Cards { objs: candidates.clone(), required: true }) {
                Answer::Obj(o) if candidates.contains(&o) => selected = Some(o),
                Answer::Stop => {
                    game.card_prompt = None;
                    return None;
                }
                Answer::Obj(_) | Answer::Player(_) | Answer::Unknown => {
                    if d.stopped() {
                        game.card_prompt = None;
                        return None;
                    }
                }
                _ => break,
            }
        }
        game.card_prompt = None;
        selected
    } else {
        Some(candidates[0])
    };
    if let Some(target) = chosen {
        game.obj_mut(target).set_suspected(true);
        if cx.source_on_battlefield(game) {
            game.obj_mut(src).set_suspected(false);
        }
    }
    Some(())
}
