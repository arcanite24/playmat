//! Lukka, Coppercoat Outcast:
//! +1: Exile the top three cards of your library. Creature cards exiled this way gain "You may cast this card from
//!     exile as long as you control a Lukka planeswalker."
//! -2: Exile target creature you control, then reveal cards from the top of your library until you reveal a creature
//!     card with higher mana value. Put that card onto the battlefield and the rest on the bottom of your library in a
//!     random order.
//! -7: Each creature you control deals damage equal to its power to each opponent.

use super::*;
use crate::card::PutCards;

const CAST_HANDLER: &str = "LukkaCoppercoatOutcast.LukkaCoppercoatOutcastCastEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("LukkaCoppercoatOutcast.LukkaCoppercoatOutcastExileEffect", exile_top),
    Handler::as_though("LukkaCoppercoatOutcast.LukkaCoppercoatOutcastCastEffect", AsThough::Play(play_exiled))
        .on_start(point)
        .lasting(),
    Handler::effect("LukkaCoppercoatOutcast.LukkaCoppercoatOutcastPolymorphEffect", polymorph),
    Handler::effect("LukkaCoppercoatOutcast.LukkaCoppercoatOutcastDamageEffect", damage),
];

/// +1: Exile the top three cards of your library; creature cards exiled this way may be cast from exile as long as
/// you control a Lukka planeswalker.
fn exile_top(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = game.player(you).library.iter().take(3).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    let mut exiled_creatures = Vec::new();
    for c in cards {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile && game.has_type(c, CardType::Creature) {
            exiled_creatures.push(c);
        }
    }
    let handler = serde_json::from_value(serde_json::json!(CAST_HANDLER)).ok()?;
    for c in exiled_creatures {
        cx.run_on(
            game,
            d,
            &[EffectDef::CardStatic {
                handler,
                args: Vec::new(),
                effects: Vec::new(),
                filters: Vec::new(),
                abilities: Vec::new(),
            }],
            vec![Target::Obj(c)],
        );
    }
    Some(())
}

/// Records the exiled creature card with its post-exile zone-change count.
fn point(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let mut out = Vec::new();
    if let Some((Target::Obj(card), _)) = cx.targets.first() {
        out.push((Target::Obj(*card), game.obj(*card).zcc));
    }
    Some(out)
}

/// `CAST_FROM_NOT_OWN_HAND_ZONE`: allows casting the exiled creature card as long as you control a Lukka planeswalker.
fn play_exiled(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || face.is(CardType::Land) {
        return None;
    }
    if cx.target_obj(game, 0) != Some(id) || game.obj(id).zone != Zone::Exile {
        return None;
    }
    let has_lukka = game.battlefield.iter().any(|p| {
        game.obj(*p).controller == seat
            && game.has_type(*p, CardType::Planeswalker)
            && game.has_subtype(*p, "Lukka")
    });
    has_lukka.then(PlayWay::default)
}

/// -2: Exile target creature you control, then reveal cards from the top of your library until you reveal a creature
/// card with higher mana value. Put that card onto the battlefield and the rest on the bottom in a random order.
fn polymorph(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let cmc = game.obj(target).def.mana_value();
    game.move_to(target, Zone::Exile);
    let mut revealed = Vec::new();
    let mut found = None;
    let library = game.player(you).library.clone();
    for c in library {
        revealed.push(c);
        if game.has_type(c, CardType::Creature) && game.obj(c).def.mana_value() > cmc {
            found = Some(c);
            break;
        }
    }
    if !revealed.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc,
            paren: false,
            cards: revealed.iter().map(|c| (*c, Zone::Library)).collect(),
        });
    }
    if let Some(c) = found {
        put_onto_battlefield(game, d, c, you);
        if d.stopped() {
            return None;
        }
    }
    let rest: Vec<ObjId> =
        revealed.into_iter().filter(|c| Some(*c) != found && game.obj(*c).zone == Zone::Library).collect();
    if !rest.is_empty() && !put_cards(game, d, you, &rest, PutCards::BottomRandom) {
        return None;
    }
    Some(())
}

/// -7: Each creature you control deals damage equal to its power to each opponent.
fn damage(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|o| game.obj(*o).controller == you && game.has_type(*o, CardType::Creature))
        .collect();
    let opponents: Vec<Seat> = (1..game.seats())
        .map(|k| (you + k) % game.seats())
        .filter(|p| !game.player(*p).lost)
        .collect();
    for perm in creatures {
        for &opp in &opponents {
            let power = game.power_toughness(perm).0;
            if power > 0 {
                deal_damage(game, perm, Target::Player(opp), power, false);
            }
        }
    }
    Some(())
}
