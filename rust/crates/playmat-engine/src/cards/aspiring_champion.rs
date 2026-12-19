//! Aspiring Champion: "Ruinous Ascension - When Aspiring Champion deals combat damage to a player, sacrifice it. If
//! you do, reveal cards from the top of your library until you reveal a creature card. Put that card onto the
//! battlefield, then shuffle the rest into your library. If that creature is a Demon, it deals damage equal to its
//! power to each opponent."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AspiringChampion.AspiringChampionEffect", apply)];

/// Sacrifices this creature; if sacrificed, reveals from top until a creature card, puts it onto the battlefield,
/// puts the rest on bottom and shuffles, then if it is a Demon deals damage equal to its power to each opponent.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let me = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let before = game.player(you).sacrificed;
    sacrifice(game, me);
    if game.player(you).sacrificed == before {
        return Some(());
    }
    let library = game.player(you).library.clone();
    let mut revealed = Vec::new();
    let mut hit = None;
    for card in library {
        revealed.push(card);
        if game.obj(card).def.types.contains(&CardType::Creature) {
            hit = Some(card);
            break;
        }
    }
    if !revealed.is_empty() {
        let cards = revealed.iter().map(|c| (*c, game.obj(*c).zone)).collect();
        game.revealed.push(crate::state::Revealed { source: me, zcc: cx.source.1, paren: false, cards });
    }
    if let Some(card) = hit {
        enter_battlefield(game, d, card, you, false);
        if d.stopped() {
            return None;
        }
    }
    let rest: Vec<ObjId> = revealed.into_iter().filter(|c| game.obj(*c).zone == Zone::Library).collect();
    if !rest.is_empty() && !put_cards(game, d, you, &rest, crate::card::PutCards::BottomRandom) {
        return None;
    }
    let mut library = game.player(you).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    let Some(creature) = hit else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield
        || !game.has_subtype(creature, "Demon")
        || game.power_toughness(creature).0 < 1
    {
        return Some(());
    }
    for opp in game.opponents_of(you) {
        let power = game.power_toughness(creature).0;
        if power > 0 {
            deal_damage(game, creature, Target::Player(opp), power, false);
        }
    }
    Some(())
}
