//! Sunfrill Imitator: "Whenever Sunfrill Imitator attacks, you may have it become a copy of another target Dinosaur
//! you control, except its name is Sunfrill Imitator and it has this ability."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "SunfrillImitator.SunfrillImitatorAbility",
        "new AttacksTriggeredAbility(new SunfrillImitatorEffect(), true)",
        any_batch,
    ),
    Handler::effect("SunfrillImitator.SunfrillImitatorEffect", apply),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(of) = cx.obj(0) else { return Some(()) };
    if !cx.source_on_battlefield(game) || game.obj(of).zone != Zone::Battlefield {
        return Some(());
    }
    let src = cx.source_id();
    let original = game.obj(src).printed_def.clone().unwrap_or_else(|| game.obj(src).def.clone());
    let mut copy = (*game.obj(of).copiable()).clone();
    copy.name = "Sunfrill Imitator".into();
    for ab in &original.abilities {
        if !matches!(ab, AbilityDef::SpellAbility) {
            copy.abilities.push(ab.clone());
        }
    }
    let copy = Arc::new(copy);
    let o = game.obj_mut(src);
    if o.printed_def.is_none() {
        o.printed_def = Some(original);
    }
    o.copied_def = Some(copy.clone());
    o.def = copy;
    Some(())
}
