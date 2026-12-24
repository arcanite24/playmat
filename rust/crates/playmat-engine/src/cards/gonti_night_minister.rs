//! Gonti, Night Minister: "Whenever a player casts a spell they don't own, that player creates a Treasure token.
//! Whenever a creature deals combat damage to one of your opponents, its controller looks at the top card of that
//! opponent's library and exiles it face down. They may play that card for as long as it remains exiled. Mana of any
//! type can be spent to cast a spell this way."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "GontiNightMinister.GontiSpellTriggeredAbility",
        "new SpellCastAllTriggeredAbility(new CreateTokenTargetEffect(new TreasureToken()), StaticFilters.FILTER_SPELL_A, false, SetTargetPointer.PLAYER)",
        cast_not_owned,
    ),
    Handler::trigger(
        "GontiNightMinister.GontiTriggeredAbility",
        "new DealsDamageToAPlayerAllTriggeredAbility(new GontiExileEffect(), StaticFilters.FILTER_PERMANENT_CREATURE, false, SetTargetPointer.PERMANENT, true, true, TargetController.OPPONENT)",
        any_batch,
    ),
    Handler::effect("GontiNightMinister.GontiExileEffect", exile_top),
];

fn cast_not_owned(game: &Game, item: &StackItem) -> bool {
    let Some(spell) = item.cast_spell else {
        return false;
    };
    let Some(Target::Player(caster)) = item.targets.first().and_then(|g| g.first().copied()) else {
        return false;
    };
    game.obj(spell).owner != caster
}

fn exile_top(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else {
        return Some(());
    };
    let damager_ctrl = match cx.item.combat_damager {
        Some((id, zcc)) => {
            let o = game.obj(id);
            if o.zone == Zone::Battlefield && o.zcc == zcc {
                o.controller
            } else {
                game.watch
                    .left_battlefield
                    .iter()
                    .rev()
                    .find(|l| l.id == id && l.zcc == zcc)
                    .map_or(cx.controller(), |l| l.controller)
            }
        }
        None => cx.controller(),
    };
    let Some(&top) = game.player(opp).library.first() else {
        return Some(());
    };
    game.move_to(top, Zone::Exile);
    if game.obj(top).zone == Zone::Exile {
        let o = game.obj_mut(top);
        o.exiled_face_down = true;
        o.may_play = Some((damager_ctrl, u32::MAX));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.any_mana = true;
        o.cast_only = false;
    }
    Some(())
}
