//! Extraordinary Journey: "When Extraordinary Journey enters, exile up to X target creatures. For each of those cards,
//! its owner may play it for as long as it remains exiled."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("ExtraordinaryJourney.ExtraordinaryJourneyEffect", apply)];

/// Exiles each still-on-battlefield target creature; each resulting nontoken card in exile may be played by its owner
/// for as long as it remains exiled (`Duration.Custom`, no `any_mana`, not `cast_only`).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let gone: Vec<ObjId> = cx.objs(0).into_iter().filter(|o| game.obj(*o).zone == Zone::Battlefield).collect();
    if gone.is_empty() {
        return Some(());
    }
    for &o in &gone {
        game.move_to(o, Zone::Exile);
    }
    for card in gone {
        if game.obj(card).zone == Zone::Exile && !game.obj(card).token {
            let o = game.obj_mut(card);
            let owner = o.owner;
            o.may_play = Some((owner, u32::MAX));
            o.may_play_end_step = false;
            o.may_play_while = None;
            o.may_play_if = None;
            o.cast_only = false;
            o.any_mana = false;
        }
    }
    Some(())
}
