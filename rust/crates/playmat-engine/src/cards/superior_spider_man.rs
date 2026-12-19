//! Superior Spider-Man: "Mind Swap: You may have Superior Spider-Man enter as a copy of any creature card in a
//! graveyard, except his name is Superior Spider-Man and he's a 4/4 Spider Human Hero in addition to his other types.
//! When you do, exile that card."

use super::*;

const EXILE_HANDLER: &str = "SuperiorSpiderMan.SuperiorSpiderManExileEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SuperiorSpiderMan.SuperiorSpiderManCopyEffect", apply),
    Handler::effect(EXILE_HANDLER, exile_card),
];

/// Optionally enters as a copy of a creature card in any graveyard (not targeting), with name "Superior Spider-Man",
/// base power and toughness 4/4, and subtypes Spider, Human, Hero in addition to its other types. Fires a reflexive
/// delayed trigger to exile that card.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let possible: Vec<ObjId> = game
        .players
        .iter()
        .flat_map(|p| p.graveyard.iter().copied())
        .filter(|&c| game.has_type(c, CardType::Creature))
        .collect();
    if possible.is_empty() {
        return Some(());
    }
    let msg = format!("Use effect of {}?", game.obj(src).def.name);
    if !choose_use(game, d, you, &msg)? {
        return Some(());
    }
    let q = Query::Cards { objs: possible.clone(), required: true };
    let copy_from = loop {
        match ask(game, d, you, &q) {
            Answer::Obj(o) if possible.contains(&o) => break o,
            Answer::Obj(_) => {}
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let copy_zcc = game.obj(copy_from).zcc;
    let mut copy = (*game.obj(copy_from).copiable()).clone();
    copy.name = "Superior Spider-Man".into();
    copy.power = 4;
    copy.toughness = 4;
    for sub in ["Spider", "Human", "Hero"] {
        if !copy.subtypes.iter().any(|s| s == sub) {
            copy.subtypes.push(sub.into());
        }
    }
    let copy = Arc::new(copy);
    let o = game.obj_mut(src);
    if o.printed_def.is_none() {
        o.printed_def = Some(o.def.clone());
    }
    o.copied_def = Some(copy.clone());
    o.def = copy;

    let exile_effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": EXILE_HANDLER})).ok()?;
    let delayed = Delayed {
        rule: "Exile that card.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![exile_effect],
        source_zcc: cx.source.1,
        fixed: vec![(copy_from, copy_zcc)],
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    Some(())
}

/// Exiles the copied card from the graveyard if it is still that object there.
fn exile_card(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone == Zone::Graveyard {
        game.move_to(card, Zone::Exile);
    }
    Some(())
}
