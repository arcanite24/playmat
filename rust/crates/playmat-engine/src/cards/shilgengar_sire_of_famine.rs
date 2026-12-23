//! Shilgengar, Sire of Famine: "Sacrifice another creature: Create a Blood token. If you sacrificed an Angel this way,
//! create a number of Blood tokens equal to its toughness instead.
//! {W/B}{W/B}{W/B}, Sacrifice six Blood tokens: Return each creature card from your graveyard to the battlefield with
//! a finality counter on it. Those creatures are Vampires in addition to their other types."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("ShilgengarSireOfFamine.ShilgengarSireOfFamineCondition", sacrificed_angel),
    Handler::effect("ShilgengarSireOfFamine.ShilgengarSireOfFamineEffect", return_with_finality),
];

fn sacrificed_angel(game: &Game, _you: Seat, _source: ObjId) -> bool {
    game.resolving_item
        .as_ref()
        .is_some_and(|item| item.sacrificed.iter().any(|&o| game.has_subtype(o, "Angel")))
}

fn return_with_finality(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| game.obj(c).def.is(CardType::Creature))
        .collect();
    for c in cards {
        if game.obj(c).zone != Zone::Graveyard || game.obj(c).token {
            continue;
        }
        enter_battlefield(game, d, c, you, false);
        if d.stopped() {
            return None;
        }
        if game.obj(c).zone == Zone::Battlefield {
            add_counters_by(game, c, "finality", 1, Some(you));
            let zcc = game.obj(c).zcc;
            game.subtypes_while_there.push((c, zcc, "Vampire".into()));
        }
    }
    Some(())
}
