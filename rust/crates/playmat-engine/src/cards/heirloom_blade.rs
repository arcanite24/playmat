//! Heirloom Blade: "Whenever equipped creature dies, you may reveal cards from the top of your library until you
//! reveal a creature card that shares a creature type with it. Put that card into your hand and the rest on the
//! bottom of your library in a random order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HeirloomBlade.HeirloomBladeEffect", apply)];

/// Reveals from the top of your library until a creature card sharing a creature type with the equipped creature
/// that died is revealed, puts that card into your hand, and puts the rest on the bottom in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(equipped) = cx.obj(0).or_else(|| died_attached(game, cx)) else {
        return Some(());
    };
    let mut revealed = Vec::new();
    let mut other = Vec::new();
    let mut found = None;
    for c in game.player(you).library.clone() {
        revealed.push(c);
        if game.has_type(c, CardType::Creature)
            && super::invasion_of_new_capenna::share_creature_types(game, equipped, c)
        {
            found = Some(c);
            break;
        }
        other.push(c);
    }
    if !revealed.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        let shown = revealed.iter().map(|c| (*c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed { source: cx.source_id(), zcc, paren: false, cards: shown });
    }
    if let Some(card) = found {
        game.move_to(card, Zone::Hand);
    }
    if !other.is_empty() && !put_cards(game, d, you, &other, crate::card::PutCards::BottomRandom) {
        return None;
    }
    Some(())
}

/// Fallback lookup for the object that left the battlefield with this Equipment attached.
fn died_attached(game: &Game, cx: &EffectCx) -> Option<ObjId> {
    let (equip, zcc) = (cx.source_id(), game.obj(cx.source_id()).zcc);
    (0..game.objs.len() as u32)
        .map(ObjId)
        .filter(|o| {
            let c = game.obj(*o);
            c.zone != Zone::Battlefield
                && c.lki_attachments.iter().any(|(a, z)| *a == equip && (*z == zcc || *z + 1 == zcc))
        })
        .min_by_key(|o| {
            let c = game.obj(*o);
            let yard = &game.player(c.owner).graveyard;
            let from_top = yard.iter().rev().position(|g| g == o).unwrap_or(if c.token { 0 } else { usize::MAX });
            (from_top, std::cmp::Reverse(o.0))
        })
}
