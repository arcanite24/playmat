//! Vault 101: Birthday Party: "II, III - You may put an Aura or Equipment card from your hand or graveyard onto the
//! battlefield. If an Equipment is put onto the battlefield this way, you may attach it to a creature you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Vault101BirthdayParty.Vault101BirthdayPartyEffect", apply)];

/// Optionally puts an Aura or Equipment card from hand or graveyard onto the battlefield; if an Equipment enters
/// this way, optionally attaches it to a creature the controller controls.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let is_aura_or_equip = |game: &Game, c: ObjId| {
        game.has_subtype(c, "Aura") || game.has_subtype(c, "Equipment")
    };
    let mut cards: Vec<ObjId> = game
        .player(you)
        .hand
        .iter()
        .copied()
        .filter(|&c| is_aura_or_equip(game, c))
        .collect();
    cards.extend(
        game.player(you)
            .graveyard
            .iter()
            .copied()
            .filter(|&c| is_aura_or_equip(game, c)),
    );
    if cards.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let Some(&card) = choose_cards(game, d, you, &cards, &cards, 0, 1, &rule)?.first() else {
        return Some(());
    };
    if game.has_subtype(card, "Aura") {
        let fits: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&p| {
                !game.obj(p).phased_out && !game.protected_from(p, card) && can_attach(game, you, card, p)
            })
            .collect();
        if fits.is_empty() {
            return Some(());
        }
        let Some(&to) = choose_cards(game, d, you, &fits, &fits, 1, 1, "")?.first() else {
            return Some(());
        };
        let to_zcc = game.obj(to).zcc;
        game.attach_entering = Some((card, to, to_zcc));
        put_onto_battlefield(game, d, card, you);
        if game.attach_entering.is_some_and(|(a, _, _)| a == card) {
            game.attach_entering = None;
        }
    } else {
        put_onto_battlefield(game, d, card, you);
    }
    if d.stopped() {
        return None;
    }
    if game.obj(card).zone != Zone::Battlefield || !game.has_subtype(card, "Equipment") {
        return Some(());
    }
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            !game.obj(p).phased_out
                && game.obj(p).controller == you
                && game.has_type(p, CardType::Creature)
        })
        .collect();
    if let Some(&to) = choose_cards(game, d, you, &creatures, &creatures, 0, 1, "")?.first() {
        if game.obj(to).zone == Zone::Battlefield {
            let to_zcc = game.obj(to).zcc;
            game.attach_to(card, to, to_zcc);
        }
    }
    Some(())
}

/// Checks whether an Aura enchantment card's spell target filter matches `to`.
fn can_attach(game: &Game, you: Seat, card: ObjId, to: ObjId) -> bool {
    if !game.obj(card).is(CardType::Enchantment) {
        return false;
    }
    game.obj(card).def.spell.targets.iter().any(|t| match t {
        TargetDef::TargetPermanent { filter, .. } => game.filter_matches(filter, you, Some(card), to),
        t => possible_targets(game, you, t, Some(card)).1.contains(&to),
    })
}
