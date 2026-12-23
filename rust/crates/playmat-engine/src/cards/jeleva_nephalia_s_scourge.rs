//! Jeleva, Nephalia's Scourge: "Flying. When Jeleva enters, each player exiles the top X cards of their library,
//! where X is the amount of mana spent to cast this spell. Whenever Jeleva attacks, you may cast an instant or
//! sorcery spell from among cards exiled with Jeleva without paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("JelevaNephaliasScourge.JelevaNephaliasScourgeEffect", apply),
    Handler::effect("JelevaNephaliasScourge.JelevaNephaliasCastEffect", attack_cast),
];

fn attack_cast(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let candidates: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|&c| {
            let o = game.obj(c);
            o.zone == Zone::Exile
                && o.exiled_with == Some((src, zcc))
                && (o.def.types.contains(&CardType::Instant) || o.def.types.contains(&CardType::Sorcery))
        })
        .collect();
    if candidates.is_empty() {
        return Some(());
    }
    if !choose_use(
        game,
        d,
        you,
        "Cast an instant or sorcery spell from among cards exiled with this creature without paying its mana cost?",
    )? {
        return Some(());
    }
    let chosen = choose_cards(
        game,
        d,
        you,
        &candidates,
        &candidates,
        0,
        1,
        "instant or sorcery card exiled with Jeleva",
    )?;
    if let Some(&card) = chosen.first() {
        cast_free_face(game, d, you, card);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}

/// Each living player in turn order starting with the controller exiles the top X cards of their library into
/// Jeleva's exile zone, where X is the amount of mana spent to cast Jeleva.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let x = game.obj(src).mana_spent as usize;
    if x == 0 {
        return Some(());
    }
    let seats: Vec<Seat> = (0..game.seats())
        .map(|i| (you + i) % game.seats())
        .filter(|&p| !game.player(p).lost)
        .collect();
    for p in seats {
        let top: Vec<ObjId> = game.player(p).library.iter().take(x).copied().collect();
        for c in top {
            game.move_to(c, Zone::Exile);
            if game.obj(c).zone == Zone::Exile {
                game.obj_mut(c).exiled_with = Some(cx.source);
                game.exiled_for_source.push((cx.source.0, cx.source.1, c));
            }
        }
    }
    Some(())
}
