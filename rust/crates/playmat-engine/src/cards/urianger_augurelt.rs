//! Urianger Augurelt: "Draw Arcanum -- {T}: Look at the top card of your library. You may exile it face down.
//! Play Arcanum -- {T}: Until end of turn, you may play cards exiled with Urianger Augurelt. Spells you cast this way
//! cost {2} less to cast."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("UriangerAugurelt.UriangerAugureltExileEffect", exile_top),
    Handler::as_though("UriangerAugurelt.UriangerAugureltPlayEffect", AsThough::Play(play_from_exile)),
];

/// Looks at the top card of the controller's library and optionally exiles it face down linked to Urianger Augurelt.
fn exile_top(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let Some(card) = game.player(you).library.first().copied() else {
        return Some(());
    };
    game.looked_at.push(crate::state::LookedAt {
        viewer: you,
        source: src,
        zcc,
        bare: true,
        cards: vec![card],
    });
    let message = format!("Exile {} face down?", log::object(game, card));
    if !choose_use(game, d, you, &message)? {
        return Some(());
    }
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        let o = game.obj_mut(card);
        o.face_down = true;
        o.exiled_face_down = true;
        o.exiled_with = Some((src, zcc));
        game.exiled_for_source.push((src, zcc, card));
    }
    Some(())
}

/// Allows playing cards exiled with Urianger Augurelt, reducing the generic cost of spells cast this way by {2}.
fn play_from_exile(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, def: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller {
        return None;
    }
    let o = game.obj(id);
    if o.zone != Zone::Exile {
        return None;
    }
    let zcc = game.obj(cx.source).zcc;
    let linked = game.exiled_for_source.iter().any(|(s, z, c)| *s == cx.source && *z == zcc && *c == id)
        || o.exiled_with == Some((cx.source, zcc));
    if !linked {
        return None;
    }
    if def.is(CardType::Land) {
        return Some(PlayWay::default());
    }
    let mut mana = def.cost.clone();
    mana.generic = mana.generic.saturating_sub(2);
    Some(PlayWay { mana: Some(mana), costs: Vec::new() })
}
