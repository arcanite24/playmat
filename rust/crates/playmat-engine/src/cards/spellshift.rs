//! Spellshift: "Counter target instant or sorcery spell. Its controller reveals cards from the top of their library
//! until they reveal an instant or sorcery card. That player may cast that card without paying its mana cost. Then the
//! player shuffles."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Spellshift.SpellshiftEffect", apply)];

/// The countered spell's controller reveals from the top of their library until an instant or sorcery card is revealed,
/// may cast it without paying its mana cost, and then shuffles their library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(Target::Obj(spell_id)) = cx.item.targets.first().and_then(|ts| ts.first()).copied() else {
        return Some(());
    };
    let spell_controller = game
        .stack
        .iter()
        .find(|i| i.card == spell_id)
        .map(|i| i.controller)
        .or_else(|| game.watch.spells.iter().rev().find(|s| s.card == spell_id).map(|s| s.caster))
        .unwrap_or_else(|| game.obj(spell_id).controller);
    if game.player(spell_controller).lost {
        return Some(());
    }
    let library: Vec<ObjId> = game.player(spell_controller).library.clone();
    let mut revealed: Vec<(ObjId, Zone)> = Vec::new();
    let mut to_cast: Option<ObjId> = None;
    for card in library {
        revealed.push((card, Zone::Library));
        if game.has_type(card, CardType::Sorcery) || game.has_type(card, CardType::Instant) {
            to_cast = Some(card);
            break;
        }
    }
    if !revealed.is_empty() {
        let src = cx.source_id();
        let zcc = game.obj(src).zcc;
        game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards: revealed });
    }
    if let Some(card) = to_cast {
        let msg = format!("Cast {} without paying its mana cost?", log::object(game, card));
        if choose_use(game, d, spell_controller, &msg)? {
            cast_allowed_with(game, d, spell_controller, card, true);
            if d.stopped() {
                return None;
            }
        }
    }
    let mut lib = std::mem::take(&mut game.player_mut(spell_controller).library);
    game.rng.shuffle(&mut lib);
    game.player_mut(spell_controller).library = lib;
    Some(())
}
