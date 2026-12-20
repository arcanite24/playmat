//! Smirking Spelljacker: "When this creature enters, exile target spell an opponent controls. Whenever this creature
//! attacks, if a card is exiled with it, you may cast the exiled card without paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("SmirkingSpelljacker.SmirkingSpelljackerCondition", has_exiled_card),
    Handler::effect("SmirkingSpelljacker.SmirkingSpelljackerEffect", apply),
];

fn exiled_with_source(game: &Game, src: ObjId) -> Vec<ObjId> {
    let zcc = game.obj(src).zcc;
    let mut out = Vec::new();
    for (s, z, c) in game.exiled_for_source.iter().copied() {
        if s == src && z == zcc && game.obj(c).zone == Zone::Exile && !out.contains(&c) {
            out.push(c);
        }
    }
    for c in game.exile.iter().copied() {
        if game.obj(c).exiled_with == Some((src, zcc)) && !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

fn has_exiled_card(game: &Game, _you: Seat, src: ObjId) -> bool {
    !exiled_with_source(game, src).is_empty()
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let exiled = exiled_with_source(game, src);
    if exiled.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &exiled, &exiled, 1, 1, "")?;
    if chosen.is_empty() {
        return Some(());
    }
    cast_one_for_free_from(game, d, you, src, &Filter::default(), &chosen).then_some(())
}
