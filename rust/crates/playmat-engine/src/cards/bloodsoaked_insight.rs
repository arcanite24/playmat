//! Bloodsoaked Insight: "Target opponent exiles the top three cards of their library. Until the end of your next turn,
//! you may play those cards. If you cast a spell this way, mana of any type can be spent to cast it."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("BloodsoakedInsight.BloodsoakedInsightTargetEffect", apply)];

/// Exiles the top three cards of the target opponent's library; the controller may play them until the end of their
/// next turn and may spend mana of any type to cast spells among them.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let cards: Vec<ObjId> = game.player(opp).library.iter().take(3).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    for &c in &cards {
        game.move_to(c, Zone::Exile);
    }
    let until = game.turn + game.seats() as u32;
    for c in cards {
        if game.obj(c).zone == Zone::Exile {
            let o = game.obj_mut(c);
            o.may_play = Some((you, until));
            o.may_play_end_step = false;
            o.may_play_while = None;
            o.any_mana = true;
            o.cast_only = false;
        }
    }
    Some(())
}
