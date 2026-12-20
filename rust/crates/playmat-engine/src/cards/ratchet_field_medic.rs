//! Ratchet, Field Medic: "Whenever you gain life, you may convert Ratchet. When you do, return target artifact card
//! with mana value less than or equal to the amount of life you gained this turn from your graveyard to the
//! battlefield tapped."

use super::*;
use crate::card::TargetDef;
use crate::state::Delayed;

const PRED: &str = "RatchetFieldMedic.RatchetFieldMedicEffect_Pred";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("RatchetFieldMedic.RatchetFieldMedicEffect", apply),
    Handler::predicate(PRED, mv_le_life_gained),
];

/// Transforms Ratchet if it is still the same front-face permanent, then fires the reflexive return trigger.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    if game.obj(src).zone != Zone::Battlefield || game.obj(src).zcc != zcc || game.obj(src).front.is_some() {
        return Some(());
    }
    transform(game, src);
    // Only fire the reflexive trigger if Ratchet actually transformed to its back face.
    if game.obj(src).front.is_none() {
        return Some(());
    }
    let pred: PredicateHandler = serde_json::from_value(serde_json::json!(PRED)).ok()?;
    let target = TargetDef::TargetCardInGraveyard {
        filter: Filter(vec![
            Pred::Type { t: CardType::Artifact },
            Pred::Owner { who: "you".into() },
            Pred::Card { handler: pred },
        ]),
        min: 1,
        max: 1,
        single: false,
        max_x: false,
        x_count: false,
        count: None,
        permanents: None,
        exiled: None,
    };
    let delayed = Delayed {
        rule: "return target artifact card with mana value less than or equal to the amount of life you gained this turn from your graveyard to the battlefield tapped."
            .into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::ReturnFromGraveyardToBattlefieldTargetEffect {
            tapped: true,
            owner: false,
            from_exile: false,
            transformed: false,
            counters: None,
            attacking: false,
        }],
        source_zcc: zcc,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![target],
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    Some(())
}

/// Checks that the artifact card's mana value is at most the life gained this turn by its owner.
fn mv_le_life_gained(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let owner = game.obj(id).owner;
    (game.obj(id).def.mana_value() as i32) <= game.player(owner).life_gained
}
