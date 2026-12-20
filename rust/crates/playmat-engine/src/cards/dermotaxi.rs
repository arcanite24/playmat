//! Dermotaxi: "Imprint: As Dermotaxi enters, exile a creature card from a graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Dermotaxi.DermotaxiImprintEffect", apply)];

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
