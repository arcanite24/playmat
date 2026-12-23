//! Dermotaxi: "Imprint: As Dermotaxi enters, exile a creature card from a graveyard. Tap two untapped creatures you
//! control: Until end of turn, Dermotaxi becomes a copy of the imprinted card, except it's a Vehicle artifact in
//! addition to its other types."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("Dermotaxi.DermotaxiImprintEffect", apply),
    Handler::effect("Dermotaxi.DermotaxiCopyEffect", become_copy),
];

fn become_copy(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let (src, src_zcc) = cx.source;
    let imprinted = game
        .exile
        .iter()
        .copied()
        .find(|&c| game.obj(c).exiled_with == Some((src, src_zcc)));
    let Some(card) = imprinted else {
        return Some(());
    };
    let mut def = (*game.obj(card).def).clone();
    if !def.types.contains(&CardType::Artifact) {
        def.types.push(CardType::Artifact);
    }
    if !def.subtypes.iter().any(|s| s.eq_ignore_ascii_case("Vehicle")) {
        def.subtypes.push("Vehicle".to_string());
    }
    become_copy_until_end_of_turn(game, src, Arc::new(def));
    Some(())
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let src = cx.source_id();
    let mut possible = Vec::new();
    for p in 0..game.seats() {
        for &c in &game.player(p).graveyard {
            if game.has_type(c, CardType::Creature) {
                possible.push(c);
            }
        }
    }
    if possible.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(
        game,
        d,
        controller,
        &possible,
        &possible,
        1,
        1,
        "exile a creature card from a graveyard",
    )?;
    let Some(&card) = chosen.first() else {
        return Some(());
    };
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        let src_zcc = game.obj(src).zcc;
        game.obj_mut(card).exiled_with = Some((src, src_zcc));
        let name = game.obj(card).name().to_string();
        game.obj_mut(src).add_info("IMPRINTED", &format!("Imprinted: {name}"));
    }
    Some(())
}
