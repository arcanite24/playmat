//! The Book of Vile Darkness: "At the beginning of your end step, if you lost 2 or more life this turn, create a
//! 2/2 black Zombie creature token. {T}, Exile The Book of Vile Darkness and artifacts you control named Eye of Vecna
//! and Hand of Vecna: Create Vecna, a legendary 8/8 black Zombie God creature token with indestructible and all
//! triggered abilities of the exiled cards."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("TheBookOfVileDarkness.TheBookOfVileDarknessCondition", lost_two_or_more),
    Handler::pay_cost("TheBookOfVileDarkness.TheBookOfVileDarknessCost", can_pay, pay),
    Handler::effect("TheBookOfVileDarkness.TheBookOfVileDarknessEffect", create_vecna)
        .tokens(&["VecnaToken"]),
];

fn lost_two_or_more(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.player(you).life_lost >= 2
}

fn matching_artifacts(game: &Game, seat: Seat, name: &str) -> Vec<ObjId> {
    game.battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            o.controller == seat && game.has_type(id, CardType::Artifact) && o.name() == name
        })
        .collect()
}

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && !matching_artifacts(game, cx.seat, "Eye of Vecna").is_empty()
        && !matching_artifacts(game, cx.seat, "Hand of Vecna").is_empty()
}

fn pick_one(game: &mut Game, d: &mut dyn Decider, seat: Seat, choices: &[ObjId], label: &str) -> Option<ObjId> {
    if choices.is_empty() {
        return None;
    }
    if choices.len() == 1 {
        return Some(choices[0]);
    }
    choose_cards(game, d, seat, choices, choices, 1, 1, label)?
        .first()
        .copied()
}

fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return Some(false);
    }
    let src_zcc = game.obj(cx.source).zcc;
    let eyes = matching_artifacts(game, cx.seat, "Eye of Vecna");
    let Some(eye) = pick_one(game, d, cx.seat, &eyes, "Eye of Vecna") else {
        return if d.stopped() { None } else { Some(false) };
    };
    let hands = matching_artifacts(game, cx.seat, "Hand of Vecna");
    let Some(hand) = pick_one(game, d, cx.seat, &hands, "Hand of Vecna") else {
        return if d.stopped() { None } else { Some(false) };
    };
    for id in [cx.source, eye, hand] {
        game.move_to(id, Zone::Exile);
        if game.obj(id).zone == Zone::Exile {
            game.obj_mut(id).exiled_with = Some((cx.source, src_zcc));
        }
    }
    Some(true)
}

fn create_vecna(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut tok = cx.tokens[0].clone();
    let exiled: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|&id| game.obj(id).exiled_with == Some(cx.source))
        .collect();
    for id in exiled {
        for ab in &game.obj(id).def.abilities {
            if matches!(ab, AbilityDef::TriggeredAbility { .. }) {
                tok.abilities.push(ab.clone());
            }
        }
    }
    cx.create_tokens(game, d, &tok, 1);
    if d.stopped() {
        return None;
    }
    Some(())
}
