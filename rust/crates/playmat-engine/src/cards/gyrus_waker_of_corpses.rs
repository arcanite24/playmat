//! Gyrus, Waker of Corpses: "Gyrus enters with a number of +1/+1 counters on it equal to the amount of mana spent to
//! cast it. Whenever Gyrus attacks, you may exile target creature card with lesser power from your graveyard. If you
//! do, create a token that's a copy of that card and that's tapped and attacking. Exile the token at the end of
//! combat."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("GyrusWakerOfCorpses.GyrusWakerOfCorpsesEffect", apply),
    Handler::predicate(
        "GyrusWakerOfCorpses.GyrusWakerOfCorpsesPowerLessThanSourcePredicate",
        lesser_power,
    ),
];

/// True when the candidate creature card's power is strictly less than Gyrus's current power.
fn lesser_power(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else { return false };
    game.obj(id).def.power < game.power_toughness(src).0
}

/// Exiles the targeted creature card from your graveyard, creates a token copy of it tapped and attacking, and
/// schedules exiling the token at the end of combat.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0).filter(|&c| game.obj(c).zone == Zone::Graveyard) else {
        return Some(());
    };
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    let made = token_copy_modified(game, d, card, you, 1, &|_| {});
    if d.stopped() {
        return None;
    }
    for t in made {
        if game.obj(t).zone != Zone::Battlefield {
            continue;
        }
        game.obj_mut(t).tapped = true;
        if game.active == Some(you) {
            let defender = game.opponent(you);
            let pw = choose_defender(game, d, you, defender)?;
            let o = game.obj_mut(t);
            o.attacking = Some(defender);
            o.attacking_pw = pw;
            join_combat(game, t);
        }
        let zcc = game.obj(t).zcc;
        let delayed = Delayed {
            rule: "At end of combat, exile that permanent.".into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![EffectDef::ExileTargetEffect],
            source_zcc: cx.source.1,
            fixed: vec![(t, zcc)],
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_end_of_combat
            .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    }
    Some(())
}
