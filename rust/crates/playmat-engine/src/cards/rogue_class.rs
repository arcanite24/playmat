//! Rogue Class: "Whenever a creature you control deals combat damage to a player, exile the top card of that player's
//! library face down. You may look at it for as long as it remains exiled. Level 2: Creatures you control have menace.
//! Level 3: You may play cards exiled with this Class, and you may spend mana as though it were mana of any color to
//! cast those spells."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("RogueClass.RogueClassExileEffect", exile_top),
    Handler::as_though("RogueClass.RogueClassPlayEffect", AsThough::Play(play_exiled)),
    Handler::as_though("RogueClass.RogueClassManaEffect", AsThough::SpendManaAsAnyColor(mana_for_exiled)),
];

/// Exiles the top card of the damaged player's library face down into Rogue Class's exile zone.
fn exile_top(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else { return Some(()) };
    let Some(card) = game.player(opp).library.first().copied() else { return Some(()) };
    let (src, zcc) = (cx.source_id(), game.obj(cx.source_id()).zcc);
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        let o = game.obj_mut(card);
        o.exiled_with = Some((src, zcc));
        o.exiled_face_down = true;
        o.any_mana = true;
        game.exiled_for_source.push((src, zcc, card));
    }
    Some(())
}

/// Level 3 static: you may play cards exiled with Rogue Class.
fn play_exiled(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.obj(id).zone != Zone::Exile {
        return None;
    }
    let src = game.obj(cx.source);
    if src.zone != Zone::Battlefield || src.class_level < 3 {
        return None;
    }
    let zcc = src.zcc;
    game.exiled_for_source
        .iter()
        .any(|(s, z, c)| *s == cx.source && *z == zcc && *c == id)
        .then(PlayWay::default)
}

/// Level 3 static: you may spend mana as though it were mana of any color to cast spells exiled with Rogue Class.
fn mana_for_exiled(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId) -> bool {
    if seat != cx.controller {
        return false;
    }
    let src = game.obj(cx.source);
    if src.zone != Zone::Battlefield || src.class_level < 3 {
        return false;
    }
    let zcc = src.zcc;
    game.exiled_for_source
        .iter()
        .any(|(s, z, c)| *s == cx.source && *z == zcc && *c == id)
}
