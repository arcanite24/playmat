//! Planar Guide: "{3}{W}, Exile Planar Guide: Exile all creatures. At the beginning of the next end step, return
//! those cards to the battlefield under their owners' control."

use super::*;
use crate::state::Delayed;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("PlanarGuide.PlanarGuideExileEffect", exile_all),
    Handler::effect("PlanarGuide.PlanarGuideReturnFromExileEffect", return_all),
];

/// Exiles all creatures on the battlefield and schedules a delayed trigger to return the exiled non-token cards at
/// the beginning of the next end step.
fn exile_all(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| !game.obj(p).phased_out && game.has_type(p, CardType::Creature))
        .collect();
    for &c in &creatures {
        if game.obj(c).zone == Zone::Battlefield {
            game.move_to(c, Zone::Exile);
        }
    }
    let fixed: Vec<(ObjId, u32)> = creatures
        .into_iter()
        .filter(|c| game.obj(*c).zone == Zone::Exile && !game.obj(*c).token)
        .map(|c| (c, game.obj(c).zcc))
        .collect();
    if !fixed.is_empty() {
        let delayed = Delayed {
            rule: "At the beginning of the next end step, At the beginning of the next end step, return those cards to the battlefield under their owners' control."
                .into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![EffectDef::ReturnToBattlefieldTargetEffect {
                your_control: false,
                tapped: false,
                counters: None,
            }],
            source_zcc: cx.source.1,
            fixed,
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    }
    Some(())
}

/// Returns the exiled non-token cards to the battlefield under their owners' control.
fn return_all(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    for c in cx.objs(0) {
        let o = game.obj(c);
        if o.zone == Zone::Exile && !o.token {
            let owner = o.owner;
            if !put_cards(game, d, owner, &[c], crate::card::PutCards::Battlefield) {
                return None;
            }
        }
    }
    Some(())
}
