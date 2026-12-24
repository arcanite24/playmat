//! Idris, Soul of the TARDIS: "Imprint: When Idris, Soul of the TARDIS enters the battlefield, exile another artifact
//! you control until Idris leaves the battlefield. Idris has all activated and triggered abilities of the exiled card
//! and gets +X/+X, where X is the exiled card's mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("IdrisSoulOfTheTARDIS.IdrisSoulOfTheTARDISExileEffect", exile_artifact),
    Handler::continuous(
        "IdrisSoulOfTheTARDIS.IdrisSoulOfTheTARDISGainEffect",
        is_self,
        Layer::Ability(exiled_abilities),
    )
    .and_layers(&[Layer::ModifyPt(exiled_mv_pt)]),
];

fn exile_artifact(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let cands: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| id != src && game.obj(id).controller == you && game.has_type(id, CardType::Artifact))
        .collect();
    if cands.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &cands, &cands, 1, 1, &rule)?;
    let Some(&card) = chosen.first() else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Battlefield {
        return Some(());
    }
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        game.exiled_for_source.push((src, zcc, card));
        game.exiled_until_leaves.push((src, zcc, card));
        game.obj_mut(card).exiled_with = Some((src, zcc));
    }
    Some(())
}

fn is_self(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source && game.obj(cx.source).zone == Zone::Battlefield
}

fn imprinted_card(game: &Game, cx: &StaticCx) -> Option<ObjId> {
    let zcc = game.obj(cx.source).zcc;
    game.exile
        .iter()
        .copied()
        .find(|&c| game.obj(c).exiled_with == Some((cx.source, zcc)))
}

fn exiled_abilities(game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let Some(card) = imprinted_card(game, cx) else {
        return Vec::new();
    };
    game.obj(card)
        .def
        .abilities
        .iter()
        .filter(|a| {
            let elsewhere = matches!(
                a,
                AbilityDef::CyclingAbility { .. }
                    | AbilityDef::ChannelAbility { .. }
                    | AbilityDef::NinjutsuAbility { .. }
                    | AbilityDef::TurnFaceUpAbility { .. }
                    | AbilityDef::GraveyardActivatedAbility { .. }
            );
            !elsewhere && (a.activated().is_some() || a.mana().is_some() || a.triggered().is_some())
        })
        .cloned()
        .collect()
}

fn exiled_mv_pt(game: &Game, cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    let Some(card) = imprinted_card(game, cx) else {
        return (0, 0);
    };
    let mv = game.obj(card).def.mana_value() as i32;
    (mv, mv)
}
