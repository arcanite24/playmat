#!/usr/bin/env python3
"""Cards for the Rust engine (docs/rust/Engine.md): reads card classes in Mage.Sets and writes the ones the engine
can express as JSON, one object per card, named after the Java framework classes they use.

    python3 rust/tools/transpile.py [--pool FILE] [--out FILE] [--report FILE]

--pool names the cards to translate, one per line (default: every card in the Pioneer and Standard Career school
decks). A card statement the translator doesn't know makes the card unsupported; --report lists why, per card.
"""
import argparse
import glob
import copy
import json
import os
import re
import sys

import card_handlers
import custom_effects
import custom_triggers

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), '..', '..'))
SETS = os.path.join(ROOT, 'Mage.Sets', 'src', 'mage', 'cards')
SUBTYPES = os.path.join(ROOT, 'Mage', 'src', 'main', 'java', 'mage', 'constants', 'SubType.java')
DEFAULT_OUT = os.path.join(ROOT, 'rust', 'crates', 'playmat-engine', 'cards', 'cards.json')
DEFAULT_FACTS = os.path.join(ROOT, 'rust', 'crates', 'playmat-engine', 'cards', 'facts.json')

BASIC_LANDS = {
    'Plains': 'WhiteManaAbility',
    'Island': 'BlueManaAbility',
    'Swamp': 'BlackManaAbility',
    'Mountain': 'RedManaAbility',
    'Forest': 'GreenManaAbility',
}

# abilities used as X.getInstance() or new X() with no arguments
KEYWORDS = {
    'FlyingAbility', 'ReachAbility', 'HasteAbility', 'VigilanceAbility', 'TrampleAbility', 'FirstStrikeAbility',
    'CantBeCounteredSourceAbility', 'DoubleStrikeAbility', 'LifelinkAbility', 'DeathtouchAbility', 'DefenderAbility', 'MenaceAbility', 'FlashAbility', 'ReboundAbility', 'ParadigmAbility', 'ImproviseAbility', 'DevoidAbility',
    'HexproofAbility', 'ShroudAbility', 'IndestructibleAbility', 'WhiteManaAbility', 'BlueManaAbility', 'BlackManaAbility',
    'RedManaAbility', 'GreenManaAbility', 'ColorlessManaAbility', 'CanBlockOnlyFlyingAbility', 'CantBeBlockedSourceAbility', 'CantBlockAbility', 'DauntAbility',
    'IslandwalkAbility', 'PlainswalkAbility', 'SwampwalkAbility', 'MountainwalkAbility', 'ForestwalkAbility', 'SkulkAbility', 'IntimidateAbility', 'DecayedAbility', 'WitherAbility', 'InfectAbility',
    'FearAbility', 'ShadowAbility', 'HorsemanshipAbility', 'SpaceflightAbility', 'SplitSecondAbility', 'PartnerAbility', 'FlankingAbility', 'BandingAbility', 'PhasingAbility', 'LivingMetalAbility',
    'UmbraArmorAbility', 'CompleatedAbility', 'DamageAsThoughNotBlockedAbility',
    'ConvokeAbility', 'DayboundAbility', 'NightboundAbility', 'AscendAbility',
    'StartYourEnginesAbility', 'StoriedAbility', 'BecomeDayAsEntersAbility',
    # what a creature crews or saddles with (`CrewAbility.getCrewPower`, `SaddleCost.getSaddlePower`)
    'CrewIncreasedPowerAbility', 'CrewSaddleIncreasedPowerAbility', 'CrewWithToughnessAbility',
    'CrewSaddleWithToughnessAbility',
}

def affinity_filter(kind):
    """`AffinityType`'s filter (without "you control"), or None"""
    types = {'ARTIFACTS': [type_pred('ARTIFACT')], 'CREATURES': [type_pred('CREATURE')],
             'ARTIFACT_CREATURES': [type_pred('ARTIFACT'), type_pred('CREATURE')],
             'ENCHANTMENTS': [type_pred('ENCHANTMENT')], 'PLANESWALKERS': [type_pred('PLANESWALKER')],
             'TOKENS': [{'p': 'token', 'v': True}],
             'OUTLAWS': [{'p': 'or', 'xs': [{'p': 'subtype', 's': s} for s in ('Assassin', 'Mercenary', 'Pirate', 'Rogue', 'Warlock')]}]}
    if kind in types:
        return types[kind]
    m = re.search(r'^\s*' + kind + r'\(new FilterControlledPermanent\(SubType\.(\w+),', open(os.path.join(
        ROOT, 'Mage', 'src', 'main', 'java', 'mage', 'constants', 'AffinityType.java')).read(), re.M)
    if m and m.group(1) in subtype_names():
        return [{'p': 'subtype', 's': subtype_names()[m.group(1)]}]
    return None


# landcycling's land card filters (`BasicLandcyclingAbility`, `MountaincyclingAbility`, …)
LANDCYCLING = {'BasicLandcyclingAbility': [{'p': 'type', 't': 'LAND'}, {'p': 'supertype', 's': 'BASIC'}]}
for _land in ('Plains', 'Island', 'Swamp', 'Mountain', 'Forest'):
    LANDCYCLING[_land + 'cyclingAbility'] = [{'p': 'type', 't': 'LAND'}, {'p': 'subtype', 's': _land}]
LANDCYCLING['LandcyclingAbility'] = [{'p': 'type', 't': 'LAND'}]

# effects: class -> its constructor arguments, each (field name, kind); a kind of None means the argument is ignored
# (a text override: rule texts come from the card facts)
EFFECTS = {
    'DamageTargetEffect': [('amount', 'int'), (None, 'string')],
    'DrawCardSourceControllerEffect': [('amount', 'int'), (None, 'bool')],
    'GainLifeEffect': [('amount', 'int'), (None, 'string')],
    'DestroyTargetEffect': [],
    'DestroyEquippedEffect': [],
    'SacrificeEquippedEffect': [],
    'CounterTargetEffect': [],
    'BoostTargetEffect': [('power', 'int'), ('toughness', 'int'), ('duration', 'duration_eoc')],
    'SwitchPowerToughnessSourceEffect': [('duration', 'duration')],
    'SwitchPowerToughnessTargetEffect': [('duration', 'duration')],
    'BoostSourceEffect': [('power', 'int'), ('toughness', 'int'), ('duration', 'duration_eoc'), (None, 'string')],
    'BoostControlledEffect': [('power', 'int'), ('toughness', 'int'), ('duration', 'duration'), ('filter', 'filter'),
                              ('exclude_source', 'bool')],
    'AddCountersSourceEffect': [('counter', 'counter')],
    'AddCountersTargetEffect': [('counter', 'counter')],
    'CreateTokenEffect': [('token', 'token'), ('amount', 'int'), ('tapped', 'bool'), ('attacking', 'bool')],
    'DamageWithPowerFromOneToAnotherTargetEffect': [],
    'GainAbilityAllEffect': [('ability', 'ability'), ('duration', 'duration'), ('filter', 'filter'),
                             ('exclude_source', 'bool')],
    'ConditionalOneShotEffect': [('effect', 'effect'), ('otherwise', 'effect'), ('condition', 'condition'),
                                 (None, 'string')],
    'DamagePlayersEffect': [('amount', 'int'), ('controller', 'target_controller'), (None, 'string')],
    'SacrificeSourceEffect': [],
    'DoIfCostPaid': [('effect', 'effect'), ('cost', 'cost')],
    'GainAbilityControllerEffect': [('ability', 'ability'), (None, 'while_on_battlefield')],
    'GainAbilityControlledEffect': [('ability', 'ability'), ('duration', 'duration'), ('filter', 'filter'),
                                    ('exclude_source', 'bool')],
    'GainAbilityTargetEffect': [('ability', 'ability'), ('duration', 'duration')],
    'GainAbilitySourceEffect': [('ability', 'ability'), ('duration', 'duration_eoc')],
    'LoseAbilityAllEffect': [('ability', 'ability'), ('duration', 'duration'), ('filter', 'filter')],
    'ConditionalContinuousEffect': [('effect', 'effect'), ('condition', 'condition'), (None, 'string')],
    'SetBasePowerToughnessSourceEffect': [('count', 'count')],
    'ExileTargetIfDiesEffect': [],
    'TapSourceUnlessPaysEffect': [('life', 'life_cost')],
    'LoseLifeOpponentsEffect': [('amount', 'int')],
    'LoseLifeSourceControllerEffect': [('amount', 'int'), (None, 'bool')],
    'LoseLifeTargetEffect': [('amount', 'int')],
    'DestroyAllEffect': [('filter', 'filter'), (None, 'bool')],
    'DamageAllEffect': [('amount', 'int'), ('filter', 'filter')],
    'ReturnFromYourGraveyardToBattlefieldAllEffect': [('filter', 'filter')],
    'BoostAllEffect': [('power', 'int'), ('toughness', 'int'), ('duration', 'duration'), ('filter', 'filter'),
                       ('exclude_source', 'bool'), (None, 'string')],
    'AddCountersAllEffect': [('counter', 'counter'), ('filter', 'filter')],
    'ExileTargetEffect': [],
    'ExileAndGainLifeEqualPowerTargetEffect': [],
    'ReturnToHandTargetEffect': [],
    'ReturnToHandSourceEffect': [('battlefield_only', 'bool')],
    'LookLibraryTopCardTargetPlayerEffect': [],
    'ExpressiveIterationEffect': [],
    'ExileGraveyardAllPlayersEffect': [],
    'AddExtraTurnControllerEffect': [('lose_at_end', 'bool')],
    'AddCombatAndMainPhaseEffect': [],
    'ExileSpellEffect': [],
    # enter the first room of a dungeon, or advance to the next (`Game.ventureIntoDungeon`)
    'VentureIntoTheDungeonEffect': [],
    'CipherEffect': [],
    'RemoveUpToAmountCountersEffect': [('amount', 'int')],
    # (first, second): damage to the targets tagged 1 and 2, the ability's first and second targets
    'DamageTargetAndTargetEffect': [('first', 'int'), ('second', 'int')],
    'TapTargetEffect': [],
    'PhaseOutTargetEffect': [],
    'PhaseOutSourceEffect': [],
    'CantAttackAloneSourceEffect': [],
    'CantAttackAloneAttachedEffect': [(None, 'aura')],
    'CantBlockAloneSourceEffect': [],
    'MayTapOrUntapTargetEffect': [],
    'UntapTargetEffect': [(None, 'string')],
    'TapSourceEffect': [(None, 'bool')],
    'CounterUnlessPaysEffect': [('cost', 'cost'), ('exile', 'bool')],
    'DrawDiscardControllerEffect': [('draw', 'int'), ('discard', 'int'), ('optional', 'bool')],
    'DiscardControllerEffect': [('amount', 'int'), (None, 'false')],
    'DiscardCardYouChooseTargetEffect': [('filter', 'filter')],
    'ExileUntilSourceLeavesEffect': [],
    'ExploreTargetEffect': [(None, 'bool')],
    'MillCardsTargetEffect': [('amount', 'int')],
    'CantBeBlockedTargetEffect': [('duration', 'duration')],
    'AttachEffect': [(None, 'outcome'), (None, 'string')],
    'BoostEnchantedEffect': [('power', 'int'), ('toughness', 'int'), (None, 'while_on_battlefield')],
    'GainAbilityAttachedEffect': [('ability', 'ability'), (None, 'aura_or_null'), (None, 'while_on_battlefield_or_custom'), (None, 'string')],
    'CantAttackBlockAttachedEffect': [(None, 'aura')],
    'FightTargetsEffect': [],
    'FightTargetSourceEffect': [],
    'FightEnchantedTargetEffect': [],
    'CantBeBlockedByMoreThanOneAttachedEffect': [(None, 'aura')],
    'CantCastMoreThanOneSpellEffect': [('who', 'target_controller')],
    'CantCastDuringYourTurnEffect': [],
    'CantCastOrActivateOpponentsYourTurnEffect': [],
    # equip abilities that target this cost less (Fervent Champion)
    'ReduceCostEquipTargetSourceEffect': [('amount', 'int')],
    'PermanentsEnterBattlefieldTappedEffect': [('filter', 'filter')],
    'CantGainLifeAllEffect': [],
    'ReturnSourceFromGraveyardToBattlefieldEffect': [('tapped', 'bool'), (None, 'false')],
    'GainPlusOneLifeReplacementEffect': [],
    'ReturnToHandFromBattlefieldAllEffect': [('filter', 'filter')],
    'CantBeCounteredControlledEffect': [('filter', 'filter'), ('duration', 'duration')],
    'DontCauseTriggerEffect': [],
    'SpellsCostIncreasingAllEffect': [('amount', 'int'), ('filter', 'filter'), ('who', 'target_controller')],
    'SetBasePowerToughnessPlusOneSourceEffect': [('amount', 'amount')],
    'LoseLifeOpponentsYouGainLifeLostEffect': [('amount', 'amount'), (None, 'string')],
    'DestroyAllNamedPermanentsEffect': [],
    'WinGameSourceControllerEffect': [],
    'LoseGameSourceControllerEffect': [],
    'AirbendTargetEffect': [],
    'DontUntapInControllersNextUntapStepTargetEffect': [(None, 'string')],
    'DontUntapInControllersNextUntapStepSourceEffect': [],
    'DontUntapAsLongAsSourceTappedEffect': [],
    'DontUntapInControllersUntapStepTargetEffect': [('duration', 'untap_duration'), (None, 'string')],
    # "spells you cast of the filter have …" (the cards outside the battlefield and the spells: `SPELL_GRANTED`)
    'GainAbilityControlledSpellsEffect': [('ability', 'ability'), ('filter', 'filter')],
    # "enchanted creature loses all abilities" (while the Aura is on the battlefield)
    'LoseAllAbilitiesAttachedEffect': [(None, 'aura')],
    # "enchanted creature blocks each combat if able", "all creatures able to block enchanted creature do so"
    'BlocksIfAbleAttachedEffect': [(None, 'while_on_battlefield'), (None, 'aura')],
    'MustBeBlockedByAllAttachedEffect': [(None, 'while_on_battlefield'), (None, 'aura')],
    # "you control enchanted creature/permanent" (layer 2, while the Aura is attached)
    'ControlEnchantedEffect': [(None, 'string')],
    'DontUntapInControllersUntapStepAllEffect': [('duration', 'untap_all_duration'),
                                                 ('controller', 'target_controller'), ('filter', 'filter')],
    'AttacksIfAbleAllEffect': [('filter', 'filter'), (None, 'while_on_battlefield')],
    'LoseCreatureTypeSourceEffect': [('amount', 'amount'), ('less_than', 'int')],
    'PopulateEffect': [(None, 'string')],
    'ProliferateEffect': [(None, 'bool')],
    'BolsterEffect': [('amount', 'amount')],
    'DoubleCountersSourceEffect': [('name', 'counter_type')],
    'DamageCantBePreventedEffect': [('duration', 'duration')],
    'ReturnFromGraveyardToBattlefieldTargetEffect': [('tapped', 'bool')],
    'DiscardTargetEffect': [('amount', 'int'), (None, 'false')],
    'SacrificeEffect': [('filter', 'filter'), ('amount', 'int'), (None, 'string')],
    'SacrificeOpponentsEffect': [('filter', 'filter')],
    'SacrificeAllEffect': [('amount', 'int'), ('filter', 'filter')],
    'GainFlashbackTargetEffect': [],
    'DistributeCountersEffect': [],
    'DamageMultiEffect': [],
    'CaseOfTheUneatenFeastEffect': [],
    'BoostEquippedEffect': [('power', 'int'), ('toughness', 'int')],
    'InfoEffect': [(None, 'string')],
    'BecomesCreatureAttachedEffect': [('token', 'creature_token'), (None, 'string'), (None, 'duration')],
    'PutOnLibraryTargetEffect': [('top', 'bool')],
    'BecomesAllBasicsControlledEffect': [(None, 'duration')],
    'CantAttackBlockUnlessConditionSourceEffect': [('condition', 'condition')],
    'CantBeBlockedByCreaturesSourceEffect': [('filter', 'filter'), ('duration', 'duration')],
    'MayCastTargetCardEffect': [('any_mana', 'cast_adjustment'), (None, 'false')],
    'CantBeBlockedByCreaturesWithLessPowerEffect': [],
    'MillCardsControllerEffect': [('amount', 'int')],
    'ManifestEffect': [('amount', 'amount')],
    'DiscoverEffect': [('amount', 'int'), (None, 'bool')],
    'CombatDamageByToughnessSourceEffect': [('duration', 'duration')],
    'CombatDamageByToughnessControlledEffect': [('filter', 'filter')],
    'DiscardHandControllerEffect': [],
    'DiscardHandTargetEffect': [],
    'AttackIfAbleTargetRandomOpponentSourceEffect': [],
    'CantBeCounteredSourceEffect': [],
    'CantBeCopiedSourceEffect': [],
    # (a static ability in the hand: `rules::discard_card` reads it there)
    'DiscardOntoBattlefieldEffect': [],
    'DamageControllerEffect': [('amount', 'int'), (None, 'string')],
    'DamageAttachedControllerEffect': [('amount', 'amount')],
    'DrawCardTargetEffect': [('amount', 'int')],
    'GetEnergyCountersControllerEffect': [('amount', 'amount')],
    'ScryEffect': [('amount', 'int'), (None, 'bool')],
    'SurveilEffect': [('amount', 'int'), (None, 'bool')],
    'DiscardAndDrawThatManyEffect': [('amount', 'int')],
    # subtypes aren't in the fingerprint and no rule here reads them yet
    'AddCardSubTypeSourceEffect': [(None, 'duration'), (None, 'bool'), ('subtype', 'subtype')],
}

# the abilities `GainAbilityControlledSpellsEffect` can give that the engine reads through `Game::spell_grants`
SPELL_GRANTED = {'ConvokeAbility', 'ImproviseAbility', 'DelveAbility', 'LifelinkAbility', 'DeathtouchAbility',
                 'CascadeAbility', 'RippleAbility'}

COUNTS = {'CreaturesYouControlCount.PLURAL': 'creatures_you_control',
          'CreaturesYouControlCount.SINGULAR': 'creatures_you_control',
          'LandsYouControlCount.instance': 'lands_you_control', 'ManaSpentToCastCount.instance': 'mana_spent',
          'UnlicensedHearseValue.instance': 'exiled_with_source', 'ArtifactYouControlCount.instance': 'artifacts_you_control',
          'ControllerLifeCount.instance': 'controller_life'}
PUT_CARDS = {'HAND', 'GRAVEYARD', 'BATTLEFIELD', 'BATTLEFIELD_TAPPED', 'EXILED', 'TOP_ANY', 'BOTTOM_ANY', 'BOTTOM_RANDOM',
             'SHUFFLE'}

# classes a card file declares for itself, written by hand as the engine classes that do the same
# a card's own continuous effect class that is several of the engine's statics, in order, in its static ability
CUSTOM_STATIC_EFFECTS = {
    # "has defender, and loses all other abilities": it loses its abilities, then the Aura gives it defender
    'StasisFieldEffect': lambda: [{'class': 'LoseAllAbilitiesAttachedEffect'},
                                  {'class': 'GainAbilityAttachedEffect', 'ability': {'class': 'DefenderAbility'}}],
}

CUSTOM = {
    # Archangel of Tithes: the attack tax while it's untapped, the block tax while it's attacking
    'ArchangelOfTithesPayManaToAttackAllEffect': lambda: {'class': 'CantAttackYouUnlessPayAllEffect', 'cost': '{1}',
                                                          'planeswalkers': True,
                                                          'condition': {'c': 'source_tapped_is', 'v': False}},
    'ArchangelOfTithesPayManaToBlockAllEffect': lambda: {'class': 'CantBlockUnlessPayManaAllEffect', 'cost': '{1}',
                                                         'condition': {'c': 'source_attacking'}},
    # "enchanted creature loses all abilities and is a green and white Citizen creature with base power and toughness
    # 1/1 named Legitimate Businessperson"
    'WitnessProtectionEffect': lambda: {'class': 'BecomesCreatureAttachedEffect', 'lose': 'ALL',
                                        'named': 'Legitimate Businessperson',
                                        'token': {'abilities': [], 'colors': ['W', 'G'], 'name': '', 'power': 1,
                                                  'subtypes': ['Citizen'], 'toughness': 1, 'types': ['CREATURE']}},
    # "enchanted creature (permanent) ... loses all abilities": the Aura's source's attached permanent
    # (`removeAllAbilities`), as `LoseAllAbilitiesAttachedEffect` (Duskmourn's Domination, Tamiyo's Compleation)
    'DuskmournsDominationEffect': lambda: {'class': 'LoseAllAbilitiesAttachedEffect'},
    'TamiyosCompleationLoseAbilitiesEffect': lambda: {'class': 'LoseAllAbilitiesAttachedEffect'},
    # "enchanted creature loses all abilities and is a black Skeleton creature with base power and toughness 1/1"
    # (Witness Protection's effect without the name)
    'EatenByPiranhasEffect': lambda: {'class': 'BecomesCreatureAttachedEffect', 'lose': 'ALL',
                                      'token': {'abilities': [], 'colors': ['B'], 'name': '', 'power': 1,
                                                'subtypes': ['Skeleton'], 'toughness': 1, 'types': ['CREATURE']}},
    'PithingNeedleEffect': lambda: {'class': 'PithingNeedleEffect'},
    # Hold for Ransom's: the enchanted creature has "{7}: Hold for Ransom's controller sacrifices it and draws a card.
    # Activate only as a sorcery." (its effect a handler finding the Aura, the `afterGain` target pointer)
    'HoldForRansomGainEffect': lambda: {
        'class': 'GainAbilityAttachedEffect',
        'ability': {'class': 'ActivateAsSorceryActivatedAbility', 'cost': [{'class': 'ManaCost', 'cost': '{7}'}],
                    'effects': [{'class': 'CardEffect', 'handler': 'HoldForRansom.HoldForRansomSacrificeEffect'}],
                    'targets': [],
                    'rule': "{7}: {this}'s controller sacrifices it and draws a card. Activate only as a sorcery."}},
    # Warmonger's Chariot: "as long as equipped creature has defender, it can attack as though it didn't have
    # defender" (`AsThoughEffectType.ATTACK` for the equipped creature: the engine's attack check reads it as an
    # ability, as for `CanAttackAsThoughItDidntHaveDefenderSourceEffect`)
    'WarmongersChariotEffect': lambda: {'class': 'GainAbilityAttachedEffect',
                                        'ability': {'class': 'CanAttackAsThoughNoDefenderAbility'}},
    # GainAbilityWithAttachmentEffect inner effects and custom subclasses
    'NinjasKunaiEffect': lambda: {'class': 'DamageTargetFromAttachedEffect', 'amount': 3},
    'BlazingTorchEffect': lambda: {'class': 'DamageTargetFromAttachedEffect', 'amount': 2},
    'TrustyBoomerangEffect': lambda: {'class': 'ReturnAttachedToHandEffect'},
    'RazorBoomerangEffect': lambda: {'class': 'Effects', 'effects': [
        {'class': 'DamageTargetFromAttachedEffect', 'amount': 1},
        {'class': 'ReturnAttachedToHandEffect'},
    ]},
    'ToralfsHammerEffect': lambda: {'class': 'Effects', 'effects': [
        {'class': 'DamageTargetFromAttachedEffect', 'amount': 3},
        {'class': 'ReturnAttachedToHandEffect'},
    ]},
    'SpareDaggerEffect': lambda: {
        'class': 'GainAbilityAttachedEffect',
        'with_attachment': True,
        'ability': {
            'class': 'TriggeredAbility', 'java': 'AttacksTriggeredAbility',
            'on': {'e': 'attacks'}, 'optional': False,
            'effects': [{
                'class': 'DoWhenCostPaid',
                'cost': [{'class': 'SacrificeAttachmentCost'}],
                'message': 'Sacrifice {this}?',
                'rule': 'This creature deals 1 damage to any target.',
                'targets': [{'class': 'TargetAnyTarget'}],
                'effects': [{'class': 'DamageTargetEffect', 'amount': 1}],
            }],
        },
    },
    'SunfireTorchEffect': lambda: {
        'class': 'GainAbilityAttachedEffect',
        'with_attachment': True,
        'ability': {
            'class': 'TriggeredAbility', 'java': 'AttacksTriggeredAbility',
            'on': {'e': 'attacks'}, 'optional': False,
            'effects': [{
                'class': 'DoWhenCostPaid',
                'cost': [{'class': 'SacrificeAttachmentCost'}],
                'message': 'Sacrifice {this}?',
                'rule': 'this creature deals 2 damage to any target.',
                'targets': [{'class': 'TargetAnyTarget'}],
                'effects': [{'class': 'DamageTargetEffect', 'amount': 2}],
            }],
        },
    },
    'TrickstersTalismanEffect': lambda: {
        'class': 'GainAbilityAttachedEffect',
        'with_attachment': True,
        'ability': {
            'class': 'TriggeredAbility', 'java': 'DealsCombatDamageToAPlayerTriggeredAbility',
            'on': {'e': 'combat_damage_to_player'}, 'optional': False, 'set_target_pointer': False,
            'effects': [{
                'class': 'DoIfCostPaid',
                'effect': {'class': 'CreateTokenCopySourceEffect', 'number': 1, 'tapped': False},
                'cost': [{'class': 'SacrificeAttachmentCost'}],
                'optional': True,
            }],
        },
    },
    # "untap this land during each other player's untap step": the framework's (Urban Burgeoning's copy of it)
    'UrbanBurgeoningUntapEffect': lambda: {'class': 'UntapSourceDuringEachOtherPlayersUntapStepEffect'},
    # "and loses all abilities": the creature the Aura is attached to (`getPermanentSourceAttachedToIfItStillExists`)
    'MysticSubdualEffect': lambda: {'class': 'LoseAllAbilitiesAttachedEffect'},
    # Stop Cold's "enchanted permanent loses all abilities" (the source's attached permanent, `removeAllAbilities`)
    'StopColdEffect': lambda: {'class': 'LoseAllAbilitiesAttachedEffect'},
    # Lier, Disciple of the Drowned: "spells can't be countered" (`COUNTER` of any spell), and each instant and
    # sorcery card in your graveyard has flashback for its mana cost
    'LierDiscipleOfTheDrownedCounteredEffect': lambda: {'class': 'CantBeCounteredAllEffect'},
    # Banefire: "if X is 5 or more, this spell can't be countered" (`COUNTER` of this spell while the spell's X is
    # 5 or more, `testCondition`: a card condition)
    'BanefireCantCounterEffect': lambda: {'class': 'ConditionalContinuousEffect',
                                          'effect': {'class': 'CantBeCounteredSourceEffect'},
                                          'condition': {'c': 'card', 'handler': 'Banefire.testCondition'}},
    'LierDiscipleOfTheDrownedFlashbackEffect': lambda: {'class': 'GraveyardFlashbackEffect',
                                                        'filter': [{'p': 'or', 'xs': [{'p': 'type', 't': 'INSTANT'}, {'p': 'type', 't': 'SORCERY'}]}]},
    # Frozen in Ice's "enchanted creature loses all abilities" (the same, `removeAllAbilities` of the attached one)
    'FrozenInIceAbilityEffect': lambda: {'class': 'LoseAllAbilitiesAttachedEffect'},
    # (players in range: both, in a duel)
    'SorcerousSpyglassActivationEffect': lambda: {'class': 'PithingNeedleEffect'},
    'PhyrexianRevokerEffect2': lambda: {'class': 'PhyrexianRevokerEffect'},
    # "creatures can't attack you or planeswalkers you control unless their controller pays {X} for each of those
    # creatures, where X is the number of enchantments you control" (no cost while there are none)
    'SphereOfSafetyPayManaToAttackAllEffect': lambda: {
        'class': 'CantAttackYouUnlessPayAllEffect', 'cost': '{X}', 'planeswalkers': True,
        'generic': {'v': 'permanents', 'filter': [{'p': 'type', 't': 'ENCHANTMENT'}, {'p': 'controller', 'who': 'you'}]}},
    # cards' own rule-modifying effects: where spells can't be cast from, what can't enter from graveyards
    # "you may spend mana as though it were mana of any color" (for planeswalker spells)
    'ChromaticOrreryEffect': lambda: {'class': 'SpendManaAsAnyColorEffect'},
    'OathOfNissaSpendAnyManaEffect': lambda: {'class': 'SpendManaAsAnyColorEffect', 'spells_only': True,
                                              'filter': [{'p': 'type', 't': 'PLANESWALKER'}]},
    # "you can spend mana of any type to cast creature spells" (read as any color: a {C} symbol still takes colorless)
    # (and the abilities of a creature card: `applies(objectId)` is what's paid for, its unearth too)
    'VizierOfTheMenagerieManaEffect': lambda: {'class': 'SpendManaAsAnyColorEffect', 'spells_only': True,
                                               'sources': True, 'filter': [{'p': 'type', 't': 'CREATURE'}]},
    'GrafdiggersCageEffect': lambda: {'class': 'CardsCantEnterEffect', 'filter': [{'p': 'type', 't': 'CREATURE'}],
                                      'library': True},
    'GrafdiggersCageEffect2': lambda: {'class': 'CantCastFromZonesEffect', 'who': 'any',
                                       'zones': ['graveyard', 'library']},
    'KunorosHoundOfAthreosEnterEffect': lambda: {'class': 'CardsCantEnterEffect',
                                                 'filter': [{'p': 'type', 't': 'CREATURE'}]},
    'KunorosHoundOfAthreosCastEffect': lambda: {'class': 'CantCastFromZonesEffect', 'who': 'any', 'zones': ['graveyard']},
    'SoullessJailerEnterEffect': lambda: {'class': 'CardsCantEnterEffect', 'filter': [{'p': 'permanent_card'}]},
    'SoullessJailerCastEffect': lambda: {'class': 'CantCastFromZonesEffect', 'who': 'any',
                                         'zones': ['graveyard', 'exile'],
                                         'filter': [{'p': 'not', 'x': {'p': 'type', 't': 'CREATURE'}}]},
    'DivineVisitationEffect': lambda: {'class': 'ReplaceCreatureTokensEffect', 'token': token('AngelVigilanceToken')},
    # "if one or more artifact tokens would be created under your control, that many 5/5 red Dragon creature tokens
    # with flying are created instead"
    'DraconicVisitorEffect': lambda: {'class': 'ReplaceCreatureTokensEffect', 'token': token('Dragon55Token'),
                                      'artifacts': True},
    # "if a red source you control would deal damage to an opponent or a permanent an opponent controls, it deals that
    # much damage plus 2 instead"
    'TorbranThaneOfRedFellEffect': lambda: {'class': 'ModifyDamageEffect', 'to_opponent': True, 'plus': 2,
                                            'source': [{'p': 'color', 'c': 'R'}, {'p': 'controller', 'who': 'you'}]},
    # "a source you control ... plus the number of fire counters on this enchantment"
    'FatedFirepowerEffect': lambda: {'class': 'ModifyDamageEffect', 'to_opponent': True, 'plus_counters': 'fire',
                                     'source': [{'p': 'controller', 'who': 'you'}]},
    'BioengineeredFutureEffect': lambda: {'class': 'EntersWithCountersAllEffect', 'filter': [CREATURE, YOU],
                                          'counter': {'name': '+1/+1', 'amount': 1}, 'per_land_entered': True},
    'LegionLoyalistCantBeBlockedByTokensEffect': lambda: {
        'class': 'CantBeBlockedByAllEffect', 'filter': [CREATURE, YOU], 'blockers': [{'p': 'token', 'v': True}]},
    'SilenceEffect': lambda: {'class': 'OpponentsCantCastThisTurnEffect'},
    'ContainmentPriestReplacementEffect': lambda: {'class': 'ExileUncastCreaturesEffect'},
    'OjerTaqDeepestFoundationTriplingEffect': lambda: {'class': 'CreateTwiceThatManyTokensEffect', 'times': 3,
                                                       'creatures_only': True},
    'TheGreatHengeCostReductionEffect': lambda: {
        'class': 'SpellCostReductionForEachSourceEffect', 'per': 1,
        'amount': {'v': 'greatest_power', 'filter': [{'p': 'type', 't': 'CREATURE'}, {'p': 'controller', 'who': 'you'}]}},
    # "the next spell you cast this turn can't be countered" (started by `AddContinuousEffectToGame`)
    'MistriseCantBeCounteredEffect': lambda: {'class': 'NextSpellCantBeCounteredEffect'},
    'TheoristsProxyEffect': lambda: {'class': 'NextSpellCantBeCounteredEffect'},
    'DrannithMagistrateEffect': lambda: {'class': 'CantCastFromZonesEffect', 'who': 'opponent', 'not_hand': True},
    'AshesOfTheAbhorrentEffect': lambda: {'class': 'CantCastFromZonesEffect', 'who': 'any', 'zones': ['graveyard'],
                                          'activations': True},
    'DeafeningSilenceEffect': lambda: {'class': 'CantCastMoreThanOneSpellEffect', 'who': 'any', 'noncreature': True},
    'EmryLurkerOfTheLochPlayEffect': lambda: {'class': 'MayCastTargetFromGraveyardThisTurnEffect'},
    'PrismaticEndingEffect': lambda: {'class': 'PrismaticEndingEffect'},
    'BladeOfTheBloodchiefEffect': lambda: {'class': 'BladeOfTheBloodchiefEffect'},
    'EdificeOfAuthorityEffect': lambda: {'class': 'EdificeOfAuthorityEffect'},
    'BountyOfTheLuxaEffect': lambda: {'class': 'BountyOfTheLuxaEffect'},
    'BelieveEffect': lambda: {'class': 'BelieveEffect'},
    'NissasEncouragementEffect': lambda: {'class': 'NissasEncouragementEffect'},
    'HazoretsFavorSacrificeEffect': lambda: {'class': 'SacrificeTargetNextEndStepEffect'},
    'AidFromTheCowlEffect': lambda: {'class': 'AidFromTheCowlEffect'},
    'NissaNaturesArtisanEffect': lambda: {'class': 'NissaNaturesArtisanEffect'},
    'OraclesVaultFreeEffect': lambda: {'class': 'OraclesVaultFreeEffect'},
    'MerchantsDockhandEffect': lambda: {'class': 'MerchantsDockhandEffect'},
    'TreasureKeeperEffect': lambda: {'class': 'TreasureKeeperEffect'},
    'ShiftingWoodlandCopyEffect': lambda: {'class': 'ShiftingWoodlandCopyEffect'},
    'EmrakulThePromisedEndGainControlEffect': lambda: {'class': 'EmrakulThePromisedEndGainControlEffect'},
    'GemstoneCavernsAbility': lambda: {'class': 'GemstoneCavernsAbility', 'java': 'GemstoneCavernsAbility'},
    'UginsLabyrinthExileEffect': lambda: {'class': 'UginsLabyrinthExileEffect'},
    'UginsLabyrinthReturnEffect': lambda: {'class': 'UginsLabyrinthReturnEffect'},
    'RelicOfProgenitusEffect': lambda: {'class': 'RelicOfProgenitusEffect'},
    'KetramoseTriggeredAbility': lambda: {'class': 'TriggeredAbility', 'java': 'KetramoseTriggeredAbility', 'optional': False,
                                          'on': {'e': 'exiled_from_graveyard_or_battlefield_batch'},
                                          'effects': [{'class': 'DrawCardSourceControllerEffect', 'amount': 1},
                                                      {'class': 'LoseLifeSourceControllerEffect', 'amount': 1}]},
    # Frontier Siege's Khans: "at the beginning of each of your main phases, add {G}{G}"
    'FrontierSiegeKhansTriggeredAbility': lambda: {
        'class': 'TriggeredAbility', 'java': 'FrontierSiegeKhansTriggeredAbility', 'optional': False,
        'on': {'e': 'or', 'ts': [{'e': 'step_begins', 'step': 'main1', 'who': 'you'},
                                 {'e': 'step_begins', 'step': 'main2', 'who': 'you'}]},
        'effects': [{'class': 'BasicManaEffect', 'colored': [0, 0, 0, 0, 2], 'colorless': 0}]},
    'ExtinctionEventEffect': lambda: {'class': 'ExtinctionEventEffect'},
    'FumigateEffect': lambda: {'class': 'FumigateEffect'},
    # "enters with a +1/+1 counter on it for each Zombie card in your graveyard"
    # +1/+1 for each other creature named Relentless Rats (any controller's)
    'RelentlessRatsEffect': lambda: {'class': 'BoostSourceEffect', 'duration': 'WhileOnBattlefield',
                                     'power': {'v': 'plus', 'n': -1, 'of': {'v': 'permanents', 'filter': [
                                         {'p': 'type', 't': 'CREATURE'}, {'p': 'name', 'n': 'Relentless Rats'}]}},
                                     'toughness': {'v': 'plus', 'n': -1, 'of': {'v': 'permanents', 'filter': [
                                         {'p': 'type', 't': 'CREATURE'}, {'p': 'name', 'n': 'Relentless Rats'}]}}},
    'DiregrafColossusEffect': lambda: {'class': 'AddCountersSourceEffect', 'counter': {'name': '+1/+1', 'amount': 1},
                                       'amount': {'v': 'cards_in_graveyard', 'filter': [{'p': 'subtype', 's': 'Zombie'}]}},
    'GarrukCurseBreakerEffect': lambda: {'class': 'GarrukCurseBreakerEffect'},
    'PinnacleStarcageExileEffect': lambda: {'class': 'PinnacleStarcageExileEffect'},
    # a quest counter on it, then a reflexive trigger
    'EarthbenderAscensionEffect': lambda: {
        'class': 'AddCounterSourceReflexiveEffect', 'counter': {'name': 'quest', 'amount': 1},
        'rule': 'When you do, if it has four or more quest counters on it, put a +1/+1 counter on target creature '
                'you control. It gains trample until end of turn.',
        'condition': {'c': 'source_counter', 'name': 'quest', 'n': 4},
        'targets': [{'class': 'TargetPermanent', 'filter': [{'p': 'type', 't': 'CREATURE'}, {'p': 'controller', 'who': 'you'}]}],
        'effects': [{'class': 'AddCountersTargetEffect', 'counter': {'name': '+1/+1', 'amount': 1}},
                    {'class': 'GainAbilityTargetEffect', 'ability': {'class': 'TrampleAbility'}, 'duration': 'EndOfTurn'}]},
    'PinnacleStarcageTokenEffect': lambda: {'class': 'PinnacleStarcageTokenEffect', 'token': token('RobotToken')},
    # combat damage can't be prevented: the engine prevents no damage
    'QuestingBeastPreventionEffect': lambda: {'class': 'DamageCantBePreventedEffect', 'duration': 'WhileOnBattlefield'},
    'FrenziedBalothEffect': lambda: {'class': 'DamageCantBePreventedEffect', 'duration': 'WhileOnBattlefield'},
    'BoomerangBasicsEffect': lambda: {'class': 'BoomerangBasicsEffect'},
    'MagebaneLizardEffect': lambda: {'class': 'MagebaneLizardEffect'},
    'NarsetParterOfVeilsEffect': lambda: {'class': 'NarsetParterOfVeilsEffect'},
    # each opponent can cast spells only any time they could cast a sorcery
    'TeferiTimeRavelerReplacementEffect': lambda: {'class': 'TeferiTimeRavelerEffect'},
    # return target legendary creature card to the battlefield with haste; exile it at the next end step
    'GoryosVengeanceEffect': lambda: {'class': 'GoryosVengeanceEffect'},
    # reveal the top ten; a card of each card type into the hand, the rest on the bottom in a random order
    'AtraxaGrandUnifierEffect': lambda: {'class': 'AtraxaGrandUnifierEffect'},
    'ScreamingNemesisEffect': lambda: {'class': 'ScreamingNemesisEffect'},
    'GraveyardTrespasserEffect': lambda: {'class': 'GraveyardTrespasserEffect'},
    'MightformHarmonizerEffect': lambda: {'class': 'MightformHarmonizerEffect'},
    'GhostVacuumEffect': lambda: {'class': 'GhostVacuumEffect'},
    'ReflectionOfKikiJikiEffect': lambda: {'class': 'ReflectionOfKikiJikiEffect'},
    'QuantumRiddlerReplacementEffect': lambda: {'class': 'QuantumRiddlerReplacementEffect'},
    'TheScarabGodExileEffect': lambda: {'class': 'TheScarabGodExileEffect'},
    'ArtistsTalentEffect': lambda: {'class': 'ArtistsTalentEffect'},
    'LeylineOfTheVoidEffect': lambda: {'class': 'LeylineOfTheVoidEffect'},
    'ValgavothTerrorEaterReplacementEffect': lambda: {'class': 'ValgavothTerrorEaterReplacementEffect'},
    'LairOfTheHydraEffect': lambda: {'class': 'LairOfTheHydraEffect'},
    'LeylineOfTheGuildpactEffect': lambda: {'class': 'LeylineOfTheGuildpactEffect'},
    'MaraudingRaptorEffect': lambda: {'class': 'MaraudingRaptorEffect'},
    'ValgavothTerrorEaterPlayEffect': lambda: {'class': 'ValgavothTerrorEaterPlayEffect'},
    # play lands and cast spells from the top of your library, spells for life equal to their mana value
    'BolassCitadelPlayTheTopCardEffect': lambda: {'class': 'PlayFromTopOfLibraryEffect', 'filter': [], 'pay_life': True},
    'TishanasTidebinderEffect': lambda: {'class': 'TishanasTidebinderEffect'},
    'CruelclawsHeistEffect': lambda: {'class': 'CruelclawsHeistEffect'},
    'LaughingJasperFlintEffect': lambda: {'class': 'LaughingJasperFlintEffect'},
    'RagavanNimblePilfererEffect': lambda: {'class': 'RagavanNimblePilfererEffect'},
    'SearingBlazeEffect': lambda: {'class': 'SearingBlazeEffect'},
    'RangerCaptainOfEosEffect': lambda: {'class': 'RangerCaptainOfEosEffect'},
    'TideShaperEffect': lambda: {'class': 'TideShaperEffect'},
    'AetherVialEffect': lambda: {'class': 'AetherVialEffect'},
    'SearingBlazeTarget': lambda: {'class': 'TargetPermanent', 'filter': [{'p': 'type', 't': 'CREATURE'},
                                                                          {'p': 'controlled_by_first_target'}]},
    'UnholyAnnexDrainEffect': lambda: {'class': 'UnholyAnnexDrainEffect'},
    'BecomePreparedSourceEffect': lambda: {'class': 'BecomePreparedSourceEffect'},
    'EsperOriginsEffect': lambda: {'class': 'EsperOriginsEffect'},
    'SummonEsperMaduinEffect': lambda: {'class': 'SummonEsperMaduinEffect'},
    'PetrifiedHamletCostEffect': lambda: {'class': 'PetrifiedHamletCostEffect'},
    'RottenmouthViperCostReductionEffect': lambda: {'class': 'RottenmouthViperCostReductionEffect'},
    'CacheGrabEffect': lambda: {'class': 'CacheGrabEffect', 'token': token('FoodToken')},
    'ScavengersTalentEffect': lambda: {'class': 'ScavengersTalentEffect'},
    'GhaltaPrimalHungerCostReductionEffect': lambda: {
        'class': 'SpellCostReductionForEachSourceEffect', 'per': 1,
        'amount': {'v': 'total_power', 'filter': [{'p': 'type', 't': 'CREATURE'}, {'p': 'controller', 'who': 'you'}]}},
    'OldGrowthTrollReturnEffect': lambda: {'class': 'OldGrowthTrollReturnEffect', 'token': token('TrollWarriorToken')},
    'AcademicDisputeEffect': lambda: {'class': 'AcademicDisputeEffect'},
    'LearnEffect': lambda: {'class': 'LearnEffect'},
    'AvenInterrupterEffect': lambda: {'class': 'AvenInterrupterEffect'},
    'CavernOfSoulsCantCounterEffect': lambda: {'class': 'CavernOfSoulsCantCounterEffect'},
    'GiadaFontOfHopeEntersBattlefieldEffect': lambda: {'class': 'GiadaFontOfHopeEntersBattlefieldEffect'},
    'SpellQuellerEntersEffect': lambda: {'class': 'SpellQuellerEntersEffect'},
    'ChandraTorchOfDefianceEffect': lambda: {'class': 'ChandraTorchOfDefianceEffect'},
    'SpellQuellerLeavesEffect': lambda: {'class': 'SpellQuellerLeavesEffect'},
    'ReturnSourceToHandNextEndStepEffect': lambda: {'class': 'ReturnSourceToHandNextEndStepEffect'},
    'MultiversalPassagePassageEffect': lambda: {'class': 'MultiversalPassagePassageEffect'},
    'LivelyDirgeEffect': lambda: {'class': 'LivelyDirgeEffect'},
    'EtchingOfKumanoReplacementEffect': lambda: {'class': 'EtchingOfKumanoReplacementEffect'},
    'ExileSagaAndReturnTransformedEffect': lambda: {'class': 'ExileSagaAndReturnTransformedEffect'},
    'TenaciousUnderdogEffect': lambda: {'class': 'TenaciousUnderdogEffect'},
    'NowhereToRunHexproofEffect': lambda: {'class': 'NowhereToRunHexproofEffect'},
    'NowhereToRunWardEffect': lambda: {'class': 'NowhereToRunWardEffect'},
    'EvolvedSleeperClericEffect': lambda: {'class': 'EvolvedSleeperClericEffect'},
    'EvolvedSleeperPhyrexianEffect': lambda: {'class': 'EvolvedSleeperPhyrexianEffect'},
    'GraveyardGluttonEffect': lambda: {'class': 'GraveyardTrespasserEffect'},
    # exile up to one target card from a graveyard; a creature card: create a Clue
    'RavenEagleEffect': lambda: {'class': 'RavenEagleEffect', 'then': {
        'class': 'CreateTokenEffect', 'token': token('ClueArtifactToken'), 'amount': 1}},
    # a 2/2 Cadet that gains haste until end of turn
    'StingerquillCharmEffect': lambda: {'class': 'CreateTokenEffect', 'token': token('CadetToken'), 'amount': 1,
                                        'haste_until_end_of_turn': True},
    'ProphesiedEndEffect': lambda: {'class': 'ProphesiedEndEffect'},
    'SoulGuideLanternEffect': lambda: {'class': 'SoulGuideLanternEffect'},
    'IngrisStingerquillEffect': lambda: {'class': 'IngrisStingerquillEffect'},
    'GevScaledScorchEntersEffect': lambda: {'class': 'GevScaledScorchEntersEffect'},
    'CantStayAwayEffect': lambda: {'class': 'CantStayAwayEffect'},
    'ClarionConquerorEffect': lambda: {'class': 'ClarionConquerorEffect'},
    'SunspineLynxEffect': lambda: {'class': 'SunspineLynxEffect'},
    'LovestruckBeastEffect': lambda: {'class': 'LovestruckBeastEffect'},
    'BloodletterOfAclazotzEffect': lambda: {'class': 'BloodletterOfAclazotzEffect'},
    # two 1/1 Spirits that gain haste until end of turn
    'SokenzanCrucibleOfDefianceEffect': lambda: {'class': 'CreateTokenEffect', 'token': token('SpiritToken'), 'amount': 2,
                                                 'haste_until_end_of_turn': True},
    'StrategicBetrayalEffect': lambda: {'class': 'StrategicBetrayalEffect'},
    'InvokeDespairEffect': lambda: {'class': 'InvokeDespairEffect'},
    'ChartACourseEffect': lambda: {'class': 'ChartACourseEffect'},
    'TemporaryLockdownEffect': lambda: {'class': 'TemporaryLockdownEffect'},
    'FeedTheSwarmEffect': lambda: {'class': 'FeedTheSwarmEffect'},
    'RedcapMeleeEffect': lambda: {'class': 'RedcapMeleeEffect'},
    'BecomesMonarchSourceEffect': lambda: {'class': 'BecomesMonarchSourceEffect'},
    'BecomesMonarchTargetEffect': lambda: {'class': 'BecomesMonarchTargetEffect'},
    'TakeTheInitiativeEffect': lambda: {'class': 'TakeTheInitiativeEffect'},
    'TheRingTemptsYouEffect': lambda: {'class': 'TheRingTemptsYouEffect'},
    'ClashEffect': lambda: {'class': 'ClashEffect'},
    'SkipDrawStepEffect': lambda: {'class': 'SkipDrawStepEffect'},
    'GoadAttachedEffect': lambda: {'class': 'GoadAttachedEffect'},
    'RamThroughEffect': lambda: {'class': 'RamThroughEffect'},
    'CullingRitualEffect': lambda: {'class': 'CullingRitualEffect'},
    'PlayWithFireEffect': lambda: {'class': 'PlayWithFireEffect'},
    # destroy target creature with mana value 2 or less (4 or less with revolt)
    # the target card in a graveyard goes to its owner's hand
    'FabledPassageSearchForLandEffect': lambda: {'class': 'FabledPassageSearchForLandEffect',
                                                 'filter': [LAND, {'p': 'supertype', 's': 'BASIC'}]},
    'FabledPassageUntapLandEffect': lambda: {'class': 'FabledPassageUntapLandEffect'},
    'FloodpitsDrownerEffect': lambda: {'class': 'FloodpitsDrownerEffect'},
    'ElvenPassageSearchForLandEffect': lambda: {'class': 'ElvenPassageEffect'},
    'RighteousValkyrieEffect': lambda: {'class': 'RighteousValkyrieEffect'},
    # look at the top seven, put up to X artifact and/or creature cards with mana value 3 or less onto the battlefield
    'KaylasReconstructionEffect': lambda: {
        'class': 'LookLibraryAndPickControllerEffect', 'look': 7, 'pick': 0, 'pick_x': True, 'up_to': True,
        'filter': [{'p': 'or', 'xs': [type_pred('ARTIFACT'), type_pred('CREATURE')]},
                   {'p': 'mv', 'cmp': 'FEWER_THAN', 'n': 4}],
        'picked': 'BATTLEFIELD', 'looked': 'BOTTOM_RANDOM'},
    'MagmaticHellkiteEffect': lambda: {'class': 'MagmaticHellkiteEffect'},
    'KothTheGeomancerEffect': lambda: {'class': 'KothTheGeomancerEffect'},
    'TheWanderingEmperorEffect': lambda: {'class': 'TheWanderingEmperorEffect'},
    'ValleyFlamecallerEffect': lambda: {'class': 'ValleyFlamecallerEffect'},
    'SoulScarMageDamageReplacementEffect': lambda: {'class': 'SoulScarMageDamageReplacementEffect'},
    'LoseGainEffect': lambda: {'class': 'LoseGainEffect'},
    'ScavengingOozeEffect': lambda: {'class': 'ScavengingOozeEffect'},
    'ReturnFromGraveyardToHandTargetEffect': lambda: {'class': 'ReturnToHandTargetEffect'},
    'FatalPushEffect': lambda: {'class': 'DestroyTargetIfManaValueEffect', 'n': 2, 'revolt_n': 4},
    # create a 2/2 Robot token tapped and attacking; sacrifice it at end of combat
    'KavaronHarrierEffect': lambda: {'class': 'CreateTokenEffect', 'token': token('RobotToken'), 'amount': 1,
                                     'tapped_and_attacking': True, 'sacrifice_at_end_of_combat': True},
    # whenever another creature you control enters (the "controlled" filter adds "you control")
    'EntersBattlefieldControlledTriggeredAbility': None,
    # whenever one or more opponents are dealt noncombat damage, creatures you control get +1/+0 until end of turn
    # "whenever a player casts a spell with mana value 3 or less, this deals 2 damage to that player"
    'EidolonOfTheGreatRevelTriggeredAbility': lambda: {
        'class': 'TriggeredAbility', 'java': 'EidolonOfTheGreatRevelTriggeredAbility',
        'on': {'e': 'spell_cast', 'filter': [{'p': 'mv', 'cmp': 'OR_LESS', 'n': 3}], 'who': 'any'},
        'effects': [{'class': 'DamageTargetEffect', 'amount': 2}], 'set_target_pointer_player': True},
    # "whenever a creature an opponent controls dies, that player loses 2 life"
    'MassacreWurmTriggeredAbility': lambda: {
        'class': 'TriggeredAbility', 'java': 'MassacreWurmTriggeredAbility',
        'on': {'e': 'dies_all', 'filter': [CREATURE, {'p': 'controller', 'who': 'opponent'}]},
        'effects': [{'class': 'LoseLifeTargetEffect', 'amount': 2}], 'set_target_pointer_player': True},
    # whenever another creature you control enters or dies, if its power is greater than this one's, put a +1/+1
    # counter on this
    # "whenever another creature dies, or a creature card is put into a graveyard from anywhere other than the
    # battlefield, or a creature card leaves your graveyard, this deals 1 damage to each opponent"
    'SyrKonradTheGrimTriggeredAbility': lambda: {
        'class': 'TriggeredAbility', 'java': 'SyrKonradTheGrimTriggeredAbility', 'on': {'e': 'syr_konrad'},
        'effects': [{'class': 'DamagePlayersEffect', 'amount': 1, 'controller': 'opponent'}]},
    # a card of a kind leaving your graveyard (one `ZONE_CHANGE` each, the card you own): Along the Crooked Way's
    # creature card amasses Goblins 1, Murktide Regent's instant or sorcery card puts a +1/+1 counter on it
    # (Kishla Skimmer, verified, keeps its trigger handler)
    'AlongTheCrookedWayTriggeredAbility': lambda: {
        'class': 'TriggeredAbility', 'java': 'AlongTheCrookedWayTriggeredAbility',
        'on': {'e': 'card_leaves_your_graveyard', 'filter': [CREATURE]},
        'effects': [{'class': 'AmassEffect', 'amount': 1, 'subtype': 'Goblin', 'token': token('GoblinArmyToken')}]},
    'MurktideRegentTriggeredAbility': lambda: {
        'class': 'TriggeredAbility', 'java': 'MurktideRegentTriggeredAbility',
        'on': {'e': 'card_leaves_your_graveyard',
               'filter': [{'p': 'or', 'xs': [{'p': 'type', 't': 'INSTANT'}, {'p': 'type', 't': 'SORCERY'}]}]},
        'effects': [{'class': 'AddCountersSourceEffect', 'counter': {'name': '+1/+1', 'amount': 1}}]},
    # "whenever a source deals damage to you, remove a filibuster counter from this" (each `DAMAGED_PLAYER`)
    'AzorsElocutorsTriggeredAbility': lambda: {
        'class': 'TriggeredAbility', 'java': 'AzorsElocutorsTriggeredAbility',
        'on': {'e': 'damaged_permanent', 'of': 'to_you_any'},
        'effects': [{'class': 'RemoveCounterSourceEffect', 'counter': {'name': 'filibuster', 'amount': 1}}]},
    # Vanquisher's Banner: "whenever you cast a creature spell of the chosen type, draw a card"
    'DrawCardIfCreatureTypeAbility': lambda: {
        'class': 'TriggeredAbility', 'java': 'DrawCardIfCreatureTypeAbility',
        'on': {'e': 'spell_cast', 'filter': [CREATURE, {'p': 'chosen_subtype', 'v': True}], 'who': 'you'},
        'effects': [{'class': 'DrawCardSourceControllerEffect', 'amount': 1}]},
    # Scholar of the Lost Trove: "you may cast target instant, sorcery, or artifact card from your graveyard without
    # paying its mana cost. If an instant or sorcery spell cast this way would be put into your graveyard, exile it
    # instead" (asked "Cast X?"; an artifact spell resolves onto the battlefield)
    'ScholarOfTheLostTroveEffect': lambda: {'class': 'MayCastTargetCardEffect', 'any_mana': False, 'free': True,
                                            'then_exile': True},
    # Curiosity: "whenever enchanted creature deals damage to an opponent, you may draw a card" (each `DAMAGED_PLAYER`)
    'CuriosityAbility': lambda: {
        'class': 'TriggeredAbility', 'java': 'CuriosityAbility',
        'on': {'e': 'attached_deals_damage_to_player', 'only_combat': False, 'who': 'opponent'},
        'effects': [{'class': 'DrawCardSourceControllerEffect', 'amount': 1}], 'optional': True},
    # "whenever an opponent is dealt damage by a red instant or sorcery spell you control or by a red planeswalker
    # you control, return this from your graveyard to your hand"
    'ChandrasPhoenixTriggeredAbility': lambda: {
        'class': 'TriggeredAbility', 'java': 'ChandrasPhoenixTriggeredAbility', 'on': {'e': 'chandras_phoenix'},
        'effects': [{'class': 'ReturnToHandSourceEffect', 'battlefield_only': False}]},
    'PeltCollectorTriggeredAbility': lambda: {
        'class': 'TriggeredAbility', 'java': 'PeltCollectorTriggeredAbility', 'on': {'e': 'pelt_collector'},
        'effects': [{'class': 'AddCountersSourceEffect', 'counter': {'name': '+1/+1', 'amount': 1}}]},
    # when this dies, if it was a creature, return it to the battlefield; it's an enchantment
    'EnduringGlimmerTriggeredAbility': lambda: {
        'class': 'TriggeredAbility', 'java': 'EnduringGlimmerTriggeredAbility', 'on': {'e': 'dies_if_creature'},
        'effects': [{'class': 'EnduringGlimmerReturnEffect'}]},
    'ExileTargetForSourceEffect': lambda: {'class': 'ExileTargetForSourceEffect'},
    'EliteSpellbinderEffect': lambda: {'class': 'EliteSpellbinderEffect'},
    'KitesailFreebooterExileEffect': lambda: {'class': 'KitesailFreebooterExileEffect', 'filter': [
        {'p': 'not', 'x': {'p': 'type', 't': 'LAND'}}, {'p': 'not', 'x': {'p': 'type', 't': 'CREATURE'}}]},
    'WanShiTongLibrarianTriggeredAbility': lambda: {
        'class': 'TriggeredAbility', 'java': 'WanShiTongLibrarianTriggeredAbility', 'on': {'e': 'opponent_searches_library'},
        'effects': [{'class': 'AddCountersSourceEffect', 'counter': {'name': '+1/+1', 'amount': 1}},
                    {'class': 'DrawCardSourceControllerEffect', 'amount': 1}]},
    # "that player" (the opponent who searched, a duel's one opponent) loses 10 life, then sacrifices a creature
    'ObNixilisUnshackledTriggeredAbility': lambda: {
        'class': 'TriggeredAbility', 'java': 'ObNixilisUnshackledTriggeredAbility', 'on': {'e': 'opponent_searches_library'},
        'effects': [{'class': 'LoseLifeOpponentsEffect', 'amount': 10},
                    {'class': 'SacrificeOpponentsEffect', 'filter': [{'p': 'type', 't': 'CREATURE'}], 'amount': 1}]},
    'SurrakElusiveHunterTriggeredAbility': lambda: {
        'class': 'TriggeredAbility', 'java': 'SurrakElusiveHunterTriggeredAbility', 'on': {'e': 'surrak_targeted'},
        'effects': [{'class': 'DrawCardSourceControllerEffect', 'amount': 1}]},
    # for each opponent, a 1/1 Human tapped and attacking them
    'EnlightenedConfidantEffect': lambda: {'class': 'EnlightenedConfidantEffect'},
    'KraulHarpoonerEffect': lambda: {'class': 'KraulHarpoonerEffect'},
    'GreasefangOkibaBossEffect': lambda: {'class': 'GreasefangOkibaBossEffect'},
    'WeatheredRunestoneEffect': lambda: {'class': 'WeatheredRunestoneEffect'},
    'WeatheredRunestoneEffect2': lambda: {'class': 'WeatheredRunestoneEffect2'},
    'DauntlessBodyguardGainAbilityEffect': lambda: {'class': 'ChosenCreatureGainsAbilityEffect',
                                                    'ability': {'class': 'IndestructibleAbility'}},
    # "create an X/X green Phyrexian Horror creature token, where X is {this}'s loyalty" (Nissa, Ascended Animist)
    'NissaAscendedAnimistEffect': lambda: {'class': 'CreateXXTokenEffect', 'token': token('PhyrexianHorrorGreenToken'),
                                           'amount': {'v': 'source_counters', 'counter': 'loyalty'}},
    'SharkTyphoonCastEffect': lambda: {'class': 'CreateXXTokenEffect', 'token': token('SharkToken'), 'amount': {'v': 'x'}},
    'SharkTyphoonCycleEffect': lambda: {'class': 'CreateXXTokenEffect', 'token': token('SharkToken'), 'amount': {'v': 'x'}},
    'AdelineResplendentCatharEffect': lambda: {'class': 'CreateTokenEffect', 'token': token('HumanToken'), 'amount': 1,
                                               'tapped_and_attacking': True},
    # "whenever you gain life for the first time during each of your turns, create a 1/1 white Cat"
    'CatCollectorTriggeredAbility': lambda: {
        'class': 'TriggeredAbility', 'java': 'CatCollectorTriggeredAbility', 'on': {'e': 'you_gain_life_first_time'},
        'trigger_condition': {'c': 'my_turn'}, 'optional': False,
        'effects': [{'class': 'CreateTokenEffect', 'token': token('Cat11Token'), 'amount': 1}]},
    # "whenever you put one or more +1/+1 counters on this creature, draw a card. This ability triggers only once each turn."
    'ExemplarOfLightTriggeredAbility': lambda: {
        'class': 'TriggeredAbility', 'java': 'ExemplarOfLightTriggeredAbility',
        'on': {'e': 'counters_added_source', 'counter': '+1/+1'}, 'optional': False, 'limit_per_turn': 1,
        'effects': [{'class': 'DrawCardSourceControllerEffect', 'amount': 1}]},
    # "when there are four or more page counters on this, exile it. If you do, you gain 4 life."
    'MazemindTomeTriggeredAbility': lambda: {
        'class': 'TriggeredAbility', 'java': 'MazemindTomeTriggeredAbility',
        'on': {'e': 'source_counters_at_least', 'counter': 'page', 'n': 4}, 'optional': False,
        'effects': [{'class': 'DoIfCostPaid', 'effect': {'class': 'GainLifeEffect', 'amount': 4},
                     'cost': [{'class': 'ExileSourceCost'}], 'optional': False}]},
    # Nine Lives: "when there are nine or more incarnation counters on {this}, exile it." (a state trigger)
    'NineLivesStateTriggeredAbility': lambda: {
        'class': 'TriggeredAbility', 'java': 'NineLivesStateTriggeredAbility',
        'on': {'e': 'source_counters_at_least', 'counter': 'incarnation', 'n': 9}, 'optional': False,
        'effects': [{'class': 'CardEffect', 'handler': 'ExileSourceEffect'}]},
    # "if this land isn't a creature, it becomes a 2/4 Wizard creature with 'Whenever you cast an instant or sorcery
    # spell, this creature gets +1/+0 until end of turn.' It's still a land."
    'GreatHallOfTheBiblioplexEffect': lambda: {'class': 'GreatHallOfTheBiblioplexEffect', 'token': {
        'name': '', 'types': ['CREATURE'], 'colors': [], 'subtypes': ['Wizard'], 'power': 2, 'toughness': 4,
        'abilities': [{'class': 'TriggeredAbility', 'on': {'e': 'spell_cast', 'who': 'you', 'filter': [
            {'p': 'or', 'xs': [type_pred('INSTANT'), type_pred('SORCERY')]}]}, 'optional': False,
            'effects': [{'class': 'BoostSourceEffect', 'power': 1, 'toughness': 0, 'duration': 'EndOfTurn'}],
            'rule': 'Whenever you cast an instant or sorcery spell, {this} gets +1/+0 until end of turn.'}]}},
    'LilianaDreadhordeGeneralEffect': lambda: {'class': 'LilianaDreadhordeGeneralEffect'},
    'TwinflameTyrantEffect': lambda: {'class': 'TwinflameTyrantEffect'},
    'WitchsOvenEffect': lambda: {'class': 'WitchsOvenEffect', 'token': token('FoodToken')},
    'OathOfTeferiLoyaltyEffect': lambda: {'class': 'LoyaltyAbilitiesTwiceEffect'},
    # "whenever you tap a Swamp for mana, add an additional {B}"
    'CryptGhastTriggeredAbility': lambda: {
        'class': 'TapForManaAllTriggeredManaAbility', 'java': 'CryptGhastTriggeredAbility',
        'filter': [{'p': 'subtype', 's': 'Swamp'}, YOU], 'color': 'B',
        'rule': 'Whenever you tap a Swamp for mana, add an additional {B}.'},
    # "whenever you tap a permanent for {C}, add an additional {C}" (what the tapping made has {C})
    'ForsakenMonumentTriggeredManaAbility': lambda: {
        'class': 'TapForManaAllTriggeredManaAbility', 'java': 'ForsakenMonumentTriggeredManaAbility',
        'filter': [], 'color': 'C', 'colorless_made': True,
        'rule': 'Whenever you tap a permanent for {C}, add an additional {C}.'},
    # Nissa, Who Shakes the World: the same for a Forest and {G}
    'NissaWhoShakesTheWorldTriggeredAbility': lambda: {
        'class': 'TapForManaAllTriggeredManaAbility', 'java': 'NissaWhoShakesTheWorldTriggeredAbility',
        'filter': [{'p': 'subtype', 's': 'Forest'}, YOU], 'color': 'G',
        'rule': 'Whenever you tap a Forest for mana, add an additional {G}.'},
    # Groundchuck & Dirtbag: "whenever you tap a land for mana, add {G}"
    'GroundchuckAndDirtbagTriggeredAbility': lambda: {
        'class': 'TapForManaAllTriggeredManaAbility', 'java': 'GroundchuckAndDirtbagTriggeredAbility',
        'filter': [{'p': 'type', 't': 'LAND'}, YOU], 'color': 'G',
        'rule': 'Whenever you tap a land for mana, add {G}.'},
    # "you may cast this card from your graveyard" (`MayCastFromGraveyardSourceAbility`, its own mana cost): its
    # `MayCastFromGraveyardEffect` as a static handler that works from the graveyard (Hundred-Battle Veteran)
    'MayCastFromGraveyardSourceAbility': lambda: {
        'class': 'SimpleStaticAbility', 'java': 'MayCastFromGraveyardSourceAbility',
        'effects': [{'class': 'CardStatic', 'handler': 'MayCastFromGraveyardEffect'}],
        'rule': 'You may cast this card from your graveyard.'},
    # Paranormal Analyst: "whenever you manifest dread, put a card you put into your graveyard this way into your
    # hand" (`MANIFESTED_DREAD`, its pointer at the cards that went to the graveyard)
    'ParanormalAnalystTriggeredAbility': lambda: {
        'class': 'TriggeredAbility', 'java': 'ParanormalAnalystTriggeredAbility', 'on': {'e': 'you_manifest_dread'},
        'effects': [{'class': 'CardEffect', 'handler': 'ParanormalAnalyst.ParanormalAnalystEffect'}],
        'optional': False, 'rule': 'Whenever you manifest dread, put a card you put into your graveyard this way '
                                   'into your hand.'},
    'MasterOfBarbsTriggeredAbility': lambda: {
        'class': 'DamagedOpponentsNoncombatTriggeredAbility', 'java': 'MasterOfBarbsTriggeredAbility',
        'effects': [{'class': 'BoostControlledEffect', 'power': 1, 'toughness': 0, 'duration': 'EndOfTurn',
                     'filter': [CREATURE], 'exclude_source': False}]},
}

# abilities with arguments: class -> (field name, kind) per argument; optional trailing arguments may be left out
ABILITIES = {
    'EntersBattlefieldTriggeredAbility': [('effect', 'effect'), ('optional', 'bool')],
    'EntersBattlefieldUntappedTriggeredAbility': [('effect', 'effect'), ('optional', 'bool')],
    'ScryOrSurveilTriggeredAbility': [('effect', 'effect'), ('optional', 'bool')],
    'CastSourceTriggeredAbility': [('effect', 'effect'), ('optional', 'bool')],
    'CrewsVehicleSourceTriggeredAbility': [('effect', 'effect')],
    'BecomesTappedSourceTriggeredAbility': [('effect', 'effect'), ('optional', 'bool')],
    'AttacksTriggeredAbility': [('effect', 'effect'), ('optional', 'bool'), (None, 'string')],
    'SimpleStaticAbility': [('effect', 'effect')],
    'AsEntersBattlefieldAbility': [('effect', 'effect'), (None, 'string')],
    # (its rule text: Traxos's "{this} enters tapped and doesn't untap during your untap step.")
    'EntersBattlefieldTappedAbility': [(None, 'string')],
    'SkipUntapOptionalAbility': [],
    'KickerAbility': [('cost', 'cost_text')],
    'BuybackAbility': [('cost', 'cost_text')],
    'BlightAbility': [('amount', 'int')],
    # "as an additional cost to cast this spell, you may behold a <subtype>" (the spell is then kicked)
    'BeholdAbility': [('subtype', 'subtype')],
    'FlashbackAbility': [(None, 'this'), ('cost', 'mana_costs')],
    'HarmonizeAbility': [(None, 'this'), ('cost', 'cost_text')],
    'EscapeAbility': [(None, 'this'), ('cost', 'cost_text'), ('exile', 'int')],
    'EscapesWithAbility': [('counters', 'int')],
    'SpectacleAbility': [(None, 'this'), ('cost', 'mana_costs')],
    'SurgeAbility': [(None, 'this'), ('cost', 'cost_text')],
    'PayMoreToCastAsThoughtItHadFlashAbility': [(None, 'this'), ('cost', 'mana_costs')],
    'ToxicAbility': [('amount', 'int')],
    # cast for the cleave cost instead, with the effect without the bracketed words
    'CleaveAbility': [(None, 'this'), ('effect', 'effect'), ('cost', 'cost_text')],
    'WarpAbility': [(None, 'this'), ('cost', 'cost_text')],
    # enters with an effect applied, if the condition holds (a replacement effect, not a trigger)
    'EntersBattlefieldAbility': [('effect', 'effect'), ('condition', 'condition'), (None, 'string'), (None, 'string')],
    'EntersBattlefieldAllTriggeredAbility': [('effect', 'effect'), ('filter', 'filter'), ('optional', 'bool')],
    'LandfallAbility': [('effect', 'effect'), ('optional', 'bool')],
    'DiesSourceTriggeredAbility': [('effect', 'effect'), ('optional', 'bool')],
    'PutIntoGraveFromBattlefieldSourceTriggeredAbility': [('effect', 'effect'), ('optional', 'bool')],
    'PutIntoGraveFromLibrarySourceTriggeredAbility': [('effect', 'effect'), ('optional', 'bool')],
    'PutIntoGraveFromAnywhereSourceTriggeredAbility': [('effect', 'effect'), ('optional', 'bool')],
    'ActivateAsSorceryActivatedAbility': [('effect', 'effect'), ('cost', 'cost')],
    'SimpleActivatedAbility': [('effect', 'effect'), ('cost', 'cost')],
    # once each game, for its mana cost less the turn this entered
    'PowerUpAbility': [('effect', 'effect'), ('cost', 'cost')],
    'ProwessAbility': [],
    'EntersPreparedAbility': [],
    # the step triggers take a TargetController first; the shorter overloads mean "your" (filled in by `ability`)
    'BeginningOfUpkeepTriggeredAbility': [('controller', 'step_controller'), ('effect', 'effect'),
                                          ('optional', 'bool')],
    'BeginningOfCombatTriggeredAbility': [('controller', 'step_controller'), ('effect', 'effect'),
                                          ('optional', 'bool')],
    'BeginningOfEndStepTriggeredAbility': [('controller', 'step_controller'), ('effect', 'effect'),
                                           ('optional', 'bool'), ('condition', 'condition')],
    'BeginningOfDrawTriggeredAbility': [('controller', 'step_controller'), ('effect', 'effect'), ('optional', 'bool')],
    'BeginningOfPostcombatMainTriggeredAbility': [('controller', 'step_controller'), ('effect', 'effect'), ('optional', 'bool')],
    'BeginningOfSecondMainTriggeredAbility': [('controller', 'step_controller'), ('effect', 'effect'), ('optional', 'bool')],
    'BeginningOfFirstMainTriggeredAbility': [('controller', 'step_controller'), ('effect', 'effect'), ('optional', 'bool')],
    'BecomesDayOrNightTriggeredAbility': [('effect', 'effect')],
    'GainLifeControllerTriggeredAbility': [('effect', 'effect'), ('optional', 'bool'), (None, 'bool'),
                                           (None, 'false')],
    'GainLifeFirstTimeTriggeredAbility': [('effect', 'effect')],
    'DealsCombatDamageToAPlayerTriggeredAbility': [('effect', 'effect'), ('optional', 'bool'),
                                                   ('set_target_pointer', 'bool')],
    'EntersBattlefieldOrDiesSourceTriggeredAbility': [('effect', 'effect'), ('optional', 'bool'), (None, 'bool')],
    'EntersBattlefieldOrAttacksSourceTriggeredAbility': [('effect', 'effect'), ('optional', 'bool')],
    'TransformsOrEntersTriggeredAbility': [('effect', 'effect'), ('optional', 'bool')],
    'TransformIntoSourceTriggeredAbility': [('effect', 'effect'), ('optional', 'bool'), (None, 'bool')],
    'DiesThisOrAnotherTriggeredAbility': [('effect', 'effect'), ('optional', 'bool'), ('filter', 'filter')],
    'SpellCastControllerTriggeredAbility': [('effect', 'effect'), ('filter', 'filter'), ('optional', 'bool'),
                                            (None, 'no_pointer')],
    'UnlockThisDoorTriggeredAbility': [('effect', 'effect'), ('optional', 'bool'), ('left', 'bool')],
    'TurnedFaceUpSourceTriggeredAbility': [('effect', 'effect'), ('set_target_pointer', 'bool'), ('optional', 'bool')],
    'EntersBattlefieldOrTurnedFaceUpTriggeredAbility': [('effect', 'effect'), ('optional', 'bool')],
    'TurnedFaceUpAllTriggeredAbility': [('effect', 'effect'), ('filter', 'filter'), ('set_target_pointer', 'bool')],
    'MutatesSourceTriggeredAbility': [('effect', 'effect'), ('optional', 'bool')],
}

COLOR_LETTERS = {'White': 'W', 'Blue': 'U', 'Black': 'B', 'Red': 'R', 'Green': 'G'}

STEP_TRIGGERS = {'BeginningOfUpkeepTriggeredAbility': 'upkeep', 'BeginningOfCombatTriggeredAbility': 'combat',
                 'BeginningOfEndStepTriggeredAbility': 'end', 'BeginningOfDrawTriggeredAbility': 'draw',
                 'BeginningOfPostcombatMainTriggeredAbility': 'main2',
                 # the second main phase of the turn: the postcombat one, as the engine's turns have one combat
                 'BeginningOfSecondMainTriggeredAbility': 'main2',
                 'BeginningOfFirstMainTriggeredAbility': 'main1', 'BeginningOfPreCombatMainTriggeredAbility': 'main1'}


def triggered(a):
    """A Java triggered-ability class, as read from its constructor, as the engine's one `TriggeredAbility`: what it
    triggers on, then the rest"""
    cls = a['class']
    if cls in STEP_TRIGGERS:
        on = {'e': 'step_begins', 'step': STEP_TRIGGERS[cls], 'who': a.pop('controller')}
    elif cls == 'UnlockThisDoorTriggeredAbility':
        on = {'e': 'door_unlocked', 'left': a.pop('left')}
    elif cls == 'ProwessAbility':
        on = {'e': 'spell_cast', 'filter': [{'p': 'not', 'x': CREATURE}], 'who': 'you'}
        a['effects'] = [{'class': 'BoostSourceEffect', 'power': 1, 'toughness': 1, 'duration': 'EndOfTurn'}]
        # a granted one (Wizard's Staff's "equipped creature has prowess") reads as its own `getRule`
        a.setdefault('rule', 'Prowess <i>(Whenever you cast a noncreature spell, this creature gets +1/+1 until end'
                             ' of turn.)</i>')
    elif cls == 'LandfallAbility':
        on = {'e': 'enters_all', 'filter': [LAND, YOU]}
        # Koth's effect looks at the land that entered
        if any(e.get('class') == 'KothTheGeomancerEffect' for e in a.get('effects', [])):
            a['set_target_pointer'] = True
    elif cls == 'EntersBattlefieldAllTriggeredAbility':
        on = {'e': 'enters_all', 'filter': a.pop('filter')}
    elif cls == 'TurnedFaceUpAllTriggeredAbility':
        on = {'e': 'turned_face_up_all', 'filter': a.pop('filter')}
    elif cls == 'DiesThisOrAnotherTriggeredAbility':
        # `checkTrigger`: the source itself triggers it whatever the filter says ("this or another"), unless
        # `setApplyFilterOnSource(true)` (Basri's Lieutenant: `ability`)
        on = {'e': 'dies_all', 'filter': a.pop('filter', [CREATURE]), 'include_self': True, 'this_unfiltered': True}
    elif cls == 'SpellCastControllerTriggeredAbility':
        on = {'e': 'spell_cast', 'filter': a.pop('filter'), 'who': 'you'}
    elif cls in SIMPLE_TRIGGERS:
        on = {'e': SIMPLE_TRIGGERS[cls]}
    elif cls == 'PutIntoGraveFromLibrarySourceTriggeredAbility':
        # "when this card is put into your graveyard from your library": it triggers from the graveyard
        on = {'e': 'put_into_graveyard_source', 'from': 'library'}
    elif cls == 'PutIntoGraveFromAnywhereSourceTriggeredAbility':
        on = {'e': 'put_into_graveyard_source'}
    else:
        return a
    out = {'class': 'TriggeredAbility', 'java': a.pop('java', cls), 'on': on}
    out.update((k, v) for k, v in a.items() if k != 'class')
    return out


SIMPLE_TRIGGERS = {'EntersBattlefieldTriggeredAbility': 'enters', 'EntersBattlefieldUntappedTriggeredAbility': 'enters_untapped',
                   'ScryOrSurveilTriggeredAbility': 'you_scry_or_surveil', 'CrewsVehicleSourceTriggeredAbility': 'crews_vehicle',
                   'BecomesTappedSourceTriggeredAbility': 'becomes_tapped', 'CastSourceTriggeredAbility': 'cast_this', 'AttacksTriggeredAbility': 'attacks',
                   'DiesSourceTriggeredAbility': 'dies', 'PutIntoGraveFromBattlefieldSourceTriggeredAbility': 'dies',
                   'EntersBattlefieldOrDiesSourceTriggeredAbility':
                   'enters_or_dies', 'EntersBattlefieldOrAttacksSourceTriggeredAbility': 'enters_or_attacks',
                   'TransformsOrEntersTriggeredAbility': 'transforms_or_enters',
                   'TransformIntoSourceTriggeredAbility': 'transforms_into',
                   'GainLifeControllerTriggeredAbility': 'you_gain_life',
                   'BecomesDayOrNightTriggeredAbility': 'day_night_changes',
                   'GainLifeFirstTimeTriggeredAbility': 'you_gain_life_first_time',
                   'DealsCombatDamageToAPlayerTriggeredAbility': 'combat_damage_to_player',
                   'DamagedOpponentsNoncombatTriggeredAbility': 'opponents_dealt_noncombat_damage',
                   'TurnedFaceUpSourceTriggeredAbility': 'turned_face_up',
                   'MutatesSourceTriggeredAbility': 'mutates',
                   'EntersBattlefieldOrTurnedFaceUpTriggeredAbility': 'enters_or_turned_face_up'}

# the triggers an `OrTriggeredAbility` may combine: those whose events the engine checks with `Game::triggers` alone
# (nothing after it looks at which trigger it was)
OR_PARTS = {'enters', 'attacks', 'dies', 'spell_cast', 'step_begins', 'becomes_target_of_spell', 'land_played',
            'combat_damage_to_player', 'enters_all', 'blocks', 'becomes_blocked', 'discards', 'cast_this', 'dies_all',
            'attacks_attached', 'transforms_into', 'sacrificed', 'expend', 'draws_nth', 'turned_face_up_all',
            'cycled', 'becomes_tapped', 'becomes_tapped_all', 'becomes_tapped_attached', 'dealt_damage_attached',
            'you_gain_life', 'attacks_or_blocks', 'becomes_monstrous', 'play_card', 'one_or_more_milled', 'creature_connives'}

TARGET_CONTROLLERS = {'TargetController.YOU': 'you', 'TargetController.NEXT': 'any', 'TargetController.ANY': 'any',
                      'TargetController.OPPONENT': 'opponent', 'TargetController.TEAM': 'you'}

COUNTERS = {'CounterType.FINALITY': 'finality', 'CounterType.ENLIGHTENED': 'enlightened', 'CounterType.FLYING': 'flying', 'CounterType.DEATHTOUCH': 'deathtouch',
            'CounterType.LIFELINK': 'lifelink', 'CounterType.TRAMPLE': 'trample', 'CounterType.FIRST_STRIKE': 'first strike',
            'CounterType.DOUBLE_STRIKE': 'double strike', 'CounterType.MENACE': 'menace', 'CounterType.VIGILANCE': 'vigilance',
            'CounterType.REACH': 'reach', 'CounterType.HEXPROOF': 'hexproof', 'CounterType.HASTE': 'haste',
            'CounterType.P1P1': '+1/+1', 'CounterType.P2P2': '+2/+2', 'CounterType.P1P0': '+1/+0', 'CounterType.BRICK': 'brick', 'CounterType.VELOCITY': 'velocity', 'CounterType.PAGE': 'page', 'CounterType.BLIGHT': 'blight', 'CounterType.LOYALTY': 'loyalty', 'CounterType.STUN': 'stun',
            'CounterType.SHIELD': 'shield', 'CounterType.CHARGE': 'charge',
            'CounterType.EXPERIENCE': 'experience', 'CounterType.LEVEL': 'level', 'CounterType.AIM': 'aim',
            'CounterType.M1M1': '-1/-1', 'CounterType.M0M1': '-0/-1', 'CounterType.INDESTRUCTIBLE': 'indestructible', 'CounterType.LORE': 'lore',
            'CounterType.AGE': 'age', 'CounterType.RAD': 'rad'}
# counters that are only a tally the card's own text reads (no rules of their own): by their Java names
_TALLIES = ('GOLD', 'BLOODLINE', 'MUSTER', 'QUEST', 'ICE', 'WISH', 'REVIVAL', 'NEST', 'REV', 'UNITY', 'STORAGE', 'PLAGUE', 'SPORE',
            'FUNGUS', 'VERSE', 'OMEN', 'OIL', 'CORPSE', 'EGG', 'TIDE', 'LUCK', 'KI', 'DEPLETION', 'FLOOD', 'STUDY', 'VOID',
            'BOUNTY', 'SOUL', 'POINT', 'PLAN', 'HOUR', 'STASH', 'SLIME', 'GROWTH', 'BOOK', 'UNLOCK', 'LOOT', 'HONE', 'FIRE',
            'FILM', 'FATE', 'CRYSTAL', 'TASK', 'SUPPLY', 'SKEWER', 'SIN', 'DIVINITY', 'FORESHADOW', 'CHORUS', 'EMBER', 'BLOOD',
            'PROMOTION', 'NET', 'TIME', 'INCUBATION', 'JUDGMENT', 'BLAZE', 'DREAD', 'RITUAL', 'SUSPECT', 'INGENUITY',
            'KNOWLEDGE', 'LANDMARK', 'INVITATION', 'ISOLATION', 'POISON', 'COIN', 'FILIBUSTER', 'BLOODSTAIN',
            'GEM', 'IMPOSTOR', 'DOOM', 'HARMONY', 'GHOSTFORM', 'FLAME', 'BURDEN', 'FADE', 'PHYLACTERY')
# (a name may come with its article: `HOUR("hour", "an")`)
for _m in re.finditer(r'^    (\w+)\("([a-z][a-z -]*)"(?:, "\w+")?\)', open(os.path.join(ROOT, 'Mage', 'src', 'main', 'java', 'mage', 'counters',
                                                                 'CounterType.java')).read(), re.M):
    COUNTERS.setdefault('CounterType.' + _m.group(1), _m.group(2))
CONDITIONS = {'KickedCondition.ONCE': {'c': 'kicked'},
              'KickedCondition.TWICE': {'c': 'kicked_twice'},
              'ProwlCostWasPaidCondition.instance': {'c': 'prowl_cost_was_paid'},
              'SourceOnBattlefieldCondition.instance': {'c': 'source_on_battlefield'},
              'TreasureSpentToCastCondition.instance': {'c': 'treasure_spent'},
              'MetalcraftCondition.instance': {'c': 'permanents', 'filter': [{'p': 'type', 't': 'ARTIFACT'}, {'p': 'controller', 'who': 'you'}], 'cmp': 'OR_GREATER', 'n': 3}, 'PlayLandCondition.instance': {'c': 'played_land'}, 'DeliriumCondition.instance': {'c': 'delirium'},
              # a bargained spell is kicked (`BargainAbility`)
              'BargainedCondition.instance': {'c': 'kicked'}, 'CollectedEvidenceCondition.instance': {'c': 'kicked'}, 'RevealedOrControlledDragonCondition.instance': {'c': 'kicked'}, 'SurgedCondition.instance': {'c': 'kicked'}, 'BeheldDragonCondition.instance': {'c': 'kicked'}, 'SpectacleCondition.instance': {'c': 'kicked'},
              'ObsessivePursuitCondition.instance': {'c': 'sacrificed_this_turn', 'n': 3},
              'KaitoBaneOfNightmaresCondition.instance': {'c': 'and', 'xs': [
                  {'c': 'my_turn'}, {'c': 'source_counter', 'name': 'loyalty', 'n': 1}]},
              # blight is an optional additional cost the engine keeps as the spell's kicked flag
              'NoSpellsWereCastLastTurnCondition.instance': {'c': 'no_spells_last_turn'},
              'TwoOrMoreSpellsWereCastLastTurnCondition.instance': {'c': 'two_spells_last_turn'},
              'BlightedCondition.instance': {'c': 'kicked'}, 'TeamworkCondition.instance': {'c': 'kicked'}, 'WaterbendedCondition.instance': {'c': 'kicked'}, 'RaidCondition.instance': {'c': 'raid'},
              'RevoltCondition.instance': {'c': 'revolt'},
              'MyTurnBeforeAttackersDeclaredCondition.instance': {'c': 'my_turn_before_attackers_declared'},
              'OpponentsControlEightLandsCondition.instance': {'c': 'permanents', 'filter': [{'p': 'type', 't': 'LAND'}, {'p': 'controller', 'who': 'opponent'}], 'cmp': 'OR_GREATER', 'n': 8},
              'OnOpponentsTurnCondition.instance': {'c': 'not', 'x': {'c': 'my_turn'}},
              'YouControlALegendaryCreatureCondition.instance': {'c': 'permanents', 'filter': [{'p': 'type', 't': 'CREATURE'}, {'p': 'supertype', 's': 'LEGENDARY'}, {'p': 'controller', 'who': 'you'}], 'cmp': 'OR_GREATER', 'n': 1},
              'MoreCardsInHandThanOpponentsCondition.instance': {'c': 'more_cards_in_hand_than_opponents'},
              'BeforeBlockersAreDeclaredCondition.instance': {'c': 'before_blockers_are_declared'},
              'ControlYourCommanderCondition.instance': {'c': 'control_commander'},
              'IsStepCondition.getMyUpkeep()': {'c': 'is_step', 'step': 'UPKEEP', 'only_yours': True},
              'CastFromHandSourcePermanentCondition.instance': {'c': 'cast_from_hand'},
              'ManaWasSpentCondition.WHITE': {'c': 'mana_color_spent', 'color': 'W', 'n': 1},
              'ManaWasSpentCondition.BLUE': {'c': 'mana_color_spent', 'color': 'U', 'n': 1},
              'ManaWasSpentCondition.BLACK': {'c': 'mana_color_spent', 'color': 'B', 'n': 1},
              'ManaWasSpentCondition.RED': {'c': 'mana_color_spent', 'color': 'R', 'n': 1},
              'ManaWasSpentCondition.GREEN': {'c': 'mana_color_spent', 'color': 'G', 'n': 1},
              'CitysBlessingCondition.instance': {'c': 'citys_blessing'},
              'EnduringStoryCondition.instance': {'c': 'enduring_story'},
              # cast using web-slinging: the engine keeps it as the spell's kicked flag, as surge's
              'WebSlingingCondition.THEY': {'c': 'kicked'}, 'WebSlingingCondition.THIS': {'c': 'kicked'},
              # (a spell's: `main` refuses it anywhere else)
              'GiftWasPromisedCondition.TRUE': {'c': 'gift_promised'},
              'GiftWasPromisedCondition.FALSE': {'c': 'not', 'x': {'c': 'gift_promised'}},
              'SourceAttackingCondition.instance': {'c': 'source_attacking'},
              'AttackedOrBlockedThisCombatSourceCondition.instance': {'c': 'attacked_or_blocked_this_combat'},
              'OpponentsLostLifeCondition.instance': {'c': 'opponents_lost_life'},
              'HateCondition.instance': {'c': 'hate'},
              'SourceIsEnchantmentCondition.instance': {'c': 'source_is_enchantment'},
              'AttackedThisStepCondition.instance': {'c': 'attacked_this_step'},
              'OpponentDealtNoncombatDamageCondition.LAST_TURN': {'c': 'opponent_dealt_noncombat_damage_last_turn'},
              'ControlACommanderCondition.instance': {'c': 'never'},
              'TwoOrMoreOpponentsCondition.instance': {'c': 'never'},
              'FlippedCondition.instance': {'c': 'flipped'},
              'MonarchIsSourceControllerCondition.instance': {'c': 'you_are_monarch'},
              'MonarchIsNotSetCondition.instance': {'c': 'monarch_is_not_set'},
              'HaveInitiativeCondition.instance': {'c': 'have_initiative'},
              'PairedCondition.instance': {'c': 'paired'},
              'OpponentHasMoreLifeCondition.instance': {'c': 'opponent_more_life'},
              'DrewTwoOrMoreCardsCondition.instance': {'c': 'drew_cards', 'n': 2},
              'OpponentHasMoreCardsInHandCondition.instance': {'c': 'opponent_more_cards'},
              'HellbentCondition.instance': {'c': 'cards_in_hand_at_most', 'n': 0},
              'HeckbentCondition.instance': {'c': 'cards_in_hand_at_most', 'n': 1},
              # spell mastery: two or more instant and/or sorcery cards in your graveyard
              'SpellMasteryCondition.instance': {'c': 'cards_in_graveyard', 'n': 2, 'filter': [
                  {'p': 'or', 'xs': [{'p': 'type', 't': 'INSTANT'}, {'p': 'type', 't': 'SORCERY'}]}]},
              'MyTurnCondition.instance': {'c': 'my_turn'},
              'IsMainPhaseCondition.YOURS': {'c': 'my_main_phase'},
              'SourceInGraveyardCondition.instance': {'c': 'source_in_graveyard'},
              'FirstCombatPhaseCondition.instance': {'c': 'first_combat_phase'},
              'AfterBlockersAreDeclaredCondition.instance': {'c': 'after_blockers_are_declared'},
              'MorbidCondition.instance': {'c': 'morbid'},
              'CompletedDungeonCondition.instance': {'c': 'completed_dungeon'},
              'LandfallCondition.instance': {'c': 'landfall'},
              'MomoFriendlyFlierCondition.instance': {'c': 'and', 'xs': [{'c': 'my_turn'}, {'c': 'not', 'x': {'c': 'flier_cast'}}]},
              'YouGainedLifeCondition.getZero()': {'c': 'you_gained_life'},
              'SolvedSourceCondition.SOLVED': {'c': 'solved'},
              # adamant: at least three mana of the color spent to cast it
              'AdamantCondition.WHITE': {'c': 'mana_color_spent', 'color': 'W', 'n': 3},
              'AdamantCondition.BLUE': {'c': 'mana_color_spent', 'color': 'U', 'n': 3},
              'AdamantCondition.BLACK': {'c': 'mana_color_spent', 'color': 'B', 'n': 3},
              'AdamantCondition.RED': {'c': 'mana_color_spent', 'color': 'R', 'n': 3},
              'AdamantCondition.GREEN': {'c': 'mana_color_spent', 'color': 'G', 'n': 3},
              'TwoOfManaColorSpentCondition.WHITE': {'c': 'mana_color_spent', 'color': 'W', 'n': 2},
              'TwoOfManaColorSpentCondition.BLUE': {'c': 'mana_color_spent', 'color': 'U', 'n': 2},
              'TwoOfManaColorSpentCondition.BLACK': {'c': 'mana_color_spent', 'color': 'B', 'n': 2},
              'TwoOfManaColorSpentCondition.RED': {'c': 'mana_color_spent', 'color': 'R', 'n': 2},
              'TwoOfManaColorSpentCondition.GREEN': {'c': 'mana_color_spent', 'color': 'G', 'n': 2},
              'SourcePreparedCondition.PREPARED': {'c': 'source_prepared', 'prepared': True},
              'SourcePreparedCondition.UNPREPARED': {'c': 'source_prepared', 'prepared': False},
              'SolvedSourceCondition.UNSOLVED': {'c': 'not', 'x': {'c': 'solved'}},
              'KeenEyedCuratorCondition.instance': {'c': 'exiled_card_types', 'n': 4},
              'FerociousCondition.instance': {'c': 'permanents', 'cmp': 'OR_GREATER', 'n': 1, 'filter': [
                  {'p': 'type', 't': 'CREATURE'}, {'p': 'power', 'cmp': 'OR_GREATER', 'n': 4}]},
              'SourceEnteredThisTurnCondition.TRUE': {'c': 'source_entered_this_turn'},
              'SourceEnteredThisTurnCondition.FALSE': {'c': 'not', 'x': {'c': 'source_entered_this_turn'}},
              'RenownedSourceCondition.ITS': {'c': 'source_renowned'}, 'MonstrousCondition.instance': {'c': 'monstrous'},
              'RenownedSourceCondition.THIS': {'c': 'source_renowned'},
              # the first target is renowned
              'RenownedTargetCondition.instance': {'c': 'source_targets', 'filter': [{'p': 'renowned'}], 'first': True},
              'TributeNotPaidCondition.instance': {'c': 'tribute_not_paid'},
              'AdamantCondition.ANY': {'c': 'or', 'xs': [{'c': 'mana_color_spent', 'color': c, 'n': 3} for c in 'WUBRG']},
              'CastFromEverywhereSourceCondition.instance': {'c': 'cast_from_everywhere'},
              'NotMyTurnCondition.instance': {'c': 'not', 'x': {'c': 'my_turn'}},
              'StartingTownCondition.instance': {'c': 'starting_town'},
              # threshold: seven or more cards in your graveyard
              'ThresholdCondition.instance': {'c': 'cards_in_graveyard', 'n': 7, 'filter': []},
              'LessonsInGraveCondition.THREE': {'c': 'cards_in_graveyard', 'n': 3,
                                                 'filter': [{'p': 'subtype', 's': 'Lesson'}]},
              # formidable: creatures you control with total power 8 or greater
              'FormidableCondition.instance': {'c': 'value', 'cmp': 'OR_GREATER', 'n': 8, 'of': {
                  'v': 'total_power', 'filter': [{'p': 'type', 't': 'CREATURE'}, {'p': 'controller', 'who': 'you'}]}},
              # coven: three or more different powers among creatures you control
              'CovenCondition.instance': {'c': 'value', 'cmp': 'OR_GREATER', 'n': 3, 'of': {
                  'v': 'different_powers', 'filter': [{'p': 'type', 't': 'CREATURE'}, {'p': 'controller', 'who': 'you'}]}},
              'CelebrationCondition.instance': {'c': 'value', 'cmp': 'OR_GREATER', 'n': 2, 'of': {'v': 'nonlands_entered'}},
              'DescendedThisTurnCondition.instance': {'c': 'value', 'cmp': 'OR_GREATER', 'n': 1, 'of': {'v': 'descended'}},
              'CorruptedCondition.instance': {'c': 'opponent_poison', 'n': 3},
              'VoidCondition.instance': {'c': 'void'},
              'CastFromGraveyardSourceCondition.instance': {'c': 'cast_from', 'zone': 'graveyard'},
              # not `CastFromHandSourcePermanentCondition`: in shadow games Java's is false where the rules say true
              # (Patched Plaything enters without its counters, Cyclone Summoner doesn't trigger)
              'EquippedSourceCondition.instance': {'c': 'source_equipped'},
              'SourceTappedCondition.TAPPED': {'c': 'source_tapped_is', 'v': True},
              'SourceTappedCondition.UNTAPPED': {'c': 'source_tapped_is', 'v': False},
              'CardsInOpponentGraveyardCondition.EIGHT': {'c': 'opponent_graveyard', 'n': 8},
              'CardsInOpponentGraveyardCondition.SEVEN': {'c': 'opponent_graveyard', 'n': 7},
              'FatefulHourCondition.instance': {'c': 'life_compare', 'who': 'you', 'cmp': 'OR_LESS', 'n': 5},
              'FullPartyCondition.instance': {'c': 'value', 'cmp': 'OR_GREATER', 'n': 4, 'of': {'v': 'party'}},
              # a duel: the opponents' turns are the turns that aren't yours
              'OpponentsTurnCondition.instance': {'c': 'not', 'x': {'c': 'my_turn'}},
              # a player (either: two players, both in range) has 13 or less life
              'APlayerHas13LifeCondition.instance': {'c': 'or', 'xs': [
                  {'c': 'life_compare', 'who': 'you', 'cmp': 'OR_LESS', 'n': 13},
                  {'c': 'life_compare', 'who': 'opponent', 'cmp': 'OR_LESS', 'n': 13}]},
              'YouControlTwoOrMoreGatesCondition.instance': {'c': 'permanents', 'cmp': 'OR_GREATER', 'n': 2, 'filter': [
                  {'p': 'subtype', 's': 'Gate'}]},
              'DesertControlledOrGraveyardCondition.instance': {'c': 'or', 'xs': [
                  {'c': 'permanents', 'cmp': 'OR_GREATER', 'n': 1, 'filter': [{'p': 'subtype', 's': 'Desert'}]},
                  {'c': 'cards_in_graveyard', 'n': 1, 'filter': [{'p': 'subtype', 's': 'Desert'}]}]},
              'TwoTappedCreaturesCondition.instance': {'c': 'permanents', 'cmp': 'OR_GREATER', 'n': 2, 'filter': [
                  {'p': 'type', 't': 'CREATURE'}, {'p': 'tapped', 'v': True}]},
              'ControlArtifactAndEnchantmentCondition.instance': {'c': 'and', 'xs': [
                  {'c': 'permanents', 'cmp': 'OR_GREATER', 'n': 1, 'filter': [{'p': 'type', 't': 'ARTIFACT'}]},
                  {'c': 'permanents', 'cmp': 'OR_GREATER', 'n': 1, 'filter': [{'p': 'type', 't': 'ENCHANTMENT'}]}]},
              'SourceModifiedCondition.instance': {'c': 'source_matches', 'filter': [{'p': 'modified'}]},
              # descend 4 / 8: that many permanent cards in your graveyard
              'DescendCondition.FOUR': {'c': 'cards_in_graveyard', 'n': 4, 'filter': [{'p': 'permanent_card'}]},
              'DescendCondition.EIGHT': {'c': 'cards_in_graveyard', 'n': 8, 'filter': [{'p': 'permanent_card'}]},
              'DifferentManaValuesInGraveCondition.FIVE': {'c': 'value', 'cmp': 'OR_GREATER', 'n': 5, 'of': {
                  'v': 'different_mana_values_in_graveyard'}}}
# conditions the restriction and as-though effects read
CONDITIONS.update({
    'SourceHasCountersCondition.instance': {'c': 'source_has_counters'},
    'new EnchantedSourceCondition()': {'c': 'source_attached'},
    'EnchantedOrEquippedSourceCondition.instance': {'c': 'source_attached', 'equipment': True},
    'SourceAttackingAloneCondition.instance': {'c': 'source_attacking_alone'},
    'LessonsInGraveCondition.ONE': {'c': 'cards_in_graveyard', 'n': 1, 'filter': [{'p': 'subtype', 's': 'Lesson'}]},
})
TOKENS = os.path.join(ROOT, 'Mage', 'src', 'main', 'java', 'mage', 'game', 'permanent', 'token')

# an emblem's static effect lasts the game: as long as its source is there, like a permanent's
DURATIONS = {'Duration.EndOfTurn': 'EndOfTurn', 'Duration.WhileOnBattlefield': 'WhileOnBattlefield',
             'Duration.WhileOnStack': 'WhileOnStack', 'Duration.EndOfGame': 'WhileOnBattlefield',
             'Duration.UntilYourNextTurn': 'UntilYourNextTurn'}

STATIC_FILTERS = os.path.join(ROOT, 'Mage', 'src', 'main', 'java', 'mage', 'filter', 'StaticFilters.java')


def type_pred(t):
    return {'p': 'type', 't': t}


CREATURE, LAND, YOU, OPPONENT = type_pred('CREATURE'), type_pred('LAND'), {'p': 'controller', 'who': 'you'}, \
    {'p': 'controller', 'who': 'opponent'}

# counts of permanents you control, as filters
COUNT_FILTERS = {'CreaturesYouControlCount.PLURAL': [CREATURE, YOU], 'CreaturesYouControlCount.SINGULAR': [CREATURE, YOU],
                 'LandsYouControlCount.instance': [LAND, YOU],
                 'ArtifactYouControlCount.instance': [{'p': 'type', 't': 'ARTIFACT'}, YOU]}

# arguments a constructor overload leaves out, and what Java uses then
DEFAULTS = {'amount': 1, 'filter': [CREATURE], 'exclude_source': False, 'condition': None, 'duration': 'EndOfTurn'}

# filter classes: the predicates their constructors add (a SubType argument adds that subtype too)
FILTER_CLASSES = {
    'FilterAttackingCreature': [CREATURE, {'p': 'attacking'}],
    'FilterArtifactCreaturePermanent': [type_pred('ARTIFACT'), CREATURE],
    'FilterPermanent': [], 'FilterCreaturePermanent': [CREATURE], 'FilterControlledPermanent': [YOU],
    'FilterTeamPermanent': [YOU],
    'FilterControlledCreaturePermanent': [CREATURE, YOU], 'FilterLandPermanent': [LAND],
    'FilterControlledLandPermanent': [LAND, YOU], 'FilterNonlandPermanent': [{'p': 'not', 'x': LAND}],
    'FilterArtifactPermanent': [type_pred('ARTIFACT')], 'FilterControlledArtifactPermanent': [type_pred('ARTIFACT'), YOU],
    'FilterEnchantmentPermanent': [type_pred('ENCHANTMENT')],
    'FilterArtifactOrEnchantmentPermanent': [{'p': 'or', 'xs': [type_pred('ARTIFACT'), type_pred('ENCHANTMENT')]}],
    'FilterControlledEnchantmentPermanent': [type_pred('ENCHANTMENT'), YOU],
    'FilterPlaneswalkerPermanent': [type_pred('PLANESWALKER')],
    'FilterControlledPlaneswalkerPermanent': [type_pred('PLANESWALKER'), YOU],
    'FilterCreatureOrPlaneswalkerPermanent': [{'p': 'or', 'xs': [CREATURE, type_pred('PLANESWALKER')]}],
    'FilterOpponentsCreaturePermanent': [CREATURE, OPPONENT],
    'FilterSpell': [], 'FilterCreatureSpell': [CREATURE], 'FilterNoncreatureSpell': [{'p': 'not', 'x': CREATURE}],
    'FilterInstantOrSorcerySpell': [{'p': 'or', 'xs': [type_pred('INSTANT'), type_pred('SORCERY')]}],
    'FilterCard': [], 'FilterObject': [], 'FilterSource': [], 'FilterOwnedCard': [{'p': 'owner', 'who': 'you'}], 'FilterCreatureCard': [CREATURE], 'FilterLandCard': [LAND], 'FilterArtifactCard': [{'p': 'type', 't': 'ARTIFACT'}],
    'FilterNonlandCard': [{'p': 'not', 'x': LAND}], 'FilterPermanentCard': [{'p': 'permanent_card'}],
    'FilterInstantOrSorceryCard': [{'p': 'or', 'xs': [type_pred('INSTANT'), type_pred('SORCERY')]}],
    'FilterBasicLandCard': [LAND, {'p': 'supertype', 's': 'BASIC'}],
    'FilterStackObject': [],
    'FilterActivatedOrTriggeredAbility': [{'p': 'or', 'xs': [{'p': 'stack_object', 'kind': 'activated'},
                                                             {'p': 'stack_object', 'kind': 'triggered'}]}],
    'FilterCreatureCards': [CREATURE],
    'FilterEnchantmentCard': [type_pred('ENCHANTMENT')], 'FilterBasicCard': [{'p': 'supertype', 's': 'BASIC'}],
    'FilterBlockingCreature': [CREATURE, {'p': 'blocking'}],
    # attacking the filter's player itself (not a planeswalker: `getDefenderId`), a predicate handler; the
    # `orWalker` overloads (a boolean argument) stay unsupported
    'FilterCreatureAttackingYou': [CREATURE, {'p': 'attacking'}, {'p': 'card', 'handler': 'FilterCreatureAttackingYou'}],
    'FilterAttackingOrBlockingCreature': [CREATURE, {'p': 'in_combat'}],
    'FilterArtifactOrEnchantmentCard': [{'p': 'or', 'xs': [type_pred('ARTIFACT'), type_pred('ENCHANTMENT')]}],
    'FilterPlaneswalkerCard': [type_pred('PLANESWALKER')],
    'FilterBattlePermanent': [type_pred('BATTLE')],
}

COMPARISONS = {'FEWER_THAN', 'MORE_THAN', 'EQUAL_TO', 'OR_LESS', 'OR_GREATER'}
COLORS = {'WHITE': 'W', 'BLUE': 'U', 'BLACK': 'B', 'RED': 'R', 'GREEN': 'G'}
KEYWORD_CLASSES = {k: k for k in KEYWORDS}


def predicate(text, subtypes):
    """A Java predicate expression (canonical text) -> a predicate object"""
    text = text.strip()
    while text.startswith('(') and text.endswith(')') and split_args(text[1:-1]) == [text[1:-1].strip()]:
        text = text[1:-1].strip()
    if text.startswith('mage.filter.predicate.Predicates.'):
        text = text[len('mage.filter.predicate.'):]
    text = re.sub(r'\bPredicates\.<\w+>(or|and|not)\(', r'Predicates.\1(', text)
    # cycling or landcycling: Java's `isInstance`, and each landcycling is a `CyclingAbility` (Vile Manifestation)
    if (m := re.fullmatch(r'Predicates\.or\((.*)\)', text)):
        xs = [x.strip() for x in split_args(m.group(1))]
        names = [re.fullmatch(r'new AbilityPredicate\((\w+)\.class\)', x) for x in xs]
        if all(names) and names[0].group(1) == 'CyclingAbility' and all(n.group(1) in LANDCYCLING for n in names[1:]):
            return {'p': 'ability_class', 'class': 'CyclingAbility'}
    if (m := re.fullmatch(r'CardType\.(\w+)\.getPredicate\(\)', text)):
        return type_pred(m.group(1))
    if (m := re.fullmatch(r'SubType\.(\w+)\s*\.getPredicate\(\)', text)) and m.group(1) in subtypes:
        return {'p': 'subtype', 's': subtypes[m.group(1)]}
    if (m := re.fullmatch(r'SuperType\.(\w+)\.getPredicate\(\)', text)):
        return {'p': 'supertype', 's': m.group(1)}
    if (m := re.fullmatch(r'TargetController\.(YOU|TEAM|OPPONENT|NOT_YOU|ENCHANTED)\.get(Controller|Owner)Predicate\(\)', text)):
        who = 'you' if m.group(1) in ('YOU', 'TEAM') else 'enchanted' if m.group(1) == 'ENCHANTED' else 'opponent'
        return {'p': m.group(2).lower(), 'who': who}
    # controlled by the active player, or not (`ControllerIsActivePlayerPredicate`'s handler)
    if text == 'TargetController.ACTIVE.getControllerPredicate()':
        return {'p': 'card', 'handler': 'ControllerIsActivePlayerPredicate'}
    if text == 'TargetController.INACTIVE.getControllerPredicate()':
        return {'p': 'not', 'x': {'p': 'card', 'handler': 'ControllerIsActivePlayerPredicate'}}
    if text == 'ChosenNamePredicate.instance':
        return {'p': 'chosen_name'}
    # controlled by the resolving ability's target player (`input.getSource().getFirstTarget()`): a handler
    if text == 'TargetController.SOURCE_TARGETS.getControllerPredicate()':
        return {'p': 'card', 'handler': 'SourceTargetsControllerPredicate'}
    # historic: an artifact, a legendary or a Saga (`MageObject.isHistoric`)
    if text == 'HistoricPredicate.instance':
        return {'p': 'or', 'xs': [type_pred('ARTIFACT'), {'p': 'supertype', 's': 'LEGENDARY'}, {'p': 'subtype', 's': 'Saga'}]}
    if text == 'AnotherPredicate.instance':
        return {'p': 'another'}
    # an artifact, or a creature other than the source
    if text == 'AnotherCreatureOrAnArtifactPredicate.instance':
        return {'p': 'or', 'xs': [type_pred('ARTIFACT'), {'p': 'and', 'xs': [type_pred('CREATURE'), {'p': 'another'}]}]}
    if text == 'MulticoloredPredicate.instance':
        return {'p': 'multicolored'}
    if (m := re.fullmatch(r'new ManaValueEqualToCountersSourceCountPredicate\((CounterType\.\w+)\)', text)) and m.group(1) in COUNTERS:
        return {'p': 'mana_value_equal_source_counters', 'counter': COUNTERS[m.group(1)]}
    if (m := re.fullmatch(r'new ManaValueCompareToCountersSourceCountPredicate\((CounterType\.\w+),ComparisonType\.'
                          r'(FEWER_THAN|MORE_THAN|EQUAL_TO|OR_LESS|OR_GREATER)\)', text)) and m.group(1) in COUNTERS:
        return {'p': 'mana_value_equal_source_counters', 'counter': COUNTERS[m.group(1)], 'cmp': m.group(2)}
    if text == 'ManaValueLessThanOrEqualToSourcePowerPredicate.instance':
        return {'p': 'mana_value_at_most_source_power'}
    if text == 'GreatestPowerControlledPredicate.instance':
        return {'p': 'greatest_power_controlled'}
    if text == 'UrzasSagaPredicate.instance':
        return {'p': 'mana_cost_in', 'costs': ['{0}', '{1}']}
    if text == 'ColorlessPredicate.instance':
        return {'p': 'colorless'}
    # (Roiling Vortex's: no mana was spent to cast the spell)
    if text in ('new ManaSpentToCastPredicate(ComparisonType.EQUAL_TO,0)', 'RoilingVortexPredicate.instance'):
        return {'p': 'no_mana_spent'}
    if (m := re.fullmatch(r'new ManaSpentToCastPredicate\(ComparisonType\.(\w+),(\d+)\)', text)) and m.group(1) in COMPARISONS:
        return {'p': 'mana_spent', 'cmp': m.group(1), 'n': int(m.group(2))}
    # with another Aura attached to it
    if text == 'AuraAttachedPredicate.instance':
        return {'p': 'aura_attached'}
    if text == 'AdventurePredicate.instance':
        return {'p': 'adventure'}
    # two players: the defending player is the opponent
    if text == 'DefendingPlayerOwnsCardPredicate.instance':
        return {'p': 'owner', 'who': 'opponent'}
    if text == 'DefendingPlayerControlsSourceAttackingPredicate.instance':
        return {'p': 'defending_player_controls_source_attacking'}
    # an outlaw: an Assassin, Mercenary, Pirate, Rogue or Warlock
    if text == 'CutDownPredicate.instance':
        return {'p': 'total_power_toughness', 'n': 5}
    # Death Baron: Skeletons, and other Zombies
    if text == 'DeathBaronPredicate.instance':
        return {'p': 'or', 'xs': [{'p': 'subtype', 's': subtypes['SKELETON']},
                                  {'p': 'and', 'xs': [{'p': 'another'}, {'p': 'subtype', 's': subtypes['ZOMBIE']}]}]}
    if text == 'OutlawPredicate.instance':
        return {'p': 'or', 'xs': [{'p': 'subtype', 's': t} for t in ('Assassin', 'Mercenary', 'Pirate', 'Rogue', 'Warlock')]}
    if (m := re.fullmatch(r'new (ManaValue|Power|Toughness)Predicate\(ComparisonType\.(\w+),(-?\d+)\)', text)) \
            and m.group(2) in COMPARISONS:
        return {'p': {'ManaValue': 'mv'}.get(m.group(1), m.group(1).lower()), 'cmp': m.group(2), 'n': int(m.group(3))}
    if (m := re.fullmatch(r'new ColorPredicate\(ObjectColor\.(\w+)\)', text)) and m.group(1) in COLORS:
        return {'p': 'color', 'c': COLORS[m.group(1)]}
    if (m := re.fullmatch(r'new CastFromZonePredicate\(Zone\.(GRAVEYARD|EXILED|HAND)\)', text)):
        return {'p': 'cast_from', 'zone': {'GRAVEYARD': 'graveyard', 'EXILED': 'exile', 'HAND': 'hand'}[m.group(1)]}
    if (m := re.fullmatch(r'TappedPredicate\.(TAPPED|UNTAPPED)', text)):
        return {'p': 'tapped', 'v': m.group(1) == 'TAPPED'}
    if text == 'AttackingPredicate.instance':
        return {'p': 'attacking'}
    if text == 'GoadedPredicate.instance':
        return {'p': 'goaded'}
    if text == 'AttackingOrBlockingPredicate.instance':
        return {'p': 'in_combat'}
    if text == 'BlockingPredicate.instance':
        return {'p': 'blocking'}
    if text == 'BlockedPredicate.instance':
        return {'p': 'blocked'}
    if text == 'AttachedOrShareCreatureTypePredicate.instance':
        return {'p': 'attached_or_share_creature_type'}
    if (m := re.fullmatch(r'new Base(Power|Toughness)Predicate\(ComparisonType\.(FEWER_THAN|MORE_THAN|EQUAL_TO|OR_LESS|OR_GREATER),(-?\d+)\)', text)):
        return {'p': 'base_' + m.group(1).lower(), 'cmp': m.group(2), 'n': int(m.group(3))}
    simple = {'MonocoloredPredicate.instance': 'monocolored', 'CounterAnyPredicate.instance': 'counter_any',
              'EnteredThisTurnPredicate.instance': 'entered_this_turn', 'EquippedPredicate.instance': 'equipped',
              'EnchantedPredicate.instance': 'enchanted', 'ModifiedPredicate.instance': 'modified',
              'WasDealtDamageThisTurnPredicate.instance': 'damaged_this_turn', 'KickedSpellPredicate.instance': 'kicked_spell',
              'SharesColorWithSourcePredicate.instance': 'shares_color_with_source',
              'UnblockedPredicate.instance': 'unblocked',
              # a permanent card (an object on the battlefield is always a permanent)
              'PermanentPredicate.instance': 'permanent_card', 'FaceDownPredicate.instance': 'face_down'}
    if text in simple:
        return {'p': simple[text]}
    # the per-turn watchers' (`Game::watch`)
    if text == 'PutIntoGraveFromBattlefieldThisTurnPredicate.instance':
        return {'p': 'to_graveyard_this_turn', 'battlefield': True}
    if text == 'PutIntoGraveFromAnywhereThisTurnPredicate.instance':
        return {'p': 'to_graveyard_this_turn'}
    if text == 'CrewedSourceThisTurnPredicate.instance':
        return {'p': 'crewed_source_this_turn'}
    if (m := re.fullmatch(r'ChosenSubtypePredicate\.(TRUE|FALSE)', text)):
        return {'p': 'chosen_subtype', 'v': m.group(1) == 'TRUE'}
    if (m := re.fullmatch(r'TokenPredicate\.(TRUE|FALSE)', text)):
        return {'p': 'token', 'v': m.group(1) == 'TRUE'}
    if (m := re.fullmatch(r'(CounterType\.\w+)\.getPredicate\(\)', text)) and m.group(1) in COUNTERS:
        return {'p': 'counter', 'name': COUNTERS[m.group(1)]}
    m = re.fullmatch(r'new DamagedPlayerThisTurnPredicate\(TargetController\.(YOU|OPPONENT|ANY)\)', text)
    if m:
        return {'p': 'damaged_player_this_turn', 'who': m.group(1).lower()}
    m = re.fullmatch(r'BlockingOrBlockedBySourcePredicate\.(BLOCKING|BLOCKED_BY|EITHER)', text)
    if m:
        return {'p': 'blocking_or_blocked_by_source', 'blocking': m.group(1) != 'BLOCKED_BY',
                'blocked_by': m.group(1) != 'BLOCKING'}
    # "another target": none of the ability's earlier targets (Java: of its other tagged targets)
    # (1 too: on the first target, which has no earlier ones, it changes nothing; Band Together)
    if re.fullmatch(r'new AnotherTargetPredicate\([1-9]\)', text):
        return {'p': 'another_target'}
    if (m := re.fullmatch(r'new AbilityPredicate\((\w+)\.class\)', text)) and m.group(1) in KEYWORDS:
        return {'p': 'ability', 'a': {'class': m.group(1)}}
    # one with parameters: any of that class (the engine's ability of that name)
    if (m := re.fullmatch(r'new AbilityPredicate\((Toxic|Kicker|Cycling|Awaken|Disturb|Flashback|Cascade|Morph|Delve|Mutate|Offspring|Warp)Ability\.class\)', text)):
        return {'p': 'ability_class', 'class': m.group(1) + 'Ability'}
    if (m := re.fullmatch(r'new AbilityPredicate\((\w+)\.class\)', text)):
        return {'p': 'ability_class', 'class': m.group(1)}
    if (m := re.fullmatch(r'new NamePredicate\("([^"]*)"\)', text)):
        return {'p': 'name', 'n': m.group(1)}
    if (m := re.fullmatch(r'Predicates\.not\((.*)\)', text)):
        return {'p': 'not', 'x': predicate(m.group(1), subtypes)}
    if (m := re.fullmatch(r'Predicates\.(or|and)\((.*)\)', text)):
        return {'p': m.group(1), 'xs': [predicate(x, subtypes) for x in split_args(m.group(2))]}
    # stack objects: a spell, an activated or a triggered ability; a number of targets
    if text in STACK_PREDICATES:
        return copy.deepcopy(STACK_PREDICATES[text])
    if (m := re.fullmatch(r'new NumberOfTargetsPredicate\((\d+)\)', text)):
        return {'p': 'number_of_targets', 'n': int(m.group(1))}
    # a spell that targets a permanent of the filter (`TargetsPermanentPredicate`); only a single permanent of it
    # and nothing else (`HasOnlySingleTargetPermanentPredicate`)
    if (m := re.fullmatch(r'new (TargetsPermanentPredicate|HasOnlySingleTargetPermanentPredicate)\((\w+(?:\.\w+)?)\)', text)):
        return {'p': 'targets_permanent' if m.group(1).startswith('Targets') else 'single_target_permanent',
                'filter': named_filter(m.group(2), subtypes)}
    if (m := re.fullmatch(r'new (TargetsPermanentPredicate|HasOnlySingleTargetPermanentPredicate)\(new (\w+)\((.*)\)\)', text)):
        fa = m.group(3).strip()
        return {'p': 'targets_permanent' if m.group(1).startswith('Targets') else 'single_target_permanent',
                'filter': filter_object(m.group(2), split_args(fa) if fa else [], [], subtypes)}
    # attached to a permanent of the filter (`AttachedToPredicate`) or card type (`AttachmentAttachedToCardTypePredicate`)
    if (m := re.fullmatch(r'new AttachedToPredicate\((\w+(?:\.\w+)?)\)', text)):
        return {'p': 'attached_to', 'filter': named_filter(m.group(1), subtypes)}
    if (m := re.fullmatch(r'new AttachedToPredicate\(new (\w+)\((.*)\)\)', text)) and balanced(text[len('new AttachedToPredicate('):-1]):
        fa = m.group(2).strip()
        return {'p': 'attached_to', 'filter': filter_object(m.group(1), split_args(fa) if fa else [], [], subtypes)}
    if (m := re.fullmatch(r'new AttachmentAttachedToCardTypePredicate\(CardType\.(\w+)\)', text)):
        return {'p': 'attached_to', 'filter': [{'p': 'type', 't': m.group(1)}]}
    # a predicate class written by hand in Rust (src/cards/, card_handlers.py)
    if (h := card_handlers.predicate(text)) is not None:
        return h
    # "entered under your control this turn" (Shaile): `checkControlChanged` is true only between a permanent's reset
    # and the effect that gave it to another player, never while a filter is checked, so it always holds
    if re.fullmatch(r'\(Predicate<Permanent>\)\(input,game\)->\s*!input\.checkControlChanged\(game\)', text):
        return {'p': 'and', 'xs': []}
    raise Unsupported('predicate ' + text)


_SPELL_OBJ = {'p': 'stack_object', 'kind': 'spell'}
_INSTANT_SORCERY = {'p': 'or', 'xs': [{'p': 'type', 't': 'INSTANT'}, {'p': 'type', 't': 'SORCERY'}]}
# predicates on stack objects: framework ones, and the enums cards declare for their `FilterStackObject`s
STACK_PREDICATES = {
    'TriggeredAbilityPredicate.instance': {'p': 'stack_object', 'kind': 'triggered'},
    # an ability whose source is a creature (`CreatureSourcePredicate`)
    'CreatureSourcePredicate.instance': {'p': 'stack_object', 'kind': 'creature_source'},
    # an ability whose source is an enchantment (`EnchantmentSourcePredicate`: Weaver of Harmony)
    'EnchantmentSourcePredicate.instance': {'p': 'stack_object', 'kind': 'enchantment_source'},
    # "a spell that wasn't cast" (Errant's `!spell.wasCast()`): a copy
    'ErrantStreetArtistPredicate.instance': {'p': 'stack_object', 'kind': 'not_cast'},
    'ActivatedOrTriggeredAbilityPredicate.instance': {'p': 'or', 'xs': [{'p': 'stack_object', 'kind': 'activated'},
                                                                        {'p': 'stack_object', 'kind': 'triggered'}]},
    # "instant spell, sorcery spell, activated ability, or triggered ability"
    'ReturnTheFavorPredicate.instance': {'p': 'or', 'xs': [{'p': 'not', 'x': _SPELL_OBJ}, _INSTANT_SORCERY]},
    # "activated ability, triggered ability, or noncreature spell"
    'LouisoixsSacrificePredicate.instance': {'p': 'or', 'xs': [{'p': 'not', 'x': _SPELL_OBJ},
                                                               {'p': 'not', 'x': {'p': 'type', 't': 'CREATURE'}}]},
    # "activated ability, triggered ability, or legendary spell"
    'TalesEndPredicate.instance': {'p': 'or', 'xs': [{'p': 'not', 'x': _SPELL_OBJ},
                                                     {'p': 'supertype', 's': 'LEGENDARY'}]},
    # "instant spell, sorcery spell, or triggered ability"
    'SpiderSensePredicate.instance': {'p': 'or', 'xs': [{'p': 'and', 'xs': [_SPELL_OBJ, _INSTANT_SORCERY]},
                                                        {'p': 'stack_object', 'kind': 'triggered'}]},
}

# the filter fields of the card being read so far (`declared_filters`), for a predicate naming one
_declaring = {}


# the subtypes the card file being translated imports statically (`import static mage.constants.SubType.ZOMBIE;`)
_STATIC_SUBTYPES = set()


def named_filter(name, subtypes):
    """a filter a predicate names: a `StaticFilters` one or a field the card declared before"""
    if name in ('FilterLandPermanent.nonbasicLands()', 'FilterLandPermanent.nonbasicLand()'):
        return [dict(LAND), {'p': 'not', 'x': {'p': 'supertype', 's': 'BASIC'}}]
    if name.startswith('StaticFilters.'):
        found = static_filters(subtypes).get(name[len('StaticFilters.'):])
    else:
        found = _declaring.get(name)
    if not isinstance(found, list):
        raise Unsupported('filter ' + name)
    return [dict(p) for p in found]


def filter_object(cls, args, adds, subtypes):
    """`new <cls>(args)` plus the predicates later `add`ed to it -> a filter (a list of predicates)"""
    # "this or another <filter>" (`FilterPermanentThisOrAnother(otherFilter, onlyControlled)`): the source, or a
    # permanent of the other filter; controlled by you with `onlyControlled`
    if cls == 'FilterPermanentThisOrAnother' and len(args) in (2, 3) and args[1].strip() in ('true', 'false') \
            and not adds:
        a0 = args[0].strip()
        other = None
        if (m := re.fullmatch(r'StaticFilters\.(FILTER_\w+)', a0)):
            other = static_filters(subtypes).get(m.group(1))
        elif (m := re.fullmatch(r'new (Filter\w+)\((.*)\)', a0, re.S)) and balanced(a0):
            other = filter_object(m.group(1), split_args(m.group(2)), [], subtypes)
        if other is not None:
            if isinstance(other, Unsupported):
                raise Unsupported('filter ' + a0)
            return ([YOU] if args[1].strip() == 'true' else []) + \
                [{'p': 'or', 'xs': [{'p': 'not', 'x': {'p': 'another'}}, {'p': 'and', 'xs': other}]}]
    if cls not in FILTER_CLASSES:
        raise Unsupported('filter class ' + cls)
    preds = [dict(p) for p in FILTER_CLASSES[cls]]
    # `new FilterActivatedOrTriggeredAbility("text")` adds no predicate, and its `match` override is lost when the
    # target copies it (`copy` is `FilterStackObject`'s): it matches any stack object, spells too
    if cls == 'FilterActivatedOrTriggeredAbility' and [a for a in args if a.strip()]:
        preds = []
    for a in args:
        a = a.strip()
        # its text: a literal, or one built of literals and subtype names
        if re.fullmatch(r'"[^"]*"', a) or '"' in a and re.fullmatch(r'(?:"[^"]*"|SubType\.\w+\.(?:toString|getDescription)\(\))'
                                                                 r'(?:\s*\+\s*(?:"[^"]*"|SubType\.\w+\.(?:toString|getDescription)\(\)))*', a):
            continue
        if (m := re.fullmatch(r'SubType\.(\w+)', a)) and m.group(1) in subtypes:
            preds.append({'p': 'subtype', 's': subtypes[m.group(1)]})
            continue
        # a subtype the card file imports statically (`import static mage.constants.SubType.ZOMBIE;`)
        if a in _STATIC_SUBTYPES and a in subtypes:
            preds.append({'p': 'subtype', 's': subtypes[a]})
            continue
        raise Unsupported('filter argument ' + a)
    for x in adds:
        preds.append(predicate(x, subtypes))
    return preds


def custom_filter_object(source, cls, subtypes):
    """Recognize two custom filter match overrides that reduce to existing engine predicates."""
    m = re.search(r'(?m)^(?:public\s+)?(?:final\s+)?class\s+' + re.escape(cls)
                  + r'\s+extends\s+(\w+)\s*\{([\s\S]*?)(?=^\})', source)
    if not m or m.group(1) not in FILTER_CLASSES:
        return None
    base, body = m.group(1), m.group(2)
    if base == 'FilterAttackingCreature' and all(s in body for s in (
            'super.match(permanent, playerId, source, game)', 'game.getCombat().getGroups()',
            'group.getAttackers()', 'attacker.equals(permanent.getId())',
            'group.getDefenderId()', 'defenderId.equals(playerId)')):
        return [dict(p) for p in FILTER_CLASSES['FilterCreatureAttackingYou']]
    compact = re.sub(r'\s+', '', body)
    if base == 'FilterTeamPermanent' and 'super.match(permanent,playerId,source,game)' in compact \
            and 'source.getSourceId().equals(permanent.getId())' in compact \
            and (subtype := re.search(r'permanent\.hasSubtype\(SubType\.(\w+),game\)', compact)) \
            and subtype.group(1) in subtypes:
        return [dict(p) for p in FILTER_CLASSES[base]] + [{'p': 'or', 'xs': [
            {'p': 'not', 'x': {'p': 'another'}}, {'p': 'subtype', 's': subtypes[subtype.group(1)]}]}]
    return None


ANY_OTHER_TARGET = [{'p': 'any_other_target'}]
# a `FilterAnyTarget` with nothing added
ANY_TARGET_PLAIN = [{'p': 'any_target_plain'}]
# any target other than the ability's first target (`AnotherTargetPredicate(2, true)` on both halves: Drakuseth)
ANY_TARGET_NOT_FIRST = [{'p': 'any_target_not_first'}]


def declared_filters(source, subtypes):
    """filter fields (`static final FilterX name = new FilterX(…); static { name.add(…); }`) -> filters by name; one
    that can't be read is left out (the card fails only if it uses it)"""
    global _declaring
    out = {}
    outer = _declaring
    _declaring = out
    try:
        return declared_filters_into(out, source, subtypes)
    finally:
        _declaring = outer


def filter_copies(source):
    """`static final FilterX b; static { b = a.copy(); … }` with the copy made before anything is added to `a`
    (Shuri, Wakandan Inventor): `b` declared as `a`'s constructor, so each keeps its own `add`s"""
    for m in re.finditer(r'\n(\s*)(\w+) = (\w+)\.copy\(\);', source):
        b, a = m.group(2), m.group(3)
        decl = re.search(r'static (?:final |private |public |protected )*(\w+(?:<[\w<>?, ]*>)?) ' + b + r';', source)
        made = re.search(r'static (?:final |private |public |protected )*\w+(?:<[\w<>?, ]*>)? ' + a
                         + r'\s*=\s*(new Filter\w+(?:<[\w<>?, ]*>)?\(.*?\));', source, re.S)
        first_add = re.search(r'\b' + a + r'\.add\(', source)
        if not decl or not made or (first_add and first_add.start() < m.start()):
            continue
        source = source.replace(m.group(0), '', 1)
        source = source.replace(decl.group(0), 'static final ' + decl.group(1) + ' ' + b + ' = ' + made.group(1) + ';', 1)
    # `static final FilterX b = a.copy();` after `a`'s adds, whose only change is its message (`b.setMessage("…")`:
    # Labyrinth Raptor's "creatures you control with menace"): `b` declared as `a`'s constructor with `a`'s adds again
    for m in re.finditer(r'static (?:final |private |public |protected )*(\w+(?:<[\w<>?, ]*>)?) (\w+)\s*=\s*(\w+)\.copy\(\);', source):
        b, a = m.group(2), m.group(3)
        made = re.search(r'static (?:final |private |public |protected )*\w+(?:<[\w<>?, ]*>)? ' + a
                         + r'\s*=\s*(new Filter\w+(?:<[\w<>?, ]*>)?\(.*?\));', source, re.S)
        calls = re.findall(r'\b' + b + r'\.(\w+)\(', source)
        adds = [x.group(0) for x in re.finditer(r'\b' + a + r'\.add\([^;]*\);', source)]
        if not made or any(c != 'setMessage' for c in calls) or any(x.start() > m.start() for x in re.finditer(r'\b' + a + r'\.add\(', source)):
            continue
        again = ' '.join(b + x[len(a):] for x in adds)
        decl = 'static final ' + m.group(1) + ' ' + b + ' = ' + made.group(1) + ';' + (' static { ' + again + ' }' if again else '')
        return filter_copies(source.replace(m.group(0), decl, 1))
    return source


def declared_filters_into(out, source, subtypes):
    source = filter_copies(source)
    # the card being read, for a predicate class it declares with a handler (`card_handlers.predicate`)
    card_handlers.SOURCE = source
    # predicate fields (`static final Predicate<…> predicate = Predicates.or(…);`), by name
    preds = {m.group(1): canonical(m.group(2))
             for m in re.finditer(r'static final Predicate(?:<[\w<>, ]*>)? (\w+)\s*=\s*(.*?);', source, re.S)}
    # top-level classes: a field's `add`s are read from its own class (two classes may both have a `filter`; the
    # first, the card's, wins)
    starts = [m.start() for m in re.finditer(r'^(?:public |final |abstract )*(?:class|enum) ', source, re.M)] + [len(source)]
    whole = source
    # handle `static final FilterX name;` followed by `name = new FilterY(...);` in a static initializer
    whole = re.sub(
        r'static\s+(?:final\s+|private\s+|public\s+|protected\s+)*(\w+(?:<[\w<>?, ]*>)?)\s+(\w+)\s*;(.*?)\b\2\s*=\s*(new Filter\w+(?:<[\w<>?, ]*>)?\(.*?\));',
        r'static final \1 \2 = \4;\3',
        whole,
        flags=re.S,
    )
    # (a wildcard type too: `FilterObject<?>`, Argentum Masticore and Spectrum Sentinel)
    for m in re.finditer(r'(?:(?:static|final|private|public|protected) )*(?:\w+(?:<[\w<>?, ]*>)?) (\w+)\s*=\s*new ((?:Filter\w+|\w+Filter))(?:<[\w<>?, ]*>)?\((.*?)\);', whole, re.S):
        name, cls, args = m.group(1), m.group(2), split_args(canonical(m.group(3)))
        if name in out:
            continue
        source = whole[max([0] + [x for x in starts if x <= m.start()]):min(x for x in starts if x > m.start())]
        # "any other target": a creature, planeswalker, battle or player, not the source
        if cls == 'FilterAnyTarget' and re.search(r'\b' + name + r'\.getPermanentFilter\(\)\.add\(AnotherPredicate\.instance\);', source) \
                and not re.search(r'\b' + name + r'\.(add|getPlayerFilter)', source):
            out[name] = ANY_OTHER_TARGET
            continue
        if cls == 'FilterAnyTarget' \
                and re.search(r'\b' + name + r'\.getPlayerFilter\(\)\.add\(new AnotherTargetPredicate\(2,\s*true\)\);', source) \
                and re.search(r'\b' + name + r'\.getPermanentFilter\(\)\.add\(new AnotherTargetPredicate\(2,\s*true\)\);', source) \
                and len(re.findall(r'\b' + name + r'\.', source)) == 2:
            out[name] = ANY_TARGET_NOT_FIRST
            continue
        # "any other target": `AnotherTargetPredicate(n)` on both its permanent and player filters, nothing else
        if cls == 'FilterAnyTarget' and len(args) <= 1 \
                and (pa := re.findall(r'\b' + name + r'\.getPermanentFilter\(\)\.add\(new AnotherTargetPredicate\(([2-9])(?:,\s*true)?\)\);', source)) \
                and re.findall(r'\b' + name + r'\.getPlayerFilter\(\)\.add\(new AnotherTargetPredicate\(([2-9])(?:,\s*true)?\)\);', source) == pa \
                and len(pa) == 1 and len(re.findall(r'\b' + name + r'\.', source)) == 2:
            out[name] = ANY_TARGET_NOT_FIRST
            continue
        # any target, nothing added (Callous Sell-Sword's "any other target" checks nothing more)
        if cls == 'FilterAnyTarget' and len(args) <= 1 and not re.search(r'\b' + name + r'\.', source):
            out[name] = ANY_TARGET_PLAIN
            continue
        # a permanent of a filter or a player (an opponent with `FilterOpponent`)
        if cls == 'FilterPermanentOrSuspendedCard' and len(args) <= 1 \
                and not re.search(r'\b' + name + r'\.(?!add\(|getPermanentFilter\(\)\.add|getCardFilter\(\)\.add)\w', source):
            try:
                common = [predicate(preds.get(canonical(x), canonical(x)), subtypes)
                          for x in re.findall(r'\b' + name + r'\.add\((.*?)\);', source, re.S)]
                perm = common + [predicate(preds.get(canonical(x), canonical(x)), subtypes)
                                 for x in re.findall(r'\b' + name + r'\.getPermanentFilter\(\)\.add\((.*?)\);', source, re.S)]
                card_f = common + [predicate(preds.get(canonical(x), canonical(x)), subtypes)
                                   for x in re.findall(r'\b' + name + r'\.getCardFilter\(\)\.add\((.*?)\);', source, re.S)]
                out[name] = PermanentOrSuspendedFilter(perm, card_f)
            except Unsupported as e:
                out[name] = e
            continue
        if cls in ('FilterPermanentOrPlayer', 'FilterAnyTarget', 'FilterCreaturePlayerOrPlaneswalker', 'FilterCreatureOrPlayer') \
                and ((cls == 'FilterPermanentOrPlayer' and len(args) in (1, 3)) or (cls != 'FilterPermanentOrPlayer' and len(args) <= 1)) \
                and not re.search(r'\b' + name + r'\.(?!getPermanentFilter\(\)\.add|getPlayerFilter\(\)\.add)\w', source):
            try:
                base_perm = {
                    'FilterPermanentOrPlayer': [],
                    'FilterAnyTarget': [{'p': 'or', 'xs': [CREATURE, type_pred('PLANESWALKER'), type_pred('BATTLE')]}],
                    'FilterCreaturePlayerOrPlaneswalker': [{'p': 'or', 'xs': [CREATURE, type_pred('PLANESWALKER')]}],
                    'FilterCreatureOrPlayer': [dict(CREATURE)],
                }[cls]
                perm = list(base_perm)
                opponents = False
                if cls == 'FilterPermanentOrPlayer' and len(args) == 3:
                    if args[2].strip() == 'new FilterOpponent()':
                        opponents = True
                    elif args[2].strip() != 'new FilterPlayer()':
                        raise Unsupported('player filter ' + args[2].strip())
                    a1 = args[1].strip()
                    if a1.startswith('StaticFilters.'):
                        perm = named_filter(a1, subtypes)
                    elif re.fullmatch(r'\w+', a1):
                        perm = named_filter(a1, subtypes)
                    elif (fm := re.fullmatch(r'new (Filter\w+)\((.*)\)', a1, re.S)):
                        perm = filter_object(fm.group(1), split_args(fm.group(2)), [], subtypes)
                    else:
                        raise Unsupported('filter ' + a1)
                for pf in re.findall(r'\b' + name + r'\.getPlayerFilter\(\)\.add\((.*?)\);', source, re.S):
                    pfc = canonical(pf)
                    if pfc == 'TargetController.OPPONENT.getPlayerPredicate()':
                        opponents = True
                    else:
                        raise Unsupported('player filter ' + pfc)
                perm = perm + [predicate(preds.get(canonical(x), canonical(x)), subtypes) for x in
                               re.findall(r'\b' + name + r'\.getPermanentFilter\(\)\.add\((.*?)\);', source, re.S)]
                out[name] = PermanentOrPlayerFilter(perm, opponents)
            except Unsupported as e:
                out[name] = e
            continue
        adds = [canonical(p) for p in re.findall(r'\b' + name + r'\.add\((.*?)\);', source, re.S)]
        adds = [preds.get(a, a) for a in adds]
        # a card named as the filter's own message (`new NamePredicate(filter.getMessage())`: Angrath's Fury)
        if args and re.fullmatch(r'"(?:[^"\\]|\\.)*"', args[0].strip()):
            adds = [f'new NamePredicate({args[0].strip()})' if a == f'new NamePredicate({name}.getMessage())' else a
                    for a in adds]
        # "spell or creature" (Fatehold Charm): any spell, or a creature
        if cls == 'FilterSpellOrPermanent' and not adds \
                and re.search(r'\b' + name + r'\.setPermanentFilter\(new FilterCreaturePermanent\(\)\);', source):
            out[name] = SPELL_OR_CREATURE
            continue
        # "spell or nonland permanent" (Commit): any spell, or a nonland permanent
        if cls == 'FilterSpellOrPermanent' and not adds \
                and re.search(r'\b' + name + r'\.setPermanentFilter\(new FilterNonlandPermanent\(\)\);', source) \
                and not re.search(r'\b' + name + r'\.(?!setPermanentFilter\(new FilterNonlandPermanent\(\)\);)\w', source):
            out[name] = SpellOrPermanentFilter([], [{'p': 'not', 'x': LAND}])
            continue
        # a spell of one filter or a permanent of another (`match` reads only those two, not its own `add`s)
        if cls == 'FilterSpellOrPermanent' and not adds and len(args) <= 1 \
                and not re.search(r'\b' + name + r'\.(?!getPermanentFilter\(\)\.add|getSpellFilter\(\)\.add)\w', source):
            try:
                spell = [predicate(preds.get(canonical(x), canonical(x)), subtypes) for x in
                         re.findall(r'\b' + name + r'\.getSpellFilter\(\)\.add\((.*?)\);', source, re.S)]
                perm = [predicate(preds.get(canonical(x), canonical(x)), subtypes) for x in
                        re.findall(r'\b' + name + r'\.getPermanentFilter\(\)\.add\((.*?)\);', source, re.S)]
                out[name] = SpellOrPermanentFilter(spell, perm)
            except Unsupported as e:
                out[name] = e
            continue
        # "this or another <filter>" of a filter the card declared before
        if cls == 'FilterPermanentThisOrAnother' and len(args) in (2, 3) and args[1].strip() in ('true', 'false') \
                and not adds and isinstance(out.get(args[0].strip()), list):
            out[name] = ([YOU] if args[1].strip() == 'true' else []) + \
                [{'p': 'or', 'xs': [{'p': 'not', 'x': {'p': 'another'}}, {'p': 'and', 'xs': out[args[0].strip()]}]}]
            continue
        try:
            out[name] = custom_filter_object(whole, cls, subtypes) or filter_object(cls, args, adds, subtypes)
        except Unsupported as e:
            out[name] = e
    return out


_static_filters = None

# gifts: what's promised, and the token the opponent gets
GIFTS = {'GiftType.TAPPED_FISH': ('a tapped Fish', 'FishNoAbilityToken'), 'GiftType.CARD': ('a card', None),
         'GiftType.FOOD': ('a Food', 'FoodToken'), 'GiftType.TREASURE': ('a Treasure', 'TreasureToken'),
         'GiftType.OCTOPUS': ('an Octopus', 'OctopusToken')}
# gifts whose token enters untapped
UNTAPPED_GIFTS = {'GiftType.FOOD', 'GiftType.TREASURE', 'GiftType.OCTOPUS'}

# card-declared `ConditionalManaBuilder`s: what their mana can be spent on, as `ConditionalManaAbility` fields
_ARTIFACT = {'p': 'type', 't': 'ARTIFACT'}
_INSTANT_OR_SORCERY = {'p': 'or', 'xs': [{'p': 'type', 't': 'INSTANT'}, {'p': 'type', 't': 'SORCERY'}]}
MANA_BUILDERS_MORE = {
    # a Powerstone's: "can't be spent to cast a nonartifact spell" (abilities take it)
    'makeBuilder()': {'filter': [_ARTIFACT], 'any_abilities': True},
    'PowerstoneToken.makeBuilder()': {'filter': [_ARTIFACT], 'any_abilities': True},
    'new PowerstoneTokenManaBuilder()': {'filter': [_ARTIFACT], 'any_abilities': True},
    'new PurpleDragonPunksManaBuilder()': {'filter': [_ARTIFACT], 'any_abilities': True},
    'new AutomatedArtificerManaBuilder()': {'filter': [_ARTIFACT], 'any_abilities': True},
    # Guidelight Optimizer: "an artifact spell or activate an ability"
    'new ArtifactOrActivatedManaBuilder()': {'filter': [_ARTIFACT], 'any_abilities': True},
    # "artifact spells or abilities of artifacts"
    'new OakenSirenManaBuilder()': {'filter': [_ARTIFACT], 'filter_abilities': True},
    'new DalakosCrafterOfWondersManaBuilder()': {'filter': [_ARTIFACT], 'filter_abilities': True},
    'new RenownedWeaponsmithManaBuilder()': {'filter': [_ARTIFACT], 'filter_abilities': True},
    'new GnarlrootTrapperManaBuilder()': {'filter': [{'p': 'type', 't': 'CREATURE'}, {'p': 'subtype', 's': 'Elf'}]},
    'new ChandrasEmbercatManaBuilder()': {'filter': [{'p': 'or', 'xs': [
        {'p': 'and', 'xs': [{'p': 'type', 't': 'CREATURE'}, {'p': 'subtype', 's': 'Elemental'}]},
        {'p': 'and', 'xs': [{'p': 'type', 't': 'PLANESWALKER'}, {'p': 'subtype', 's': 'Chandra'}]}]}]},
    # a creature spell of the chosen type or a legendary one (Kolvori)
    'new TheRinghartCrestManaBuilder()': {'filter': [{'p': 'type', 't': 'CREATURE'}, {'p': 'or', 'xs': [
        {'p': 'supertype', 's': 'LEGENDARY'}, {'p': 'chosen_subtype', 'v': True}]}]},
    'new UnblinkingObserverManaBuilder()': {'filter': [{'p': 'or', 'xs': [{'p': 'type', 't': 'INSTANT'}, {'p': 'type', 't': 'SORCERY'}]}]},
    'new VolsheTideturnerManaBuilder()': {'filter': [{'p': 'or', 'xs': [
        {'p': 'type', 't': 'INSTANT'}, {'p': 'type', 't': 'SORCERY'}, {'p': 'kicked_spell'}]}]},
    'new LordOfTheForsakenManaBuilder()': {'filter': [{'p': 'cast_from', 'zone': 'graveyard'}]},
    # `KickedCondition.ONCE` (Throne of Makindi)
    'new ThroneOfMakindiManaBuilder()': {'filter': [{'p': 'kicked_spell'}]},
}
MANA_BUILDERS = {
    # "a creature spell of the chosen type"
    'UnclaimedTerritoryManaBuilder': {'filter': [{'p': 'type', 't': 'CREATURE'}], 'chosen_type': True},
    'PillarOfOriginsManaBuilder': {'filter': [{'p': 'type', 't': 'CREATURE'}], 'chosen_type': True},
    # "a creature spell of the chosen type or activate an ability of a creature source of the chosen type" (Java:
    # any spell or ability whose source has the type)
    'SecludedCourtyardManaBuilder': {'filter': [], 'chosen_type': True, 'filter_abilities': True},
    'HavenOfTheSpiritManaBuilder': {'filter': [{'p': 'type', 't': 'CREATURE'}, {'p': 'subtype', 's': 'Dragon'}]},
    # (Java's condition doesn't check whether it's a spell or an ability)
    'JasmineDragonTeaShopManaBuilder': {'filter': [{'p': 'subtype', 's': 'Ally'}], 'filter_abilities': True},
    # "a legendary spell"
    'PlazaOfHeroesManaBuilder': {'filter': [{'p': 'supertype', 's': 'LEGENDARY'}]},
    'AvengersTowerManaBuilder': {'filter': [{'p': 'subtype', 's': 'Hero'}], 'filter_abilities': True},
    # "an artifact spell" (`source instanceof SpellAbility`, not an ability)
    'CastleDoomManaBuilder': {'filter': [{'p': 'type', 't': 'ARTIFACT'}]},
    # "creature spells or abilities of a creature or creature card" (the object is a creature)
    'GwennaEyesOfGaeaManaBuilder': {'filter': [{'p': 'type', 't': 'CREATURE'}], 'filter_abilities': True},
    # "Dragon spells or abilities of Dragons"
    'OrbOfDragonkindManaBuilder': {'filter': [{'p': 'subtype', 's': 'Dragon'}], 'filter_abilities': True},
    # "a spell with devoid" (Java checks the object's abilities, a spell's or an ability's source's)
    'BlightedCrossroadsManaBuilder': {'filter': [{'p': 'ability', 'a': {'class': 'DevoidAbility'}}],
                                      'filter_abilities': True},
    # "spells from exile"
    'InterdimensionalWebWatchManaBuilder': {'filter': [{'p': 'cast_from', 'zone': 'exile'}]},
}

# cost adjusters of activated abilities that only `reduceCost` by an amount (`CardUtil.reduceCost`: generic mana),
# maybe only while a condition holds: class -> (amount: Java `DynamicValue`, an int or the engine's value; condition
# in Java, the engine's, or None)
_YOU = {'p': 'controller', 'who': 'you'}
COST_ADJUSTERS = {
    'DomainAdjuster': ('DomainValue.REGULAR', None),
    'BattlefieldButcherAdjuster': ('new CardsInControllerGraveyardCount(StaticFilters.FILTER_CARD_CREATURE)', None),
    'PteramanderAdjuster': ('new CardsInControllerGraveyardCount(StaticFilters.FILTER_CARD_INSTANT_OR_SORCERY)', None),
    'DiaryOfDreamsAdjuster': ('new CountersSourceCount(CounterType.PAGE)', None),
    'VindictiveFlamestokerAdjuster': ('new CountersSourceCount(CounterType.OIL)', None),
    'HyldasCrownOfWinterAdjuster': (1, 'MyTurnCondition.instance'),
    'MobilizedDistrictAdjuster': ({'v': 'permanents', 'filter': [
        {'p': 'or', 'xs': [{'p': 'type', 't': 'CREATURE'}, {'p': 'type', 't': 'PLANESWALKER'}]},
        {'p': 'supertype', 's': 'LEGENDARY'}, _YOU]}, None),
    'VoldarenEstateCostAdjuster': ({'v': 'permanents', 'filter': [{'p': 'subtype', 's': 'Vampire'}, _YOU]}, None),
    'QiqirnMerchantAdjuster': ({'v': 'permanents', 'filter': [{'p': 'subtype', 's': 'Town'}, _YOU]}, None),
    'BalambGardenSeeDAcademyAdjuster': ({'v': 'permanents', 'filter': [{'p': 'subtype', 's': 'Town'}, _YOU,
                                                                       {'p': 'another'}]}, None),
    'WaterbendingScrollAdjuster': ({'v': 'permanents', 'filter': [{'p': 'subtype', 's': 'Island'}, _YOU]}, None),
    'TheLonelyMountainAdjuster': ({'v': 'permanents', 'filter': [{'p': 'subtype', 's': 'Equipment'}, _YOU]}, None),
    'TamiyosLogbookAdjuster': ({'v': 'permanents', 'filter': [{'p': 'type', 't': 'ARTIFACT'}, _YOU,
                                                              {'p': 'another'}]}, None),
    'TowashiGuideBotAdjuster': ({'v': 'permanents', 'filter': [{'p': 'type', 't': 'CREATURE'}, _YOU,
                                                               {'p': 'modified'}]}, None),
    'SanctumOfTranquilLightAdjuster': ('ShrinesYouControlCount.FOR_EACH', None),
    'SewerCrocodileAdjuster': (3, 'DifferentManaValuesInGraveCondition.FIVE'),
    'StarportSecurityAdjuster': (2, {'c': 'permanents', 'filter': [{'p': 'type', 't': 'CREATURE'}, _YOU,
                                                                  {'p': 'counter', 'name': '+1/+1', 'n': 1}],
                                     'cmp': 'OR_GREATER', 'n': 1}),
    'SurveyMechanAdjuster': ('new DifferentlyNamedPermanentCount(StaticFilters.FILTER_CONTROLLED_PERMANENT_LANDS)',
                             None),
    # strange new worlds: `StrangeNewWorldsValue`, the differently named lands you control
    'SuusMahnaPractitionerAdjuster': ('new DifferentlyNamedPermanentCount(StaticFilters.FILTER_CONTROLLED_PERMANENT_LANDS)',
                                      None),
    # {1} less for each creature in your party
    'SeafloorStalkerAdjuster': ('PartyCount.instance', None),
    # {4} less if an opponent controls four or more nonbasic lands (a duel: the one opponent's count)
    'RazorlashTransmograntAdjuster': (4, {'c': 'permanents', 'filter': [
        {'p': 'type', 't': 'LAND'}, {'p': 'not', 'x': {'p': 'supertype', 's': 'BASIC'}},
        {'p': 'controller', 'who': 'opponent'}], 'cmp': 'OR_GREATER', 'n': 4, 'all': True}),
    'GrimGiganotosaurusAdjuster': ({'v': 'permanents', 'filter': [
        {'p': 'type', 't': 'CREATURE'}, {'p': 'controller', 'who': 'opponent'},
        {'p': 'power', 'cmp': 'MORE_THAN', 'n': 3}]}, None),
    'NemesisOfMortalsAdjuster': ('new CardsInControllerGraveyardCount(StaticFilters.FILTER_CARD_CREATURE)', None),
}

# a `FilterSpellOrPermanent` of any spell or a creature
SPELL_OR_CREATURE = ('spell or creature',)


def static_filters(subtypes):
    global _static_filters
    if _static_filters is None:
        _static_filters = declared_filters(open(STATIC_FILTERS).read(), subtypes)
    return _static_filters


# targets: class -> (what it targets, the filter its constructors use when none is given)
TARGET_CLASSES = {
    'TargetPermanent': ('TargetPermanent', []),
    'TargetCreaturePermanent': ('TargetPermanent', [CREATURE]),
    'TargetControlledCreaturePermanent': ('TargetPermanent', [CREATURE, YOU]),
    'TargetControlledPermanent': ('TargetPermanent', [YOU]),
    'TargetOpponentsCreaturePermanent': ('TargetPermanent', [CREATURE, OPPONENT]),
    'TargetNonlandPermanent': ('TargetPermanent', [{'p': 'not', 'x': LAND}]),
    'TargetArtifactPermanent': ('TargetPermanent', [type_pred('ARTIFACT')]),
    'TargetEnchantmentPermanent': ('TargetPermanent', [type_pred('ENCHANTMENT')]),
    'TargetLandPermanent': ('TargetPermanent', [LAND]),
    'TargetNonBasicLandPermanent': ('TargetPermanent', [LAND, {'p': 'not', 'x': {'p': 'supertype', 's': 'BASIC'}}]),
    'TargetControlledLandPermanent': ('TargetPermanent', [LAND, YOU]),
    'TargetPlaneswalkerPermanent': ('TargetPermanent', [type_pred('PLANESWALKER')]),
    'TargetCreatureOrPlaneswalker': ('TargetPermanent', [{'p': 'or', 'xs': [CREATURE, type_pred('PLANESWALKER')]}]),
    'TargetAttackingCreature': ('TargetPermanent', [CREATURE, {'p': 'attacking'}]),
    'TargetAttackingOrBlockingCreature': ('TargetPermanent', [CREATURE, {'p': 'in_combat'}]),
    'TargetSpell': ('TargetSpell', []),
    'TargetActivatedOrTriggeredAbility': ('TargetStackAbility', []),
    'TargetCardInGraveyard': ('TargetCardInGraveyard', []),
    'TargetCardInYourGraveyard': ('TargetCardInGraveyard', [{'p': 'owner', 'who': 'you'}]),
    'TargetCardInOpponentsGraveyard': ('TargetCardInGraveyard', [{'p': 'owner', 'who': 'opponent'}]),
    'TargetCardInASingleGraveyard': ('TargetCardInGraveyard', []),
    'TargetCardInExile': ('TargetCardInExile', []),
}
# targets of players (no arguments)
PLAYER_TARGETS = {'TargetAnyTarget', 'TargetPlayer', 'TargetOpponent', 'TargetPlayerOrPlaneswalker', 'TargetOpponentOrPlaneswalker'}

# chained calls that only change texts, hints or the AI's view
TEXT_SETTERS = {'setText', 'withTextThatCard', 'withText', 'withShowSacText', 'setAbilityWord', 'withFlavorWord', 'addHint', 'concatBy', 'setTriggerPhrase', 'withChooseHint',
                'setOutcome', 'setRuleAtTheTop', 'withRuleTextReplacement', 'withDurationRuleAtStart', 'withTargetDescription',
                'withTextOptions', 'setTargetTag', 'setRuleVisible', 'setIdentifier', 'withForceQuotes', 'withQuotes',
                'withConditionText', 'withConditionTextAtEnd', 'setModeTag', 'setOtherwiseText'}

# watchers whose bookkeeping the engine keeps (`Game::watch`, the players' turn counters): adding one to an ability
# changes nothing the engine reads
KEPT_WATCHERS = {'ScryOrSurveilWatcher', 'SpellsCastWatcher', 'PermanentsSacrificedWatcher', 'CardsLeftGraveyardWatcher',
                 'DiscardedCardWatcher', 'PlayerLostLifeWatcher', 'AttackedThisTurnWatcher', 'CrewedVehicleWatcher',
                 'CardsPutIntoGraveyardWatcher', 'CommittedCrimeWatcher', 'DamagedPlayerThisCombatWatcher',
                 'CreaturesDiedWatcher', 'ArtifactEnteredControllerWatcher', 'CreatureEnteredControllerWatcher',
                 'PermanentsEnteredBattlefieldWatcher', 'CardsExiledThisTurnWatcher', 'PlayerGainedLifeWatcher',
                 'CompletedDungeonWatcher', 'LandfallWatcher', 'BlockedThisTurnWatcher', 'NoncombatDamageToPlayersWatcher',
                 'CreatureLeftBattlefieldWatcher', 'CreaturePutIntoGraveyardWatcher',
                 'PlayerAttackedStepWatcher', 'PlayersAttackedThisTurnWatcher', 'DamagedByWatcher',
                 'CardsAmountDrawnThisTurnWatcher', 'WasBlockedThisTurnWatcher'}

# abilities every card has, which the constructor doesn't add
IMPLICIT = {'SpellAbility', 'PlayLandAbility', 'AdventureCardSpellAbility', 'OmenCardSpellAbility', 'PrepareCardSpellAbility'}


class Unsupported(Exception):
    pass


class PermanentOrSuspendedFilter(Unsupported):
    """a `FilterPermanentOrSuspendedCard`: only a `TargetPermanentOrSuspendedCard` reads it"""
    def __init__(self, permanent, card):
        super().__init__('filter of permanents or suspended cards')
        self.permanent, self.card = permanent, card


class PermanentOrPlayerFilter(Unsupported):
    """a `FilterPermanentOrPlayer` of a permanent filter and every player or only opponents: only a
    `TargetPermanentOrPlayer` reads it"""
    def __init__(self, permanent, opponents):
        super().__init__('filter of permanents or players')
        self.permanent, self.opponents = permanent, opponents


class SpellOrPermanentFilter(Unsupported):
    """a `FilterSpellOrPermanent` with its spell and permanent filters (`getSpellFilter().add`,
    `getPermanentFilter().add`): only a `TargetSpellOrPermanent` reads it, anywhere else it's unsupported"""
    def __init__(self, spell, permanent):
        super().__init__('filter of spells or permanents')
        self.spell, self.permanent = spell, permanent


def class_name(card_name):
    name = card_name.split(' // ')[0]
    name = re.sub(r"[^A-Za-z0-9 ]", "", name.replace('-', ' '))
    return ''.join(w[:1].upper() + w[1:] for w in name.split())


def subtype_names():
    names = {}
    for m in re.finditer(r'^\s*(\w+)\("([^"]+)"', open(SUBTYPES).read(), re.M):
        names[m.group(1)] = m.group(2)
    return names


def constructor_body(source, cls):
    # braces in a comment don't count (Foundry Assembler's "{1)")
    source = re.sub(r'(?m)^(\s*)//[^\n]*', r'\1', source)
    m = re.search(r'public\s+' + cls + r'\s*\(\s*UUID\s+(\w+)\s*,\s*CardSetInfo\s+(\w+)\s*\)\s*\{', source)
    if not m:
        raise Unsupported('no card constructor')
    owner, info = m.group(1), m.group(2)
    depth, i = 1, m.end()
    while depth:
        c = source[i]
        if c == '{':
            depth += 1
        elif c == '}':
            depth -= 1
        i += 1
    body = source[m.end():i - 1]
    if (owner, info) != ('ownerId', 'setInfo'):
        body = re.sub(r'\b' + owner + r'\b', 'ownerId', re.sub(r'\b' + info + r'\b', 'setInfo', body))
    return body


def _unwrap_lki_enum(t, arg, iface, field_pat):
    """Unwrap upstream player-LKI enum wrappers (`Game lkiGame = game.getGameOrLKI(...); return x.apply/calculate(lkiGame, ...)`)."""
    m = re.fullmatch(r'(\w+)\.instance', arg)
    if not m or not getattr(t, 'source', None):
        return None
    name = m.group(1)
    em = re.search(r'^enum\s+' + re.escape(name) + r'\s+implements\s+' + iface + r'\b', t.source, re.M)
    if not em:
        return None
    nxt = re.search(r'^(?:final |abstract |public )*(?:class|enum)\s+', t.source[em.end():], re.M)
    body = t.source[em.end():em.end() + nxt.start()] if nxt else t.source[em.end():]
    if 'getGameOrLKI(' not in body:
        return None
    fm = re.search(field_pat, body, re.S)
    if not fm:
        return None
    # Load any local filter field declared in the enum so self.filter(name) resolves it
    saved_filters = dict(t.filters)
    for fdef in re.finditer(r'private\s+static\s+final\s+(Filter\w*)\s+(\w+)\s*=\s*new\s+(Filter\w*)\((.*?)\);', body, re.S):
        fname = fdef.group(2)
        adds = []
        for stblock in re.finditer(r'static\s*\{(.*?)\}', body, re.S):
            for addm in re.finditer(r'\b' + re.escape(fname) + r'\.add\((.*?)\);', stblock.group(1), re.S):
                adds.append(canonical(addm.group(1)))
        try:
            t.filters[fname] = filter_object(fdef.group(3), split_args(canonical(fdef.group(4))), adds, t.subtypes)
        except Unsupported:
            pass
    try:
        return canonical(fm.group(1)), saved_filters
    except Exception:
        t.filters = saved_filters
        raise


def class_static_text(source, cls):
    """the `staticText = "…"` a class the card file declares sets in its constructor (string literals joined), or
    None"""
    if not source:
        return None
    m = re.search(r'^(?:final |abstract )*class ' + cls + r'\b', source, re.M)
    if not m:
        return None
    nxt = re.search(r'^(?:final |abstract )*(?:class|enum) ', source[m.end():], re.M)
    body = source[m.end():m.end() + nxt.start()] if nxt else source[m.end():]
    t = re.search(r'staticText\s*=\s*((?:"(?:[^"\\]|\\.)*"\s*\+?\s*)+);', body)
    if not t:
        return None
    return ''.join(re.sub(r'\\(.)', r'\1', x) for x in re.findall(r'"((?:[^"\\]|\\.)*)"', t.group(1)))


def delayed_class(source, cls):
    """A `DelayedTriggeredAbility` subclass the card file declares: its constructor's `super(effect, duration,
    triggerOnlyOnce, optional)` as {'duration', 'once', 'optional'} (Java's defaults: `Duration.EndOfGame`, once), its
    `setTriggerPhrase` ('phrase') and a `getRule` returning a string literal ('rule'); or None"""
    if not source:
        return None
    m = re.search(r'^(?:final |abstract )*class ' + cls + r' extends (?:DelayedTriggeredAbility|WhenTargetDiesDelayedTriggeredAbility)\b', source, re.M)
    if not m:
        return None
    nxt = re.search(r'^(?:final |abstract )*(?:class|enum) ', source[m.end():], re.M)
    body = source[m.end():m.end() + nxt.start()] if nxt else source[m.end():]
    sup = re.search(r'\bsuper\((.*?)\);', body, re.S)
    if not sup:
        return None
    args = [a.strip() for a in split_args(sup.group(1))]
    if len(args) < 1 or len(args) > 4:
        return None
    out = {'duration': args[1] if len(args) > 1 else 'Duration.EndOfGame',
           'once': args[2] != 'false' if len(args) > 2 else True,
           'optional': len(args) > 3 and args[3] == 'true'}
    ph = re.search(r'setTriggerPhrase\("((?:[^"\\]|\\.)*)"\)', body)
    out['phrase'] = ph.group(1) if ph else None
    r = re.search(r'String getRule\(\)\s*\{\s*return\s*((?:"(?:[^"\\]|\\.)*"\s*\+?\s*)+);\s*\}', body)
    out['rule'] = ''.join(re.findall(r'"((?:[^"\\]|\\.)*)"', r.group(1))) if r else None
    return out


def statements(body):
    body = re.sub(r'//[^\n]*', '', body)
    body = re.sub(r'/\*.*?\*/', '', body, flags=re.S)
    out, depth, start, quote = [], 0, 0, False
    for i, c in enumerate(body):
        if c == '"':
            quote = not quote
        elif quote:
            continue
        elif c in '({[':
            depth += 1
        elif c in ')}]':
            depth -= 1
        elif c == ';' and depth == 0:
            out.append(canonical(body[start:i]))
            start = i + 1
    rest = canonical(body[start:])
    if rest:
        out.append(rest)
    return [s for s in out if s]


def canonical(text):
    """one statement on one line, with no spaces around punctuation: `this.power=new MageInt(2)`; string literals
    keep their text"""
    parts = re.split(r'("(?:[^"\\]|\\.)*")', text)
    out = []
    for i, part in enumerate(parts):
        if i % 2:
            out.append(part)
        else:
            part = ' '.join(part.split())
            out.append(re.sub(r'\s*([(),{}\[\]=])\s*', r'\1', part))
    # (a call on a local written with a space before its dot: Satyr Hedonist's `ability .addCost(…)`)
    return re.sub(r'^(\w+) \.(?=[a-z])', r'\1.', ''.join(out).strip())


def locked_in(cond):
    """`new LockedInCondition(c)`'s condition: read once as a one-shot effect resolves, as any condition there is"""
    m = re.fullmatch(r'new LockedInCondition\((.*)\)', canonical(cond.strip()), re.S)
    return m.group(1) if m else cond


def split_args(text):
    out, depth, start, quote, escaped = [], 0, 0, False, False
    for i, c in enumerate(text):
        if escaped:
            escaped = False
        elif quote and c == '\\':
            escaped = True
        elif c == '"':
            quote = not quote
        elif quote:
            continue
        elif c in '({[':
            depth += 1
        elif c in ')}]':
            depth -= 1
        elif c == ',' and depth == 0:
            out.append(text[start:i])
            start = i + 1
    out.append(text[start:])
    return [a.strip() for a in out] if text.strip() else []


class Translator:
    """Reads one constructor. Local variables (`Effect effect = new X(…)`) hold what they were given."""

    def __init__(self, filters=None, conditions=None, subtypes=None, values=None):
        self.vars = {}
        # the card class's `DynamicValue` fields, by name
        self.values = values or {}
        # the card class's own filter and condition fields, by name
        self.filters = filters or {}
        self.conditions = conditions or {}
        self.subtypes = subtypes or {}

    def amount(self, arg):
        """An int, or a `DynamicValue` as the engine's `Value`"""
        arg = self.strip_setters(arg.strip())
        # (a Java int literal may have a sign: Sinuous Striker's `+1`)
        if re.fullmatch(r'[-+]?\d+', arg):
            return int(arg)
        if (m := re.fullmatch(r'StaticValue\.get\((-?\d+)\)', arg)):
            return int(m.group(1))
        if (m := re.fullmatch(r'new GreatestAmongPermanentsValue\((?:GreatestAmongPermanentsValue\.)?Quality\.(ManaValue|Power|Toughness),(.*)\)', arg)):
            v = {'ManaValue': 'greatest_mana_value', 'Power': 'greatest_power', 'Toughness': 'greatest_toughness'}
            return {'v': v[m.group(1)], 'filter': self.filter(m.group(2))}
        greatest = {'POWER_CONTROLLED_CREATURES': ('Power', 'FILTER_CONTROLLED_CREATURES'),
                    'POWER_OTHER_CONTROLLED_CREATURES': ('Power', 'FILTER_OTHER_CONTROLLED_CREATURES'),
                    'TOUGHNESS_CONTROLLED_CREATURES': ('Toughness', 'FILTER_CONTROLLED_CREATURES'),
                    'TOUGHNESS_OTHER_CONTROLLED_CREATURES': ('Toughness', 'FILTER_OTHER_CONTROLLED_CREATURES'),
                    'MANAVALUE_CONTROLLED_CREATURES': ('ManaValue', 'FILTER_CONTROLLED_CREATURES'),
                    'MANAVALUE_CONTROLLED_PERMANENTS': ('ManaValue', 'FILTER_CONTROLLED_PERMANENTS'),
                    'MANAVALUE_CONTROLLED_ARTIFACTS': ('ManaValue', 'FILTER_CONTROLLED_PERMANENT_ARTIFACTS'),
                    'MANAVALUE_OTHER_CONTROLLED_ARTIFACTS': ('ManaValue', 'FILTER_OTHER_CONTROLLED_ARTIFACTS')}
        if (m := re.fullmatch(r'GreatestAmongPermanentsValue\.(\w+)', arg)) and m.group(1) in greatest:
            q, f = greatest[m.group(1)]
            return self.amount('new GreatestAmongPermanentsValue(Quality.%s,StaticFilters.%s)' % (q, f))
        if arg in self.values:
            return self.amount(self.values[arg])
        # the life a "whenever you gain life" trigger saw is its X (The Ooze: the +1/+1 counters on what left)
        if arg in ('GetXValue.instance', 'ManacostVariableValue.REGULAR', 'ManacostVariableValue.ETB',
                   'MorphManacostVariableValue.instance',
                   'ExileFromHandCostCardConvertedMana.instance',
                   'SavedGainedLifeValue.MUCH', 'SavedGainedLifeValue.MANY', 'TheOozeValue.instance', 'SavedDamageValue.MUCH', 'SavedDamageValue.MANY', 'SavedDamageValue.AMOUNT',
                   'SavedLifeLossValue.MUCH', 'SavedLifeLossValue.MANY', 'SavedDiscardValue.MANY', 'SavedDiscardValue.MUCH',
                   'SavedMilledValue.MUCH', 'SavedMilledValue.MANY'):
            return {'v': 'x'}
        if (m := re.fullmatch(r'new CountersSourceCount\((CounterType\.\w+)\)', arg)) and m.group(1) in COUNTERS:
            return {'v': 'source_counters', 'counter': COUNTERS[m.group(1)]}
        if arg == 'UnlicensedHearseValue.instance':
            return {'v': 'exiled_with_source'}
        if arg == 'IntrepidAdversaryValue.instance':
            return {'v': 'source_counters', 'counter': 'valor'}
        if arg in ('SourcePermanentPowerValue.NOT_NEGATIVE', 'SourcePermanentPowerValue.ALLOW_NEGATIVE'):
            return {'v': 'source_power'}
        if arg == 'SourcePermanentToughnessValue.instance':
            return {'v': 'source_toughness'}
        if arg == 'BlockingCreatureCount.SOURCE':
            return {'v': 'blocking_creature_count'}
        if arg == 'BlockingCreatureCount.TARGET':
            return {'v': 'blocking_creature_count', 'target': True}
        if arg == 'BlockingCreatureCount.BEYOND_FIRST':
            return {'v': 'blocking_creature_count', 'beyond_first': True}
        # the number of times the source has mutated (the cards merged with it)
        if arg == 'SourceMutatedCount.instance':
            return {'v': 'source_mutated_count'}
        if arg == 'ControllerLifeCount.instance':
            return {'v': 'controller_life'}
        if (m := re.fullmatch(r'new ControllerLifeDividedValue\((\d+)\)', arg)) and int(m.group(1)) > 0:
            return {'v': 'controller_life_divided', 'divisor': int(m.group(1))}
        if arg in COUNT_FILTERS:
            return {'v': 'permanents', 'filter': [dict(p) for p in COUNT_FILTERS[arg]]}
        if arg == 'CardTypesInGraveyardCount.ALL':
            return {'v': 'card_types_in_graveyards'}
        if arg == 'CardTypesInGraveyardCount.YOU':
            return {'v': 'card_types_in_your_graveyard'}
        if arg == 'CardTypesInGraveyardCount.OPPONENTS':
            return {'v': 'card_types_in_opponents_graveyards'}
        if (m := re.fullmatch(r'DevotionCount\.([WUBRG])', arg)):
            return {'v': 'devotion', 'c': m.group(1)}
        if (m := re.fullmatch(r'DevotionCount\.([WUBRG])([WUBRG])', arg)):
            return {'v': 'devotion', 'c': m.group(1), 'c2': m.group(2)}
        if (m := re.fullmatch(r'new ChromaCount\(ManaType\.(WHITE|BLUE|BLACK|RED|GREEN)\)', arg)):
            return {'v': 'chroma', 'c': {'WHITE': 'W', 'BLUE': 'U', 'BLACK': 'B', 'RED': 'R', 'GREEN': 'G'}[m.group(1)]}
        if (m := re.fullmatch(r'new TotalPermanentsManaValue\((.*)\)', arg)) and balanced(arg[4:]):
            return {'v': 'total_permanents_mana_value', 'filter': self.filter(m.group(1))}
        if arg == 'DomainValue.REGULAR':
            return {'v': 'domain'}
        if arg == 'RevealTargetFromHandCostCount.instance':
            return {'v': 'x'}
        if arg == 'CardsDrawnThisTurnDynamicValue.instance':
            return {'v': 'cards_drawn'}
        # a counters trigger's "that many" (`PutCounterOnPermanentTriggeredAbility`'s countersAdded) is its X
        if re.fullmatch(r'new EffectKeyValue\("countersAdded"(,"[^"]*")?\)', arg):
            return {'v': 'x'}
        if arg == 'KaitoBaneOfNightmaresCount.instance':
            return {'v': 'opponents_lost_life'}
        if arg == 'PermanentsSacrificedThisTurnCount.YOU':
            return {'v': 'sacrificed_this_turn'}
        if arg == 'ZuberasDiedDynamicValue.instance':
            return {'v': 'zuberas_died'}
        if arg in ('SweepNumber.PLAINS', 'SweepNumber.MOUNTAIN', 'SweepNumber.SWAMP'):
            return {'v': 'sweep_number'}
        # what the spell or ability's costs sacrificed
        sacrificed = {'SacrificeCostCreaturesPower.instance': 'sacrificed_power',
                      'SacrificeCostCreaturesToughness.instance': 'sacrificed_toughness',
                      'SacrificeCostManaValue.PERMANENT': 'sacrificed_mana_value',
                      'SacrificeCostManaValue.CREATURE': 'sacrificed_mana_value',
                      'SacrificeCostManaValue.ARTIFACT': 'sacrificed_mana_value',
                      'SacrificeCostManaValue.ENCHANTMENT': 'sacrificed_mana_value',
                      'SacrificeCostManaValue.LAND': 'sacrificed_mana_value',
                      'SacrificeCostManaValue.PLANESWALKER': 'sacrificed_mana_value',
                      'SacrificeCostManaValue.BATTLE': 'sacrificed_mana_value'}
        if arg in sacrificed:
            return {'v': sacrificed[arg]}
        if (m := re.fullmatch(r'new PermanentsTargetOpponentControlsCount\((.*)\)', arg)) and balanced(arg[4:]):
            return {'v': 'target_player_permanents', 'filter': self.filter(m.group(1))}
        # (`TargetManaValue.CARD` since the 23 Nov upstream merge: the first target card's own mana value, Reanimate)
        if arg in ('TargetManaValue.instance', 'TargetManaValue.CARD', 'TargetManaValue.CREATURE'):
            return {'v': 'target_mana_value'}
        if (m := re.fullmatch(r'new CountersControllerCount\((CounterType\.\w+)\)', arg)) and m.group(1) in COUNTERS:
            return {'v': 'player_counters', 'counter': COUNTERS[m.group(1)]}
        if arg == 'SourceControllerCountersCount.EXPERIENCE':
            return {'v': 'player_counters', 'counter': 'experience'}
        if arg == 'SourceControllerCountersCount.RAD':
            return {'v': 'player_counters', 'counter': 'rad'}
        if arg == 'InstantSorceryExileGraveyardCount.instance':
            return {'v': 'instant_sorcery_exile_graveyard'}
        if arg in ('CardsInControllerHandCount.ANY', 'CardsInControllerHandCount.ANY_SINGULAR'):
            return {'v': 'cards_in_hand'}
        # The Pride of Hull Clade's own value: the total toughness of creatures you control
        if arg == 'TotalToughnessOfControlledCreaturesValue.instance':
            return {'v': 'total_toughness', 'filter': [{'p': 'type', 't': 'CREATURE'}, {'p': 'controller', 'who': 'you'}]}
        if arg == 'CardsInTargetHandCount.instance':
            return {'v': 'target_player_cards_in_hand'}
        if arg == 'CardsInAllHandsCount.instance':
            return {'v': 'cards_in_all_hands'}
        # permanent cards put into your graveyard this turn (`DescendedWatcher`)
        if arg == 'DescendedThisTurnCount.instance':
            return {'v': 'descended'}
        if arg == 'ControllerSpeedCount.instance':
            return {'v': 'speed'}
        if arg == 'AttackedThisTurnOpponentsCount.instance':
            return {'v': 'attacked_this_turn_opponents_count'}
        if (uw := _unwrap_lki_enum(self, arg, 'DynamicValue', r'private\s+static\s+final\s+DynamicValue\s+\w+\s*=\s*(.*?);')):
            expr, saved = uw
            try:
                return self.amount(expr)
            finally:
                self.filters = saved
        if arg == 'ControllerGainedLifeCount.instance':
            return {'v': 'life_gained'}
        if arg in ('GateYouControlCount.instance', 'ShrinesYouControlCount.WHERE_X', 'ShrinesYouControlCount.FOR_EACH'):
            return {'v': 'permanents', 'filter': [{'p': 'subtype', 's': 'Gate' if arg.startswith('Gate') else 'Shrine'}, YOU]}
        # a duel: one opponent
        if arg == 'OpponentsCount.instance':
            return 1
        if arg == 'CreaturesDiedThisTurnCount.instance':
            return {'v': 'creatures_died'}
        # Caves you control plus Cave cards in your graveyard
        if arg in ('CavesControlledAndInGraveCount.FOR_EACH', 'CavesControlledAndInGraveCount.WHERE_X'):
            cave = {'p': 'subtype', 's': 'Cave'}
            return {'v': 'sum', 'xs': [{'v': 'permanents', 'filter': [cave, {'p': 'controller', 'who': 'you'}]},
                                       {'v': 'cards_in_graveyard', 'filter': [cave]}]}
        if arg == 'PartyCount.instance':
            return {'v': 'party'}
        if arg == 'ColorsAmongControlledPermanentsCount.ALL_PERMANENTS':
            return {'v': 'colors_among', 'filter': [YOU]}
        if arg == 'CountersSourceCount.ANY':
            return {'v': 'source_counters_any'}
        if arg == 'ColorsOfManaSpentToCastCount.getInstance()':
            return {'v': 'colors_spent'}
        if arg == 'ManaSpentToCastCount.instance':
            return {'v': 'mana_spent'}
        if arg == 'MultikickerCount.instance':
            return {'v': 'kicked_count'}
        # Strange new worlds: the number of differently named lands you control (a `DifferentlyNamedPermanentCount`)
        if arg == 'StrangeNewWorldsValue.instance':
            return self.amount('new DifferentlyNamedPermanentCount(StaticFilters.FILTER_CONTROLLED_PERMANENT_LANDS)')
        if (m := re.fullmatch(r'EachTwoManaSpentToCastValue\.(WHITE|BLUE|BLACK|RED|GREEN)', arg)):
            return {'v': 'each_two_spent', 'color': COLOR_LETTERS[m.group(1).capitalize()]}
        # a value class written by hand in Rust (src/cards/, card_handlers.py), before `new_expr` gives up on
        # `XValue.instance`
        if (h := card_handlers.value(self, arg)) is not None:
            return h
        obj = self.new_expr(arg)
        if isinstance(obj, tuple):
            cls, args = obj
            if cls == 'PermanentsOnBattlefieldCount' and len(args) in (1, 2):
                v = {'v': 'permanents', 'filter': self.filter(args[0])}
                if len(args) == 2 and args[1].strip() != 'null':
                    # the second argument multiplies
                    v = {'v': 'times', 'of': v, 'n': int(args[1])}
                return v
            # +N/+N for each Aura attached to it
            if cls == 'AuraAttachedCount' and len(args) <= 1:
                v = {'v': 'auras_attached'}
                return {'v': 'times', 'of': v, 'n': int(args[0])} if args else v
            if cls == 'DifferentlyNamedPermanentCount' and len(args) == 1:
                return {'v': 'different_names', 'filter': self.filter(args[0])}
            if cls == 'CardsInAllGraveyardsCount' and len(args) == 1:
                return {'v': 'cards_in_graveyard', 'filter': self.filter(args[0]), 'all': True}
            if cls == 'CardsInControllerGraveyardCount' and len(args) <= 1:
                return {'v': 'cards_in_graveyard', 'filter': self.filter(args[0]) if args else []}
            # (filter, multiplier): null is 1
            if cls == 'CardsInControllerGraveyardCount' and len(args) == 2 and re.fullmatch(r'null|-?\d+', args[1].strip()):
                v = {'v': 'cards_in_graveyard', 'filter': self.filter(args[0])}
                return v if args[1].strip() in ('null', '1') else {'v': 'times', 'of': v, 'n': int(args[1])}
            # attackers (of the filter)
            if cls == 'AttackingCreatureCount' and len(args) <= 2:
                rest = [a for a in args if not re.fullmatch(r'"[^"]*"', a.strip())]
                if len(rest) <= 1:
                    return {'v': 'permanents', 'filter': (self.filter(rest[0]) if rest else [CREATURE]) + [{'p': 'attacking'}]}
            if cls == 'EquipmentAttachedCount' and len(args) <= 1:
                v = {'v': 'equipment_attached'}
                return {'v': 'times', 'of': v, 'n': int(args[0])} if args else v
            if cls == 'AdditiveDynamicValue' and len(args) >= 2:
                xs = [self.amount(a) for a in args]
                fixed = [x for x in xs if isinstance(x, int)]
                rest = [x for x in xs if not isinstance(x, int)]
                if len(rest) == 1:
                    return {'v': 'plus', 'of': rest[0], 'n': sum(fixed)}
                return {'v': 'sum', 'xs': xs}
            if cls == 'IntPlusDynamicValue' and len(args) == 2 and re.fullmatch(r'-?\d+', args[0].strip()):
                return {'v': 'plus', 'of': self.amount(args[1]), 'n': int(args[0])}
            if cls == 'SignInversionDynamicValue' and len(args) == 1:
                return {'v': 'negative', 'of': self.amount(args[0])}
            # (`canBePositive` false: 0 for a negative value; the life total it's used with is never below 0 in a
            # game still going: The Last Ride)
            if cls == 'SignInversionDynamicValue' and len(args) == 2 and args[1].strip() == 'false' \
                    and args[0].strip() == 'ControllerLifeCount.instance':
                return {'v': 'negative', 'of': self.amount(args[0])}
            # n minus a value (Slumbering Trudge's 3 - X)
            if cls == 'IntMinusDynamicValue' and len(args) == 2 and re.fullmatch(r'-?\d+', args[0].strip()):
                return {'v': 'plus', 'of': {'v': 'negative', 'of': self.amount(args[1])}, 'n': int(args[0])}
            if cls == 'MultipliedValue' and len(args) == 2 and re.fullmatch(r'-?\d+', args[1].strip()):
                return {'v': 'times', 'of': self.amount(args[0]), 'n': int(args[1])}
            if cls == 'HalfValue' and len(args) == 2 and args[1].strip() == 'false':
                return {'v': 'half', 'of': self.amount(args[0])}
            if cls == 'HalfValue' and len(args) == 2 and args[1].strip() == 'true':
                return {'v': 'half', 'of': self.amount(args[0]), 'up': True}
        if (h := card_handlers.value(self, arg)) is not None:
            return h
        raise Unsupported('amount ' + arg)

    def condition(self, arg):
        """a condition argument: a known instance, a field of the card, or `new XCondition(…)`"""
        arg = canonical(arg)
        if arg == 'AttachedAttackingCondition.instance':
            return {'c': 'card', 'handler': 'AttachedAttackingCondition'}
        if arg == 'SourceIsRingBearerCondition.instance':
            return {'c': 'source_matches', 'filter': [{'p': 'ring_bearer'}]}
        if arg in CONDITIONS:
            return CONDITIONS[arg]
        if arg in self.conditions:
            return self.condition(self.conditions[arg])
        if (uw := _unwrap_lki_enum(self, arg, 'Condition', r'private\s+static\s+final\s+Condition\s+\w+\s*=\s*(.*?);')):
            expr, saved = uw
            try:
                return self.condition(expr)
            finally:
                self.filters = saved
        if (m := re.fullmatch(r'new KickedCostCondition\("([^"]+)"\)', arg)):
            return {'c': 'kicked_cost', 'cost': m.group(1)}
        if arg == 'SourceEnteredOrControlsBasicLandCondition.instance':
            return {'c': 'or', 'xs': [{'c': 'source_entered_this_turn'}, self.condition('YouControlABasicLandCondition.instance')]}
        if (m := re.fullmatch(r'new IsStepCondition\(PhaseStep\.(\w+)(?:,(true|false))?\)', arg)):
            return {'c': 'is_step', 'step': m.group(1), 'only_yours': m.group(2) != 'false'}
        if (m := re.fullmatch(r'new IsPhaseCondition\(TurnPhase\.(\w+)(?:,(true|false))?\)', arg)):
            return {'c': 'is_phase', 'phase': m.group(1), 'only_yours': m.group(2) == 'true'}
        if arg == 'YouControlABasicLandCondition.instance':
            return {'c': 'permanents', 'filter': [LAND, {'p': 'supertype', 's': 'BASIC'}], 'cmp': 'OR_GREATER', 'n': 1}
        # any player controls a permanent of the filter (`game.getBattlefield().count(filter, …) > 0`)
        if (m := re.fullmatch(r'new DefendingPlayerControlsSourceAttackingCondition\((.*)\)', arg)) and balanced(arg[4:]):
            return {'c': 'permanents',
                    'filter': self.filter(m.group(1)) + [{'p': 'defending_player_controls_source_attacking'}],
                    'cmp': 'OR_GREATER', 'n': 1, 'all': True}
        if (m := re.fullmatch(r'new CardsInAnyLibraryCondition\(ComparisonType\.(\w+),(\d+)\)', arg)) and m.group(1) in COMPARISONS:
            return {'c': 'cards_in_any_library', 'cmp': m.group(1), 'n': int(m.group(2))}
        if (m := re.fullmatch(r'new MostCommonColorCondition\(new ObjectColor\(ObjectColor\.(WHITE|BLUE|BLACK|RED|GREEN)\)(?:,(true|false))?\)', arg)):
            return {'c': 'most_common_color', 'color': COLORS[m.group(1)], 'mono': m.group(2) == 'true'}
        if (m := re.fullmatch(r'new LockedInCondition\((.*)\)', arg, re.S)) and balanced(arg[4:]):
            inner_c = m.group(1).strip()
            if inner_c == 'KickedCondition.ONCE':
                return self.condition(inner_c)
        if (m := re.fullmatch(r'new AnyPlayerControlsCondition\((\w+|StaticFilters\.\w+)\)', arg)):
            return {'c': 'permanents', 'filter': self.filter(m.group(1)), 'cmp': 'OR_GREATER', 'n': 1, 'all': True}
        if (m := re.fullmatch(r'new (YouControlPermanentCondition|PermanentsOnTheBattlefieldCondition)\((.*)\)', arg)):
            args = split_args(m.group(2))
            out = {'c': 'permanents', 'filter': self.filter(args[0]), 'cmp': 'OR_GREATER', 'n': 1}
            if len(args) >= 3 and (c := re.fullmatch(r'ComparisonType\.(\w+)', args[1])) and c.group(1) in COMPARISONS \
                    and re.fullmatch(r'\d+', args[2]):
                out['cmp'], out['n'] = c.group(1), int(args[2])
            elif not (len(args) == 1 or (len(args) == 2 and args[1] in ('true', 'false'))):
                raise Unsupported('condition ' + arg)
            # PermanentsOnTheBattlefieldCondition counts only yours unless told otherwise (`onlyControlled`)
            if m.group(1) == 'PermanentsOnTheBattlefieldCondition' and args[-1] == 'false' and len(args) in (2, 4):
                out['all'] = True
            return out
        # meld: you both own and control the source and a permanent of the type named `with` (attacking too)
        if (m := re.fullmatch(r'new MeldCondition\("([^"]+)"(?:,CardType\.([A-Z]+)(?:,(true|false))?)?\)', arg)):
            return {'c': 'meld', 'with': m.group(1), 'card_type': m.group(2) or 'CREATURE', 'attacking': m.group(3) == 'true'}
        if (m := re.fullmatch(r'new EnchantedCreatureSubtypeCondition\(SubType\.(\w+)\)', arg)) and m.group(1) in self.subtypes:
            return {'c': 'attached_matches', 'filter': [CREATURE, {'p': 'subtype', 's': self.subtypes[m.group(1)]}]}
        if (m := re.fullmatch(r'new LifeCompareCondition\(TargetController\.(YOU|OPPONENT),ComparisonType\.(\w+),(\d+)\)', arg)) \
                and m.group(2) in COMPARISONS:
            return {'c': 'life_compare', 'who': m.group(1).lower(), 'cmp': m.group(2), 'n': int(m.group(3))}
        # each player (both, in a duel) has N or more (less) life
        if (m := re.fullmatch(r'new LifeCompareCondition\(TargetController\.EACH_PLAYER,ComparisonType\.(\w+),(\d+)\)', arg)) \
                and m.group(1) in COMPARISONS:
            return {'c': 'and', 'xs': [{'c': 'life_compare', 'who': w, 'cmp': m.group(1), 'n': int(m.group(2))}
                                       for w in ('you', 'opponent')]}
        if (m := re.fullmatch(r'new CardsInControllerGraveyardCondition\((\d+)(?:,(.*))?\)', arg)):
            return {'c': 'cards_in_graveyard', 'n': int(m.group(1)), 'filter': self.filter(m.group(2)) if m.group(2) else []}
        if (m := re.fullmatch(r'new SourceHasCounterCondition\((CounterType\.\w+),ComparisonType\.OR_GREATER,(\d+)\)', arg)) \
                and m.group(1) in COUNTERS:
            return {'c': 'source_counter', 'name': COUNTERS[m.group(1)], 'n': int(m.group(2))}
        if (m := re.fullmatch(r'new SourceHasCounterCondition\((CounterType\.\w+)(?:,(\d+))?\)', arg)) and m.group(1) in COUNTERS:
            return {'c': 'source_counter', 'name': COUNTERS[m.group(1)], 'n': int(m.group(2) or 1)}
        if (m := re.fullmatch(r'new TargetHasCardTypeCondition\(CardType\.([A-Z]+)\)', arg)):
            return {'c': 'source_targets', 'filter': [{'p': 'type', 't': m.group(1)}], 'first': True}
        if (m := re.fullmatch(r'new TargetHasSuperTypeCondition\(SuperType\.(\w+)\)', arg)):
            return {'c': 'source_targets', 'filter': [{'p': 'supertype', 's': m.group(1)}], 'first': True}
        if (m := re.fullmatch(r'new TargetHasCounterCondition\((CounterType\.\w+)\)', arg)) and m.group(1) in COUNTERS:
            return {'c': 'source_targets', 'filter': [{'p': 'counter', 'name': COUNTERS[m.group(1)]}], 'first': True}
        # "if it has N or more counters" (no upper bound)
        if (m := re.fullmatch(r'new TargetHasCounterCondition\((CounterType\.\w+),(\d+),Integer\.MAX_VALUE\)', arg)) \
                and m.group(1) in COUNTERS and int(m.group(2)) > 0:
            return {'c': 'source_targets', 'filter': [{'p': 'counter', 'name': COUNTERS[m.group(1)], 'n': int(m.group(2))}], 'first': True}
        # the source's counters compared with N
        if (m := re.fullmatch(r'new SourceHasCounterCondition\((CounterType\.\w+),ComparisonType\.(\w+),(\d+)\)', arg)) \
                and m.group(1) in COUNTERS and m.group(2) in COMPARISONS:
            return {'c': 'value', 'of': {'v': 'source_counters', 'counter': COUNTERS[m.group(1)]}, 'cmp': m.group(2),
                    'n': int(m.group(3))}
        # any player controls one (Knight of Grace)
        if (m := re.fullmatch(r'new AnyPlayerControlsCondition\((.*)\)', arg)) and split_args(m.group(1)) == [m.group(1)]:
            return {'c': 'permanents', 'filter': self.filter(m.group(1)), 'cmp': 'OR_GREATER', 'n': 1, 'all': True}
        if (m := re.fullmatch(r'new OpponentControlsPermanentCondition\((.*)\)', arg)) and split_args(m.group(1)) == [m.group(1)]:
            return {'c': 'permanents', 'filter': self.filter(m.group(1)) + [OPPONENT], 'cmp': 'OR_GREATER', 'n': 1, 'all': True}
        if (m := re.fullmatch(r'new SourceHasCounterCondition\((CounterType\.\w+),ComparisonType\.MORE_THAN,(\d+)\)', arg)) \
                and m.group(1) in COUNTERS:
            return {'c': 'source_counter', 'name': COUNTERS[m.group(1)], 'n': int(m.group(2)) + 1}
        if (m := re.fullmatch(r'new TargetHasSubtypeCondition\(SubType\.(\w+)\)', arg)) and m.group(1) in self.subtypes:
            return {'c': 'source_targets', 'filter': [{'p': 'subtype', 's': self.subtypes[m.group(1)]}], 'first': True}
        # any of several subtypes (Turtle Van)
        if (m := re.fullmatch(r'new TargetHasSubtypeCondition\((SubType\.\w+(?:,SubType\.\w+)+)\)', arg)) \
                and all(x[8:] in self.subtypes for x in m.group(1).split(',')):
            return {'c': 'source_targets', 'first': True, 'filter': [
                {'p': 'or', 'xs': [{'p': 'subtype', 's': self.subtypes[x[8:]]} for x in m.group(1).split(',')]}]}
        # the first target matches a filter (Hazardroot Herbalist's token)
        if (m := re.fullmatch(r'new TargetObjectMatchesFilterCondition\((.*)\)', arg)) and split_args(m.group(1)) == [m.group(1)]:
            return {'c': 'source_targets', 'filter': self.filter(m.group(1)), 'first': True}
        # "if this creature is a Wizard" (`getPermanentOrLKIBattlefield(source).hasSubtype`, any of them)
        if (m := re.fullmatch(r'new SourceHasSubtypeCondition\((SubType\.\w+(?:,SubType\.\w+)*)\)', arg)) \
                and all(x[8:] in self.subtypes for x in m.group(1).split(',')):
            ps = [{'p': 'subtype', 's': self.subtypes[x[8:]]} for x in m.group(1).split(',')]
            return {'c': 'source_matches', 'filter': ps if len(ps) == 1 else [{'p': 'or', 'xs': ps}]}
        if (m := re.fullmatch(r'new SourceMatchesFilterCondition\((?:"[^"]*",)?(.*)\)', arg)):
            return {'c': 'source_matches', 'filter': self.filter(m.group(1))}
        if (m := re.fullmatch(r'new AttachedToMatchesFilterCondition\((.*)\)', arg)):
            return {'c': 'attached_matches', 'filter': self.filter(m.group(1))}
        if (m := re.fullmatch(r'new EnchantedCreatureColorCondition\(ObjectColor\.(WHITE|BLUE|BLACK|RED|GREEN)\)', arg)):
            return {'c': 'attached_matches', 'filter': [CREATURE, {'p': 'color', 'c': COLORS[m.group(1)]}]}
        # Domestication: "if enchanted creature's power is 4 or greater"
        if arg == 'DomesticationCondition.instance' and 'enum DomesticationCondition' in (getattr(self, 'source', '') or ''):
            return {'c': 'attached_matches', 'filter': [{'p': 'power', 'cmp': 'OR_GREATER', 'n': 4}]}
        # the permanent it's attached to has at least N counters of the kind
        if (m := re.fullmatch(r'new AttachedToCounterCondition\((CounterType\.\w+),(\d+)\)', arg)) \
                and m.group(1) in COUNTERS and int(m.group(2)) > 0:
            return {'c': 'attached_matches', 'filter': [{'p': 'counter', 'name': COUNTERS[m.group(1)], 'n': int(m.group(2))}]}
        if (m := re.fullmatch(r'new CardsInHandCondition\(ComparisonType\.(\w+),(\d+)(?:,TargetController\.YOU)?\)', arg)) \
                and m.group(1) in COMPARISONS:
            return {'c': 'value', 'of': {'v': 'cards_in_hand'}, 'cmp': m.group(1), 'n': int(m.group(2))}
        # the active player's hand ("at the beginning of each player's upkeep, if that player has …"), unless the
        # card has a handler of its own for it (Ghirapur Orrery's)
        if (m := re.fullmatch(r'new CardsInHandCondition\(ComparisonType\.(\w+),(\d+),TargetController\.ACTIVE\)', arg)) \
                and m.group(1) in COMPARISONS and card_handlers.condition(self, arg) is None:
            return {'c': 'value', 'of': {'v': 'active_player_cards_in_hand'}, 'cmp': m.group(1), 'n': int(m.group(2))}
        if (m := re.fullmatch(r'new SourceTargetsPermanentCondition\((.*)\)', arg)):
            return {'c': 'source_targets', 'filter': self.filter(m.group(1))}
        if (m := re.fullmatch(r'new OpponentControlsMoreCondition\((.*)\)', arg)):
            return {'c': 'opponent_controls_more', 'filter': self.filter(m.group(1))}
        if (m := re.fullmatch(r'VoiceOfTheBlessedCondition\.(FOUR|TEN)', arg)):
            return {'c': 'source_counter', 'name': '+1/+1', 'n': 4 if m.group(1) == 'FOUR' else 10}
        if arg == 'ArclightPhoenixCondition.instance':
            return {'c': 'instants_sorceries_cast', 'n': 3}
        if arg == 'MysticalDisputeCondition.instance':
            return {'c': 'source_targets', 'filter': [{'p': 'color', 'c': 'U'}]}
        # a condition with its own text
        if (m := re.fullmatch(r'(new \w+Condition\(.*\))\.withText\("(?:[^"\\]|\\.)*"\)', arg, re.S)):
            return self.condition(m.group(1))
        if (m := re.fullmatch(r'new OrCondition\((.*)\)', arg, re.S)):
            args = split_args(m.group(1))
            if args and args[0].strip().startswith('"'):
                args = args[1:]
            if len(args) >= 2:
                return {'c': 'or', 'xs': [self.condition(a) for a in args]}
        # "if it's equipped by a Vampire": the creature it equips has the subtype
        if (m := re.fullmatch(r'new EquippedHasSubtypeCondition\(SubType\.(\w+)\)', arg)) and m.group(1) in self.subtypes:
            return {'c': 'attached_matches', 'filter': [{'p': 'subtype', 's': self.subtypes[m.group(1)]}]}
        # "if you control exactly N creatures"
        if (m := re.fullmatch(r'new CreatureCountCondition\((\d+),TargetController\.YOU\)', arg)):
            return {'c': 'permanents', 'filter': [CREATURE], 'cmp': 'EQUAL_TO', 'n': int(m.group(1))}
        if (m := re.fullmatch(r'new CompoundCondition\((.*)\)', arg)):
            args = split_args(m.group(1))
            if args and args[0].strip().startswith('"'):
                args = args[1:]
            return {'c': 'and', 'xs': [self.condition(a) for a in args]}
        if (m := re.fullmatch(r'new InvertCondition\((.*)\)', arg)):
            args = split_args(m.group(1))
            if len(args) == 2 and args[1].strip().startswith('"'):
                args = args[:1]
            if len(args) == 1:
                return {'c': 'not', 'x': self.condition(args[0])}
        # an anonymous subclass that only overrides its text
        if (m := re.fullmatch(r'(new \w+Condition\(.*?\))\s*\{\s*@Override\s*public String toString\(\)\s*\{\s*return\s*"[^"]*"[;}\s]*', arg, re.S)):
            return self.condition(m.group(1))
        if (m := re.fullmatch(r'new CardsInExileCondition\(ComparisonType\.OR_GREATER,(\d+)\)', arg)):
            return {'c': 'cards_in_exile', 'n': int(m.group(1))}
        if (m := re.fullmatch(r'new YouGainedLifeCondition\(ComparisonType\.(\w+),(\d+)\)', arg)) and m.group(1) in COMPARISONS:
            return {'c': 'life_gained', 'cmp': m.group(1), 'n': int(m.group(2))}
        # the starting life total is 20 in every game the engine plays
        if (m := re.fullmatch(r'MoreThanStartingLifeTotalCondition\.(ONE|SEVEN|TEN|FIFTEEN)', arg)):
            n = {'ONE': 1, 'SEVEN': 7, 'TEN': 10, 'FIFTEEN': 15}[m.group(1)]
            return {'c': 'life_compare', 'who': 'you', 'cmp': 'OR_GREATER', 'n': 20 + n}
        if (h := card_handlers.condition(self, arg)) is not None:
            return h
        raise Unsupported('condition ' + arg)

    def filter_message(self, arg):
        """a filter argument's message (`filter.getMessage()`): a field of the card's, a `StaticFilters` one, or a
        `new FilterX("…")`; a filter class made without one has its default"""
        arg = arg.strip()
        defaults = {'FilterSpell': 'spell', 'FilterInstantOrSorcerySpell': 'instant or sorcery spell',
                    'FilterCreatureSpell': 'creature spell'}
        m = re.fullmatch(r'new (Filter\w+)\((?:"((?:[^"\\]|\\.)*)")?\)', arg)
        if not m:
            name = arg[len('StaticFilters.'):] if arg.startswith('StaticFilters.') else arg
            text = open(STATIC_FILTERS).read() if arg.startswith('StaticFilters.') else getattr(self, 'source', '') or ''
            m = re.search(r'\bFilter\w* ' + re.escape(name) + r'\s*=\s*new (Filter\w+)(?:<>)?\((?:"((?:[^"\\]|\\.)*)")?\)', text)
        if not m or (m.group(2) is None and m.group(1) not in defaults):
            raise Unsupported('filter message of ' + arg)
        return json.loads('"' + m.group(2) + '"') if m.group(2) is not None else defaults[m.group(1)]

    def stack_filter_abilities(self, arg):
        """Whether a stack object filter takes abilities too: a `FilterStackObject` (not a `FilterSpell`)"""
        arg = arg.strip()
        if (m := re.fullmatch(r'new (Filter\w+)\(.*\)', arg, re.S)):
            cls = m.group(1)
        else:
            name = arg[len('StaticFilters.'):] if arg.startswith('StaticFilters.') else arg
            text = open(STATIC_FILTERS).read() if arg.startswith('StaticFilters.') else getattr(self, 'source', '') or ''
            m = re.search(r'\b(Filter\w+) ' + re.escape(name) + r'\s*=\s*new (Filter\w+)\(', text)
            if not m:
                raise Unsupported('filter class of ' + arg)
            cls = m.group(2)
        if cls in ('FilterStackObject',):
            return True
        if cls in FILTER_CLASSES and (cls == 'FilterSpell' or cls.endswith('Spell')):
            return False
        raise Unsupported('stack filter class ' + cls)

    def filter(self, arg):
        """a filter argument: a field of the card, a `StaticFilters` one, or `new FilterX(…)`"""
        arg = arg.strip()
        # a copy with another message is the same filter (Conspicuous Snoop's `filter.copy().withMessage("…")`)
        if (m := re.fullmatch(r'(\w+)\.copy\(\)\.withMessage\("[^"]*"\)', arg)) and m.group(1) in self.filters:
            arg = m.group(1)
        name = arg[len('StaticFilters.'):] if arg.startswith('StaticFilters.') else arg
        found = self.filters.get(name)
        # daunt's "creatures with power 2 or less"
        if arg == 'DauntAbility.getFilter()':
            found = [CREATURE, {'p': 'power', 'cmp': 'OR_LESS', 'n': 2}]
        if arg in ('FilterLandPermanent.nonbasicLands()', 'FilterLandPermanent.nonbasicLand()'):
            found = [dict(LAND), {'p': 'not', 'x': {'p': 'supertype', 's': 'BASIC'}}]
        if found is None and re.fullmatch(r'FILTER_\w+', name):
            found = static_filters(self.subtypes).get(name)
        if found is None and (m := re.fullmatch(r'new (Filter\w+)\((.*)\)', arg, re.S)):
            found = filter_object(m.group(1), split_args(m.group(2)), [], self.subtypes)
        if isinstance(found, Unsupported):
            raise found
        if found is None:
            raise Unsupported('filter ' + arg)
        return found

    @staticmethod
    def strip_setters(expr):
        """chained setters that only change texts or hints: `….setText("…")`, `….addHint(x.getHint())`"""
        expr = expr.strip()
        while expr.endswith(')'):
            depth, i = 0, len(expr) - 1
            while i >= 0:
                depth += {')': 1, '(': -1}.get(expr[i], 0)
                if depth == 0:
                    break
                i -= 1
            m = re.search(r'\.(\w+)$', expr[:i])
            wm = m and m.group(1) == 'addWatcher' and re.fullmatch(r'\(new (\w+)\((?:true|false)?\)\)', expr[i:])
            kept = bool(wm and wm.group(1) in KEPT_WATCHERS)
            if not m or (m.group(1) not in TEXT_SETTERS and not kept):
                break
            expr = expr[:m.start()].strip()
        return expr

    def new_expr(self, expr):
        """`new X(args)`, `X.getInstance()` or a local variable -> (X, [args]) or the variable's object"""
        expr = self.strip_setters(expr)
        # `addEffect((new X(…)))`: parentheses around the whole expression
        while expr.startswith('(') and balanced(expr):
            expr = self.strip_setters(expr[1:-1])
        if expr in self.vars:
            return self.vars[expr]
        # `SpellCastControllerTriggeredAbility.createWithFromZone(effect, filter, optional, fromZone)`
        m = re.fullmatch(r'SpellCastControllerTriggeredAbility\.createWithFromZone\((.*)\)', expr, re.S)
        if m and balanced(expr) and len(a := split_args(m.group(1))) == 4:
            return self.new_expr('new SpellCastControllerTriggeredAbility(Zone.BATTLEFIELD,' + ','.join(a[:3])
                                 + ',SetTargetPointer.NONE,' + a[3] + ')')
        # `ability.copy()`: the same ability again (a double-faced card's back with its front's)
        m = re.fullmatch(r'(\w+)\.copy\(\)', expr)
        if m and isinstance(self.vars.get(m.group(1)), dict):
            return copy.deepcopy(self.vars[m.group(1)])
        m = re.fullmatch(r'new (\w+)\(\)', expr)
        if m and m.group(1) in CUSTOM and CUSTOM[m.group(1)]:
            return triggered(CUSTOM[m.group(1)]())
        # whenever a permanent of the filter you control enters
        m = re.fullmatch(r'new EntersBattlefieldControlledTriggeredAbility\((.*)\)', expr, re.S)
        # (one call, not a chain: `….setDoOnlyOnceEachTurn(true)` is read further on, Baron Strucker)
        if m and balanced(m.group(0)):
            args = split_args(m.group(1))
            # (an emblem's is in the command zone: Koth, Fire of Resistance)
            if args[0].strip() in ('Zone.BATTLEFIELD', 'Zone.COMMAND'):
                args = args[1:]
            # a card in its owner's graveyard (Spit Flame)
            graveyard = args[0].strip() == 'Zone.GRAVEYARD'
            if graveyard:
                args = args[1:]
            pointer = False
            if args and args[-1].strip().startswith('SetTargetPointer.'):
                if args[-1].strip() not in ('SetTargetPointer.PERMANENT', 'SetTargetPointer.NONE'):
                    raise Unsupported('EntersBattlefieldControlledTriggeredAbility(' + m.group(1) + ')')
                pointer = args[-1].strip() == 'SetTargetPointer.PERMANENT'
                args = args[:-1]
            if len(args) not in (2, 3) or (len(args) == 3 and args[2].strip() not in ('true', 'false')):
                raise Unsupported('EntersBattlefieldControlledTriggeredAbility(' + m.group(1) + ')')
            a = triggered({'class': 'EntersBattlefieldAllTriggeredAbility',
                           'java': 'EntersBattlefieldControlledTriggeredAbility',
                           'effects': [self.effect(args[0])], 'filter': self.filter(args[1]) + [YOU],
                           'optional': len(args) == 3 and args[2].strip() == 'true',
                           'set_target_pointer': pointer})
            if graveyard:
                a['on']['graveyard'] = True
            return a
        # `ability.setCostAdjuster(…)` / `.setTargetAdjuster(…)` as an expression (`this.addAbility(ability.set…)`):
        # the statement's, then the ability
        m = re.fullmatch(r'(\w+)\s*(?:\.withFlavorWord\("[^"]*"\))?\s*(\.set(?:Cost|Target)Adjuster\(.*\))', expr, re.S)
        if m and isinstance(self.vars.get(m.group(1)), dict) and balanced(m.group(2)[1:]):
            if not ability_statement(self, m.group(1) + m.group(2), []):
                raise Unsupported('expression ' + expr)
            return self.vars[m.group(1)]
        m = re.fullmatch(r'(\w+)\.getInstance\(\)', expr)
        if m:
            return m.group(1), []
        m = re.fullmatch(r'new (\w+)(?:<>)?\((.*)\)', expr)
        if not m:
            raise Unsupported('expression ' + expr)
        # (a chained call this doesn't read, `….addOtherwiseEffect(…)`, isn't one of the constructor's arguments)
        if '.addOtherwiseEffect(' in expr and not balanced(expr):
            raise Unsupported('expression ' + expr)
        return m.group(1), split_args(m.group(2))

    def value(self, kind, arg):
        if kind == 'int':
            if re.fullmatch(r'[-+]?\d+', arg):
                return int(arg)
        elif kind == 'amount':
            return self.amount(arg)
        elif kind == 'bool':
            if arg in ('true', 'false'):
                return arg == 'true'
        elif kind == 'false':
            if arg == 'false':
                return False
        elif kind == 'no_pointer':
            if arg == 'SetTargetPointer.NONE':
                return None
        elif kind == 'duration_eoc':
            if arg == 'Duration.EndOfCombat':
                return 'EndOfCombat'
            if arg in DURATIONS:
                return DURATIONS[arg]
        elif kind == 'duration':
            if arg in DURATIONS:
                return DURATIONS[arg]
        elif kind == 'filter':
            return self.filter(arg)
        elif kind == 'string':
            # a literal, or a constant of the card's (`rule`); an ability word before the text is text too
            arg = re.sub(r'^AbilityWord\.\w+\.formatWord\(\)\s*\+\s*', '', arg)
            # a reminder text after it (`PartyCount.getReminder()`)
            arg = re.sub(r'\s*\+\s*\w+\.getReminder\(\)$', '', arg)
            if re.fullmatch(r'"(?:[^"\\]|\\.)*"(?:\s*\+\s*"(?:[^"\\]|\\.)*")*', arg) or arg == 'null' or re.fullmatch(r'[a-z]\w*', arg):
                return None
            # (with a local ability's rule in it: Inevitable End's `"… has \"" + triggeredAbility.getRule() + "\""`)
            part = r'(?:"(?:[^"\\]|\\.)*"|[a-z]\w*\.getRule\(\))'
            if re.fullmatch(part + r'(?:\s*\+\s*' + part + r')*', arg):
                return None
        elif kind == 'effect':
            return None if arg == 'null' else self.effect(arg)
        elif kind == 'ability':
            return self.ability(arg)
        elif kind == 'count':
            if arg in COUNTS:
                return COUNTS[arg]
        elif kind == 'life_cost':
            m = re.fullmatch(r'new PayLifeCost\((\d+)\)', arg)
            if m:
                return int(m.group(1))
        elif kind == 'target_controller':
            if arg in TARGET_CONTROLLERS:
                return TARGET_CONTROLLERS[arg]
        elif kind == 'step_controller':
            if arg in TARGET_CONTROLLERS:
                return TARGET_CONTROLLERS[arg]
            # the controller of the permanent the source is attached to (Super Intelligence)
            if arg == 'TargetController.CONTROLLER_ATTACHED_TO':
                return 'attached_controller'
            if arg == 'TargetController.ENCHANTED':
                return 'enchanted'
        elif kind == 'condition':
            # (`EntersBattlefieldAbility(effect, null, …)`: none)
            return None if arg == 'null' else self.condition(arg)
        elif kind == 'zone':
            if arg in ('Zone.BATTLEFIELD',):
                return None
        elif kind == 'counter_type':
            if arg in COUNTERS:
                return COUNTERS[arg]
        elif kind == 'outcome':
            if re.fullmatch(r'Outcome\.\w+', arg):
                return None
        elif kind == 'aura':
            if arg in ('AttachmentType.AURA', 'AttachmentType.EQUIPMENT'):
                return None
        elif kind == 'aura_or_null':
            # (null: the attachment type only words the text, "has" for "equipped creature has": Web-Shooters)
            if arg in ('AttachmentType.AURA', 'AttachmentType.EQUIPMENT', 'null'):
                return None
        elif kind == 'untap_duration':
            # for as long as you control the source (`DontUntapInControllersUntapStepTargetEffect`)
            if arg == 'Duration.WhileControlled':
                return 'WhileControlled'
        elif kind == 'untap_all_duration':
            if arg in ('Duration.WhileOnBattlefield', 'Duration.UntilYourNextTurn'):
                return DURATIONS[arg]
        elif kind == 'while_on_battlefield':
            if arg == 'Duration.WhileOnBattlefield':
                return None
        elif kind == 'while_on_battlefield_or_custom':
            if arg in ('Duration.WhileOnBattlefield', 'Duration.Custom'):
                return None
        elif kind == 'subtype':
            if re.fullmatch(r'SubType\.\w+', arg):
                return subtype_names()[arg[8:]]
        elif kind == 'this':
            if arg == 'this':
                return None
        elif kind == 'mana_costs':
            m = re.fullmatch(r'new ManaCostsImpl<>\("(\{[^"]*\})"\)', arg)
            if m:
                return m.group(1)
        elif kind == 'cost_text':
            if re.fullmatch(r'"(\{[^"]*\})"', arg):
                return arg[1:-1]
        elif kind == 'cost':
            return [self.cost(arg)]
        elif kind == 'counter':
            m = re.fullmatch(r'(CounterType\.\w+)\.createInstance\((\d*)\)', arg)
            if m and m.group(1) in COUNTERS:
                return {'name': COUNTERS[m.group(1)], 'amount': int(m.group(2) or 1)}
        elif kind == 'creature_token':
            return self.creature_token(arg)
        elif kind == 'cast_adjustment':
            if arg in ('CastManaAdjustment.NONE', 'CastManaAdjustment.AS_THOUGH_ANY_MANA_TYPE',
                       'CastManaAdjustment.AS_THOUGH_ANY_MANA_COLOR'):
                return arg != 'CastManaAdjustment.NONE'
        elif kind == 'token':
            # (a token class may be named with its package: Vitu-Ghazi Guildmage's
            # `new mage.game.permanent.token.CentaurToken()`)
            m = re.fullmatch(r'new (?:mage\.game\.permanent\.token\.)?(\w+Token)\(\)', arg)
            if m:
                return token(m.group(1))
            # `GoblinToken(true)`, `MinotaurToken(true)`: the same token with haste
            if arg in ('new GoblinToken(true)', 'new MinotaurToken(true)'):
                out = token(arg[4:-6])
                out['abilities'] = out['abilities'] + [{'class': 'HasteAbility'}]
                return out
        raise Unsupported('argument ' + arg)

    def cost(self, expr):
        if isinstance(self.vars.get(expr.strip()), dict) and self.vars[expr.strip()].get('class', '').endswith('Cost'):
            return self.vars[expr.strip()]
        if (m := re.fullmatch(r'new VariableManaCost\(VariableCostType\.NORMAL\)', canonical(expr))):
            return {'class': 'ManaCost', 'cost': '{X}'}
        # custom cost written in Rust (`Handler::pay_cost`)
        if (m := re.fullmatch(r'new (\w+)\((.*)\)', canonical(expr), re.S)):
            if (h := card_handlers.pay_cost(self, m.group(1), split_args(m.group(2)) if m.group(2).strip() else [])) is not None:
                return h
        # collect evidence N (Forensic Researcher; not with the source's exile zone)
        if (m := re.fullmatch(r'new CollectEvidenceCost\((\d+)\)', canonical(expr))):
            return {'class': 'CollectEvidenceCost', 'amount': int(m.group(1))}
        if (m := re.fullmatch(r'new DiscardXTargetCost\((.+)\)\.withRandom\(\)', canonical(expr))):
            c = self.cost('new DiscardXTargetCost(' + m.group(1) + ')')
            c['random'] = True
            return c
        # "exile N cards from your graveyard" (Emeritus of Ideation; not with the source's exile zone)
        # (`(n, n)`: exactly n, Egon, God of Death's)
        if (m := re.fullmatch(r'new ExileFromGraveCost\(new TargetCardInYourGraveyard\((\d+)(?:,\1)?\)\)(?:\.withSourceExileZone\(false\))?',
                              canonical(expr))):
            return {'class': 'ExileFromGraveCost', 'amount': int(m.group(1))}
        # "exile N cards of the filter from your graveyard" ((n, n, filter): exactly n; a text argument only names
        # the cost in the rule)
        if (m := re.fullmatch(r'new ExileFromGraveCost\(new TargetCardInYourGraveyard\((?:(\d+),(?:(\d+),)?)?(.*?)\)(?:,"[^"]*")?(?:,(?:true|false))?\)'
                              r'(?:\.withSourceExileZone\((?:true|false)\))?', canonical(expr))) \
                and (m.group(2) is None or m.group(2) == m.group(1)) and not re.fullmatch(r'\d+', m.group(3)):
            out = {'class': 'ExileFromGraveCost', 'amount': int(m.group(1) or 1)}
            if m.group(3):
                out['filter'] = [p for p in self.filter(m.group(3)) if p != {'p': 'owner', 'who': 'you'}]
            return out
        # "exile a creature you control" (The Soul Stone; not into the source's exile zone)
        if (m := re.fullmatch(r'new ExileTargetCost\(new TargetControlledPermanent\((StaticFilters\.\w+)\)\)'
                              r'\.withSourceExileZone\(false\)', canonical(expr))):
            return {'class': 'ExileTargetCost', 'filter': self.filter(m.group(1))}
        # a spell's "as an additional cost, exile a creature you control" (Necrotic Fumes): Java exiles it into the
        # spell's own exile zone, which nothing of a sorcery reads again
        if (m := re.fullmatch(r'new ExileTargetCost\(new TargetControlledPermanent\((StaticFilters\.\w+)\)\)', canonical(expr))) \
                and 'this.getSpellAbility().addCost(new ExileTargetCost(' in (getattr(self, 'source', '') or ''):
            return {'class': 'ExileTargetCost', 'filter': self.filter(m.group(1))}
        # permanent `ExileTargetCost` when the card never reads back the exiled card (`Altar of Bhaal`, `City of Shadows`, etc.)
        if (m := re.fullmatch(r'new ExileTargetCost\(new TargetControlledPermanent\((?:1,1,)?([^,()]+)(?:,true)?\)\)', canonical(expr))) \
                and 'ExileZone' not in (getattr(self, 'source', '') or '') \
                and 'getPermanents()' not in (getattr(self, 'source', '') or ''):
            return {'class': 'ExileTargetCost', 'filter': self.filter(m.group(1))}
        # Ormos, Archive Keeper: "discard three cards with different names" (its `TargetCardInHand(3, …)` leaves out
        # the names already chosen)
        if canonical(expr) == 'new DiscardTargetCost(new OrmosArchiveKeeperTarget())' \
                and 'class OrmosArchiveKeeperTarget extends TargetCardInHand' in (getattr(self, 'source', '') or ''):
            return {'class': 'DiscardCardCost', 'filter': [], 'amount': 3, 'different_names': True}
        # "discard a card (of the filter)"
        if (m := re.fullmatch(r'new DiscardTargetCost\(new TargetCardInHand\((?!\d)(.*)\)\)', canonical(expr))):
            return {'class': 'DiscardCardCost', 'filter': self.filter(m.group(1)) if m.group(1) else []}
        cls, args = self.new_expr(expr)
        if cls == 'ManaCostsImpl' and len(args) == 1:
            cost_s = args[0].strip()
            while cost_s.startswith('(') and cost_s.endswith(')') and balanced(cost_s):
                cost_s = cost_s[1:-1].strip()
            if re.fullmatch(r'"[^"]*"', cost_s):
                return {'class': 'ManaCost', 'cost': cost_s[1:-1]}
        if cls == 'ColoredManaCost' and len(args) == 1 and (n := re.fullmatch(r'ColoredManaSymbol\.([WUBRG])', args[0].strip())):
            return {'class': 'ManaCost', 'cost': '{' + n.group(1) + '}'}
        if cls == 'GenericManaCost' and len(args) == 1 and re.fullmatch(r'\d+', args[0]):
            return {'class': 'ManaCost', 'cost': '{' + args[0] + '}'}
        if cls in ('TapSourceCost', 'UntapSourceCost', 'SacrificeSourceCost', 'ExileSourceCost', 'ExileSourceFromGraveCost', 'ForageCost', 'ExertSourceCost', 'DiscardSourceCost',
                   'ReturnToHandFromBattlefieldSourceCost', 'SacrificeAttachmentCost', 'UnattachCost', 'ExileAttachmentCost') and not args:
            return {'class': cls}
        if cls == 'ExileOpponentsCardFromExileToGraveyardCost' and len(args) == 1 and args[0].strip() in ('true', 'false'):
            return {'class': cls}
        # `RemoveCounterCost(target[, counterType[, amount]])`: remove `amount` counters (of `counterType`, or any
        # counter type when omitted/null) from among up to `max` permanents of the filter
        if cls == 'RemoveCounterCost' and 1 <= len(args) <= 3:
            c_arg = args[1].strip() if len(args) >= 2 else 'null'
            a_arg = args[2].strip() if len(args) >= 3 else '1'
            if (c_arg == 'null' or c_arg in COUNTERS) and a_arg.isdigit():
                counter_name = '' if c_arg == 'null' else COUNTERS[c_arg]
                amount = int(a_arg)
                targ = re.sub(r'\.withNotTarget\(true\)$', '', canonical(args[0]))
                parsed = None
                if targ == 'new TargetControlledCreaturePermanent()':
                    parsed = ([CREATURE], 1, False)
                elif (n := re.fullmatch(r'new TargetControlledCreaturePermanent\(1,(\d+)\)', targ)):
                    parsed = ([CREATURE], int(n.group(1)), False)
                elif targ == 'new TargetControlledPermanent()':
                    parsed = ([], 1, False)
                elif (n := re.fullmatch(r'new TargetControlledPermanent\(1,(\d+),(.*?)(?:,(?:true|false))?\)', targ)):
                    parsed = (self.filter(n.group(2)), int(n.group(1)), False)
                elif (n := re.fullmatch(r'new TargetControlledPermanent\((.*)\)', targ)) and ',' not in n.group(1):
                    parsed = (self.filter(n.group(1)), 1, False)
                elif (n := re.fullmatch(r'new TargetPermanent\(1,(\d+),(.*?)(?:,(?:true|false))?\)', targ)):
                    parsed = (self.filter(n.group(2)), int(n.group(1)), True)
                elif (n := re.fullmatch(r'new TargetPermanent\((.*)\)', targ)) and ',' not in n.group(1):
                    parsed = (self.filter(n.group(1)), 1, True)
                if parsed is not None:
                    filt, max_t, any_ctrl = parsed
                    out = {'class': 'RemoveCountersFromAmongCost', 'filter': filt, 'counter': counter_name,
                           'amount': amount, 'max': max_t}
                    if any_ctrl:
                        out['any_controller'] = True
                    return out
        if cls == 'PutCountersSourceCost' and len(args) == 1:
            return {'class': cls, 'counter': self.value('counter', args[0].strip())}
        # remove n counters of any kinds
        if cls == 'RemoveCountersSourceCost' and len(args) == 1 and args[0].strip().isdigit():
            return {'class': 'RemoveAnyCountersSourceCost', 'amount': int(args[0])}
        if cls == 'RemoveCountersSourceCost' and len(args) == 1:
            return {'class': cls, 'counter': self.value('counter', args[0].strip())}
        # "{2}, Pay 2 life" (`CompositeCost`): both, the first first; spliced into the cost list it's in
        # (`flatten_composite_costs`)
        if cls == 'CompositeCost' and len(args) == 3 and re.fullmatch(r'"[^"]*"', args[2].strip()):
            return {'class': cls, 'costs': [self.cost(args[0]), self.cost(args[1])]}
        if cls == 'OrCost' and len(args) == 3 and re.fullmatch(r'"[^"]*"', args[0].strip()):
            return {'class': cls, 'costs': [self.cost(args[1]), self.cost(args[2])]}
        if cls == 'ExileFromTopOfLibraryCost' and len(args) == 1 and args[0].strip().isdigit():
            return {'class': cls, 'amount': int(args[0].strip())}
        if cls == 'GainLifeOpponentCost' and len(args) == 1 and args[0].strip().isdigit():
            return {'class': cls, 'amount': int(args[0].strip())}
        if cls == 'TapTargetCost' and len(args) == 1:
            # (n, n, filter, notTarget): exactly n
            n = re.fullmatch(r'new TargetControlledPermanent\((\d+),(\d+),(.*),(?:true|false)\)', canonical(args[0]))
            if n and n.group(1) == n.group(2):
                return {'class': cls, 'filter': self.filter(n.group(3)), 'amount': int(n.group(1))}
            n = re.fullmatch(r'new TargetControlledPermanent\((?:(\d+),)?(.*)\)', args[0].strip())
            if n:
                return {'class': cls, 'filter': self.filter(n.group(2)), 'amount': int(n.group(1) or 1)}
            return {'class': cls, 'filter': self.filter(args[0]), 'amount': 1}
        # "untap N tapped creatures you control" (Halo Fountain)
        if cls == 'UntapTargetCost' and len(args) == 1:
            n = re.fullmatch(r'new TargetControlledPermanent\((?:(\d+),)?(\w+)\)', args[0].strip())
            if n:
                return {'class': cls, 'filter': self.filter(n.group(2)), 'amount': int(n.group(1) or 1)}
        if cls == 'TapTargetCost' and len(args) == 2 and re.fullmatch(r'\d+', args[0].strip()):
            return {'class': cls, 'filter': self.filter(args[1]), 'amount': int(args[0])}
        # "As an additional cost to cast this spell, you may sacrifice any number of …"
        # Merchant's Dockhand's own cost class: tap X untapped artifacts you control
        # "remove X (any number of, one or more) counters of the kind from {this}": X announced (min, then up to the
        # counters it has); a text argument only names the cost in the rule
        if cls == 'RemoveVariableCountersSourceCost' and 1 <= len(args) <= 3 and args[0].strip() in COUNTERS \
                and all(re.fullmatch(r'\d+|"[^"]*"', a.strip()) for a in args[1:]):
            mins = [int(a) for a in args[1:] if a.strip().isdigit()]
            return {'class': 'RemoveXCountersSourceCost', 'counter': COUNTERS[args[0].strip()],
                    'min': mins[0] if mins else 0}
        if cls == 'PayVariableLifeCost' and len(args) <= 1 and (not args or args[0].strip() in ('true', 'false')):
            return {'class': 'PayVariableLifeCost', 'additional': bool(args and args[0].strip() == 'true')}
        if cls == 'PayVariableEnergyCost' and not args:
            return {'class': 'PayVariableEnergyCost'}
        if cls == 'DiscardXTargetCost' and 1 <= len(args) <= 2 and (len(args) == 1 or args[1].strip() in ('true', 'false')):
            out = {'class': 'DiscardXTargetCost', 'filter': self.filter(args[0]),
                   'additional': len(args) == 2 and args[1].strip() == 'true'}
            if '.withRandom()' in expr:
                out['random'] = True
            return out
        if cls == 'TapXTargetCost' and not args:
            return {'class': 'TapXTargetCost', 'filter': [type_pred('ARTIFACT')]}
        if cls == 'SacrificeXTargetCost' and len(args) == 1:
            return {'class': cls, 'filter': self.filter(args[0])}
        if cls == 'SacrificeXTargetCost' and len(args) == 2 and args[1].strip() in ('true', 'false'):
            return {'class': cls, 'filter': self.filter(args[0])}
        if cls == 'SacrificeXTargetCost' and len(args) == 3 and args[1].strip() in ('true', 'false') \
                and re.fullmatch(r'\d+', args[2].strip()):
            out = {'class': cls, 'filter': self.filter(args[0])}
            if int(args[2].strip()) > 0:
                out['min'] = int(args[2].strip())
            return out
        if cls == 'TapVariableTargetCost' and len(args) in (1, 3):
            return {'class': cls, 'filter': self.filter(args[0])}
        if cls == 'SacrificeTargetCost' and len(args) == 1:
            n_sac = re.fullmatch(r'new TargetSacrifice\((\d+),([^,]+)\)', canonical(args[0]))
            if n_sac:
                return {'class': cls, 'filter': self.filter(n_sac.group(2)), 'amount': int(n_sac.group(1))}
            return {'class': cls, 'filter': self.filter(args[0])}
        if cls == 'SacrificeTargetCost' and len(args) == 2 and re.fullmatch(r'\d+', args[0].strip()):
            return {'class': cls, 'filter': self.filter(args[1]), 'amount': int(args[0])}
        if cls == 'RevealDragonFromHandCost' and not args:
            return {'class': cls}
        if cls == 'RevealSourceFromYourHandCost' and not args:
            return {'class': 'RevealSourceFromHandCost'}
        if cls in ('RevealTargetFromHandCost', 'ExileFromHandCost') and len(args) in (1, 2):
            set_x = False
            if len(args) == 2:
                if cls != 'ExileFromHandCost' or args[1].strip() not in ('true', 'false'):
                    raise Unsupported('cost ' + cls)
                set_x = args[1].strip() == 'true'
            # `new TargetCardInHand(2, filter)` (two-arg exact count: Allosaurus Rider, Commandeer, Force spells)
            n2 = re.fullmatch(r'new TargetCardInHand\((\d+),([^,]+)\)', canonical(args[0]))
            if n2 and cls == 'ExileFromHandCost':
                out = {'class': cls, 'filter': self.filter(n2.group(2))}
                if int(n2.group(1)) != 1:
                    out['amount'] = int(n2.group(1))
                if set_x:
                    out['set_x_from_cmc'] = True
                return out
            n = re.fullmatch(r'new TargetCardInHand\((?:(\d+),(\d+|Integer\.MAX_VALUE),)?(.*)\)', canonical(args[0]))
            if n:
                out = {'class': cls, 'filter': self.filter(n.group(3))}
                lo, hi = (n.group(1), n.group(2)) if n.group(1) else ('1', '1')
                if cls == 'RevealTargetFromHandCost':
                    out['min'], out['max'] = int(lo), 99 if hi == 'Integer.MAX_VALUE' else int(hi)
                elif lo != hi:
                    raise Unsupported('cost ' + cls)
                else:
                    if int(lo) != 1:
                        out['amount'] = int(lo)
                    if set_x:
                        out['set_x_from_cmc'] = True
                return out
        # "discard two cards"
        if cls == 'DiscardTargetCost' and len(args) == 1 \
                and (n := re.fullmatch(r'new TargetCardInHand\((\d+),(.*)\)', canonical(args[0]))):
            return {'class': 'DiscardCardCost', 'filter': self.filter(n.group(2)), 'amount': int(n.group(1))}
        if cls == 'DiscardCardCost' and len(args) <= 2:
            if not args:
                return {'class': cls, 'filter': []}
            if len(args) == 1 and args[0].strip() in ('true', 'false'):
                out = {'class': cls, 'filter': []}
                if args[0].strip() == 'true':
                    out['random'] = True
                return out
            if len(args) == 1:
                return {'class': cls, 'filter': self.filter(args[0])}
            if len(args) == 2 and args[1].strip() in ('true', 'false'):
                out = {'class': cls, 'filter': self.filter(args[0])}
                if args[1].strip() == 'true':
                    out['random'] = True
                return out
        if cls == 'BeholdCost' and len(args) == 1 and (m := re.fullmatch(r'SubType\.(\w+)', args[0].strip())):
            return {'class': cls, 'subtype': subtype_names()[m.group(1)]}
        if cls == 'DiscardHandCost' and not args:
            return {'class': cls}
        if cls == 'BeholdAndExileCost' and len(args) == 1 and (m := re.fullmatch(r'SubType\.(\w+)', args[0].strip())):
            return {'class': cls, 'subtype': subtype_names()[m.group(1)]}
        if cls == 'PayEnergyCost' and len(args) == 1 and re.fullmatch(r'\d+', args[0]):
            return {'class': cls, 'amount': int(args[0])}
        # Plumb the Forbidden's own cost class: "you may sacrifice one or more creatures. When you do, copy this spell
        # for each creature sacrificed this way" (a `SacrificeTargetCost` of `TargetSacrifice(0, MAX, ...)` whose `pay`
        # fires a reflexive `CopySourceSpellEffect(sacrificed)`)
        if cls == 'PlumbTheForbiddenCost' and not args:
            src = getattr(self, 'source', '') or ''
            if 'new TargetSacrifice(0, Integer.MAX_VALUE, StaticFilters.FILTER_CONTROLLED_CREATURES)' in src \
                    and 'new CopySourceSpellEffect(sacrificed)' in src:
                return {'class': 'SacrificeAnyNumberCopyCost',
                        'filter': self.filter('StaticFilters.FILTER_CONTROLLED_CREATURES')}
        if cls == 'MillCardsCost' and len(args) == 1 and re.fullmatch(r'\d+', args[0]):
            return {'class': cls, 'amount': int(args[0])}
        # ward—pay life equal to {this}'s power
        if cls == 'PayLifeCost' and len(args) == 2 and args[0].strip() == 'SourcePermanentPowerValue.NOT_NEGATIVE' \
                and args[1].strip() == '"life equal to {this}\'s power"':
            return {'class': 'PayLifeSourcePowerCost'}
        if cls == 'PayLifeCost' and len(args) == 2 and re.fullmatch(r'"(?:[^"\\]|\\.)*"', args[1].strip()):
            return {'class': 'PayLifeDynamicCost', 'amount': self.amount(args[0])}
        # "put the top card of your library into your graveyard" (one)
        if cls == 'MillCardsCost' and not args:
            return {'class': cls, 'amount': 1}
        if cls == 'PayLifeCost' and len(args) == 1 and re.fullmatch(r'\d+', args[0]):
            return {'class': cls, 'amount': int(args[0])}
        if cls == 'WaterbendCost' and len(args) == 1 and re.fullmatch(r'\d+', args[0]):
            return {'class': cls, 'amount': int(args[0])}
        if cls == 'BlightCost' and len(args) == 1 and re.fullmatch(r'\d+', args[0]):
            return {'class': cls, 'amount': int(args[0])}
        if cls == 'TapAttachedCost' and not args:
            return {'class': 'TapAttachedCost'}
        if cls == 'ExileXFromYourGraveCost' and len(args) in (1, 2):
            return {'class': 'ExileXFromYourGraveCost', 'filter': self.filter(args[0])}
        if cls == 'ReturnToHandChosenControlledPermanentCost' and len(args) == 1 \
                and args[0].strip() == 'new TargetControlledCreaturePermanent()':
            return {'class': cls, 'filter': [dict(CREATURE)], 'amount': 1}
        if cls == 'ReturnToHandChosenControlledPermanentCost' and len(args) == 1 \
                and (t := re.fullmatch(r'new TargetControlledPermanent\((.*)\)', args[0].strip(), re.S)):
            targs = split_args(t.group(1))
            if not targs:
                return {'class': cls, 'filter': [], 'amount': 1}
            if len(targs) == 1:
                return {'class': cls, 'filter': self.filter(targs[0]), 'amount': 1}
            if len(targs) == 4 and targs[0] == targs[1] and targs[0].isdigit() and targs[3].strip() in ('true', 'false'):
                return {'class': cls, 'filter': self.filter(targs[2]), 'amount': int(targs[0])}
        raise Unsupported('cost ' + expr)

    def cost_adjuster(self, cls):
        """`COST_ADJUSTERS[cls]` as the engine's cost: the amount, and the condition it needs"""
        amount, cond = COST_ADJUSTERS[cls]
        out = {'class': 'CostAdjusterReduction',
               'amount': amount if isinstance(amount, (int, dict)) else self.amount(amount)}
        if cond is not None:
            out['condition'] = cond if isinstance(cond, dict) else self.condition(cond)
        return out

    def mana_builder(self, expr):
        """what a `ConditionalManaBuilder` lets its mana be spent on, as `ConditionalManaAbility` fields"""
        expr = expr.strip()
        # a field of the card's (`private final ConditionalManaBuilder manaBuilder = new …;`)
        if re.fullmatch(r'[a-z]\w*', expr) and (f := re.search(
                r'ConditionalManaBuilder\s+' + expr + r'\s*=\s*(.*?);', getattr(self, 'source', '') or '', re.S)):
            expr = canonical(f.group(1).strip())
        if (b := re.fullmatch(r'new ConditionalSpellManaBuilder\((.*)\)', expr, re.S)):
            return {'filter': self.filter(b.group(1))}
        if expr == 'new InstantOrSorcerySpellManaBuilder()':
            return {'filter': [{'p': 'or', 'xs': [type_pred('INSTANT'), type_pred('SORCERY')]}]}
        if (b := re.fullmatch(r'new (\w+)\(\)', expr)) and b.group(1) in MANA_BUILDERS:
            return dict(MANA_BUILDERS[b.group(1)])
        if canonical(expr) in MANA_BUILDERS_MORE:
            return json.loads(json.dumps(MANA_BUILDERS_MORE[canonical(expr)]))
        # a card's own builder that makes `CreatureCastConditionalMana` (Herd Heirloom)
        if (b := re.fullmatch(r'new (\w+ManaBuilder)\(\)', expr)) and re.search(
                r'class ' + b.group(1) + r' extends ConditionalManaBuilder \{\s*@Override\s*public ConditionalMana '
                r'build\(Object\.\.\. options\) \{\s*return new CreatureCastConditionalMana\(this\.mana\);',
                getattr(self, 'source', '')):
            return {'filter': [type_pred('CREATURE')]}
        # a builder written in Rust (`Handler::spend`)
        if (h := card_handlers.spend(self, expr)):
            return {'filter': [], 'spend': h}
        raise Unsupported('mana builder ' + expr)

    def conditional_mana(self, cls, args):
        """conditional mana abilities the forms above leave out: any cost, any builder (a card's own with a spend
        handler, or a field of the card's), {C}, several kinds, any color; `SimpleManaAbility` and
        `ActivateIfConditionManaAbility` with an `AddConditional…ManaEffect`. None if it isn't one"""
        args = [a.strip() for a in args]
        cond = None
        one_choice = False
        tap = 'new TapSourceCost()'
        if cls in ('SimpleManaAbility', 'ActivateIfConditionManaAbility'):
            if args and args[0] == 'Zone.BATTLEFIELD':
                args = args[1:]
            if cls == 'ActivateIfConditionManaAbility':
                if len(args) != 3:
                    return None
                cond, args = args[2], args[:2]
            if len(args) != 2:
                return None
            m = re.fullmatch(r'new (AddConditionalColorlessManaEffect|AddConditionalManaEffect|'
                             r'AddConditionalManaOfAnyColorEffect)\((.*)\)', canonical(args[0]), re.S)
            if not m:
                return None
            eargs = [x.strip() for x in split_args(m.group(2))]
            if len(eargs) != 2:
                return None
            cost, builder = args[1], eargs[1]
            if m.group(1) == 'AddConditionalColorlessManaEffect' and eargs[0].isdigit():
                mana, amount = {'colored': [0] * 5, 'colorless': int(eargs[0])}, None
            elif m.group(1) == 'AddConditionalManaEffect':
                mana, amount = self.java_mana(eargs[0]), None
            elif m.group(1) == 'AddConditionalManaOfAnyColorEffect' and eargs[0].isdigit():
                # (the effect's `int` constructor is `oneChoice`)
                mana, amount, one_choice = None, int(eargs[0]), True
            else:
                return None
        elif cls == 'ConditionalColoredManaAbility' and len(args) in (2, 3):
            cost = args[0] if len(args) == 3 else tap
            mana, amount, builder = self.java_mana(args[-2]), None, args[-1]
        elif cls == 'ConditionalColorlessManaAbility' and len(args) in (2, 3) and args[-2].isdigit():
            cost = args[0] if len(args) == 3 else tap
            mana, amount, builder = {'colored': [0] * 5, 'colorless': int(args[-2])}, None, args[-1]
        elif cls == 'ConditionalAnyColorManaAbility' and len(args) in (2, 3, 4) and args[-1] not in ('true', 'false') \
                or cls == 'ConditionalAnyColorManaAbility' and len(args) == 4 and args[3] in ('true', 'false'):
            if len(args) == 4:
                one_choice, args = args[3] == 'true', args[:3]
            cost = args[0] if len(args) == 3 else tap
            if not args[-2].isdigit():
                return None
            mana, amount, builder = None, int(args[-2]), args[-1]
        else:
            return None
        out = {'class': 'ConditionalManaAbility'}
        if mana is None and amount is None:
            return None
        if mana is not None:
            kinds = [k for k, n in enumerate(mana['colored']) if n]
            if not mana['colorless'] and len(kinds) == 1:
                out['color'], out['amount'] = 'WUBRG'[kinds[0]], mana['colored'][kinds[0]]
            elif mana['colorless'] and not kinds:
                out['colorless'], out['amount'] = True, mana['colorless']
            elif kinds or mana['colorless']:
                out['mana'] = mana
            else:
                return None
        else:
            out['amount'] = amount
            # two or more in any combination of colors, unless it's one choice of a color
            if amount > 1 and not one_choice:
                out['combination'] = True
        costs, no_tap = self.mana_cost_part(cost)
        out['cost'] = costs
        if no_tap:
            out['no_tap'] = True
        out.update(self.mana_builder(builder))
        if cond is not None:
            out['condition'] = self.condition(cond)
        return out

    def mana_ability(self, cls, args):
        """the mana abilities that make one kind of mana for a cost: None if it isn't one"""
        args = [a.strip() for a in args]
        if cls in ('SimpleManaAbility', 'ActivateIfConditionManaAbility') and args and args[0] == 'Zone.BATTLEFIELD':
            args = args[1:]
        if args:
            args[0] = getattr(self, 'sources', {}).get(args[0].strip(), args[0])
        # "{T}: Add one mana of any color. Spend this mana only to …" (the tap is the default cost)
        if cls == 'ConditionalAnyColorManaAbility' and len(args) in (2, 3, 4) and args[-1] not in ('true', 'false') \
                or cls == 'ConditionalAnyColorManaAbility' and len(args) == 4 and args[3] in ('true', 'false'):
            rest = args[:3] if len(args) == 4 else args
            cost = rest[0] if len(rest) == 3 else 'new TapSourceCost()'
            amount, builder = rest[-2], rest[-1]
            if not re.fullmatch(r'\d+', amount):
                return None
            out = {'class': 'ConditionalManaAbility', 'amount': int(amount)}
            # `oneChoice` false (the default): two or more in any combination of colors
            if int(amount) > 1 and not (len(args) == 4 and args[3] == 'true'):
                out['combination'] = True
            if cost != 'new TapSourceCost()':
                # another cost (Orb of Dragonkind's {1}, its {T} added after)
                if not re.fullmatch(r'new (GenericManaCost\(\d+\)|ManaCostsImpl<>\("[^"]*"\))', cost):
                    return None
                out['cost'], out['no_tap'] = self.mana_cost_part(cost)
                if not out['no_tap']:
                    return None
            out.update(self.mana_builder(builder))
            return out
        # "{T}: Add {C}. Spend this mana only to …"
        if cls == 'ConditionalColorlessManaAbility' and len(args) == 2 and re.fullmatch(r'\d+', args[0]):
            out = {'class': 'ConditionalManaAbility', 'colorless': True, 'amount': int(args[0])}
            out.update(self.mana_builder(args[1]))
            return out
        if cls != 'SimpleManaAbility' or len(args) not in (2, 3):
            return None
        mana, cost = args[0], args[1]
        net = args[2] if len(args) == 3 else None
        b = re.fullmatch(r'new BasicManaEffect\((.*)\)', mana)
        if b and net is None and len(split_args(b.group(1))) == 2:
            mana, net = [x.strip() for x in split_args(b.group(1))]
        elif b:
            mana = b.group(1).strip()
        m = re.fullmatch(r'Mana\.(White|Blue|Black|Red|Green|Colorless)Mana\((\d+)\)', mana)
        # `new Mana(ManaType.GREEN, 2)` (Find the Path's granted "{T}: Add {G}{G}")
        if not m and (t := re.fullmatch(r'new Mana\(\s*ManaType\.(WHITE|BLUE|BLACK|RED|GREEN|COLORLESS)\s*,\s*(\d+)\s*\)', mana)):
            m = re.fullmatch(r'(\w+) (\d+)', t.group(1).capitalize() + ' ' + t.group(2))
        if m:
            color, n = m.group(1), int(m.group(2))
        else:
            fixed = self.java_mana(mana)
            if fixed is None:
                return None
            colors = [i for i, amount in enumerate(fixed['colored']) if amount]
            if fixed['colorless'] and not colors:
                color, n = 'Colorless', fixed['colorless']
            elif not fixed['colorless'] and len(colors) == 1:
                color, n = 'WUBRG'[colors[0]], fixed['colored'][colors[0]]
                color = {'W': 'White', 'U': 'Blue', 'B': 'Black', 'R': 'Red', 'G': 'Green'}[color]
            else:
                return None
        if color == 'Colorless':
            out = {'class': 'ColorlessManaAbility', 'amount': n}
        else:
            out = {'class': 'ColoredManaAbility', 'color': COLOR_LETTERS[color], 'amount': n}
        if cost != 'new TapSourceCost()':
            out['cost'], out['no_tap'] = [self.cost(cost)], True
        if net is not None:
            if not out.get('no_tap'):
                return None
            if out['class'] == 'ColoredManaAbility':
                out['net'] = self.amount(net)
        return out

    def java_mana(self, expr):
        """`Mana.RedMana(2)`, `new Mana(ManaType.BLUE, 1)`, `new Mana(w, u, b, r, g, generic, any, colorless)` as an
        engine `Mana` (none for generic or any-color mana)"""
        e = canonical(expr.strip())
        out = {'colored': [0] * 5, 'colorless': 0}
        if (m := re.fullmatch(r'Mana\.(White|Blue|Black|Red|Green|Colorless)Mana\((\d+)\)', e)) \
                or (m := re.fullmatch(r'new Mana\(ManaType\.(WHITE|BLUE|BLACK|RED|GREEN|COLORLESS)(?:,(\d+))?\)', e)):
            k = m.group(1).capitalize()
            n = int(m.group(2) or 1)
            if k == 'Colorless':
                out['colorless'] = n
            else:
                out['colored']['WUBRG'.index(COLOR_LETTERS[k])] = n
            return out
        if (m := re.fullmatch(r'new Mana\(ColoredManaSymbol\.([WUBRG])(?:,(\d+))?\)', e)):
            out['colored']['WUBRG'.index(m.group(1))] = int(m.group(2) or 1)
            return out
        if (m := re.fullmatch(r'new Mana\((\d+),(\d+),(\d+),(\d+),(\d+),(\d+),(\d+),(\d+)\)', e)):
            v = [int(x) for x in m.groups()]
            if v[5] or v[6]:
                return None
            out['colored'], out['colorless'] = v[:5], v[7]
            return out
        return None

    def mana_cost_part(self, cost):
        """a mana ability's cost argument: [] and False for {T}, else its costs and that it doesn't tap"""
        if canonical(cost) == 'new TapSourceCost()':
            return [], False
        return [self.cost(cost)], True

    def more_mana_abilities(self, cls, args):
        """mana abilities with several kinds of mana, any combination, two colors, a choice of colors, once each
        turn, X of one color (`ManaAbility`), and conditional mana of a card's own builder; None if not one"""
        if cls in ('SimpleManaAbility', 'LimitedTimesPerTurnActivatedManaAbility', 'ActivateIfConditionManaAbility') \
                and args and args[0] == 'Zone.BATTLEFIELD':
            args = args[1:]
        if args:
            args[0] = getattr(self, 'sources', {}).get(args[0].strip(), args[0])
        any5 = ['W', 'U', 'B', 'R', 'G']
        # a `ManaEffect` written by hand in Rust (`Handler::mana`)
        if cls == 'SimpleManaAbility' and len(args) == 2 \
                and (h := card_handlers.mana_ability(self, args[0], *self.mana_cost_part(args[1]))) is not None:
            return h

        def make(effect):
            e = canonical(self.strip_setters(effect))
            if (m := re.fullmatch(r'new BasicManaEffect\((.*)\)', e)):
                e = m.group(1)
            if (mana := self.java_mana(e)) is not None:
                return {'k': 'fixed', 'mana': mana}
            if (m := re.fullmatch(r'new AddManaInAnyCombinationEffect\((\d+)\)', e)):
                return {'k': 'combination', 'amount': int(m.group(1)), 'colors': any5}
            # N in any combination of some colors (`(amount, colors…)`: Relic of Sauron)
            if (m := re.fullmatch(r'new AddManaInAnyCombinationEffect\((\d+)((?:,ColoredManaSymbol\.[WUBRG])+)\)', e)):
                return {'k': 'combination', 'amount': int(m.group(1)),
                        'colors': [c[-1] for c in m.group(2).split(',') if c]}
            # X in any combination of some colors (`(amount, netAmount, colors…)`: Vivi Ornitier, Calciform Pools, Dreadship Reef)
            if (m := re.fullmatch(r'new AddManaInAnyCombinationEffect\(([^,]+),(?!ColoredManaSymbol\.)([^,]+)((?:,ColoredManaSymbol\.[WUBRG])+)\)', e)):
                return {'k': 'combination', 'amount': self.amount(m.group(1)),
                        'colors': [c[-1] for c in m.group(3).split(',') if c]}
            if e == 'new AddManaOfTwoDifferentColorsEffect()':
                return {'k': 'two_different'}
            e = self.strip_setters(canonical(e))
            if (m := re.fullmatch(r'new AddManaOfAnyColorEffect\((\d*)\)', e)):
                return {'k': 'any_one_color', 'amount': int(m.group(1) or 1)}
            if (m := re.fullmatch(r'new AddManaOfAnyColorEffect\((\d+),[^,]+,false\)', e)):
                return {'k': 'any_one_color', 'amount': int(m.group(1))}
            if (m := re.fullmatch(r'new AddManaFromColorChoicesEffect\(((?:ManaType\.(?:WHITE|BLUE|BLACK|RED|GREEN),?)+)\)', e)):
                return {'k': 'one_of', 'colors': [COLOR_LETTERS[c.split('.')[1].capitalize()] for c in m.group(1).split(',') if c]}
            if (m := re.fullmatch(r'new DynamicManaEffect\(Mana\.(White|Blue|Black|Red|Green)Mana\(1\),(.*)\)', e)):
                return {'k': 'fixed_x', 'color': COLOR_LETTERS[m.group(1)], 'amount': self.amount(m.group(2))}
            return None

        if cls == 'AnyColorManaAbility' and len(args) == 2 and args[1].strip() == 'true':
            cost, no_tap = self.mana_cost_part(args[0])
            return {'class': 'ManaAbility', 'make': {'k': 'any_one_color', 'amount': 1}, 'cost': cost, 'no_tap': no_tap}
        # "{T}: Add {W}{U}{B}{R}{G}", "{2}: Add two mana in any combination of colors", "Add two mana of different
        # colors"
        if cls == 'SimpleManaAbility' and len(args) == 2 and (k := make(args[0])):
            # (one kind of mana alone is `mana_ability`'s)
            if k['k'] == 'fixed' and sum(1 for n in k['mana']['colored'] + [k['mana']['colorless']] if n) == 1:
                return None
            cost, no_tap = self.mana_cost_part(args[1])
            # "{T}: Add {U} for each …" is a `DynamicManaAbility`; N of any one color for {T}, `mana_ability`'s
            if k['k'] == 'fixed_x':
                out = {'class': 'DynamicManaAbility', 'color': k['color'], 'amount': k['amount']}
                if no_tap:
                    out['cost'], out['no_tap'] = cost, True
                return out
            if k['k'] == 'any_one_color' and not no_tap:
                return {'class': 'AnyColorManaAbility', 'amount': k['amount'], 'cost': cost, 'no_tap': False}
            return {'class': 'ManaAbility', 'make': k, 'cost': cost, 'no_tap': no_tap}
        # "{1}: Add one mana of any color. Activate only once each turn."
        if cls == 'LimitedTimesPerTurnActivatedManaAbility' and len(args) in (2, 3) and (k := make(args[0])):
            if k['k'] == 'fixed_x' or len(args) == 3 and not args[2].isdigit():
                return None
            cost, no_tap = self.mana_cost_part(args[1])
            return {'class': 'ManaAbility', 'make': k, 'cost': cost, 'no_tap': no_tap,
                    'per_turn': int(args[2]) if len(args) == 3 else 1}
        # "{T}: Add {C}{C}{C}. Activate only if …" (one mana of one color is the older class's)
        if cls == 'ActivateIfConditionManaAbility' and len(args) == 3 and (k := make(args[0])) \
                and not (k['k'] == 'fixed' and sum(k['mana']['colored']) + k['mana']['colorless'] == 1
                         and k['mana']['colorless'] == 0) and k['k'] != 'fixed_x':
            cost, no_tap = self.mana_cost_part(args[1])
            return {'class': 'ManaAbility', 'make': k, 'cost': cost, 'no_tap': no_tap,
                    'condition': self.condition(args[2])}
        # "{T}: Add X mana of any one color" / "in any combination of colors"
        # (`new Mana(0, 0, 0, 0, 0, 0, 1, 0)` is one mana of any color too: Azor's Gateway's Sanctum of the Sun)
        if cls == 'DynamicManaAbility' and 3 <= len(args) <= 5 \
                and canonical(args[0]) in ('Mana.AnyMana(1)', 'new Mana(0,0,0,0,0,0,1,0)'):
            # (mana, amount, cost, text[, oneChoice]) or (mana, amount, text)
            if len(args) == 3 and re.fullmatch(r'".*"', args[2], re.S):
                cost, one = 'new TapSourceCost()', False
            elif len(args) >= 4 and re.fullmatch(r'"(?:[^"]|"\s*\+\s*")*"', args[3], re.S):
                cost, one = args[2], len(args) == 5 and args[4] == 'true'
            else:
                return None
            if len(args) == 5 and args[4] not in ('true', 'false'):
                return None
            costs, no_tap = self.mana_cost_part(cost)
            amount = self.amount(args[1])
            k = {'k': 'any_one_color', 'amount': amount} if one else {'k': 'combination', 'amount': amount, 'colors': any5, 'dynamic': True}
            return {'class': 'ManaAbility', 'make': k, 'cost': costs, 'no_tap': no_tap}
        # (mana, amount, cost): Evendo's "{G}" (its {T} added after)
        if cls == 'DynamicManaAbility' and len(args) == 3 and not args[2].strip().startswith('"') \
                and (n := re.fullmatch(r'Mana\.(White|Blue|Black|Red|Green)Mana\(1\)', canonical(args[0]))):
            out = {'class': 'DynamicManaAbility', 'amount': self.amount(args[1]), 'color': COLOR_LETTERS[n.group(1)]}
            costs, no_tap = self.mana_cost_part(args[2])
            if no_tap:
                out['cost'], out['no_tap'] = costs, True
            return out
        # "{T}: Add X {G}, where X is …" (mana, amount, cost, text, oneChoice[, netAmount])
        if cls == 'DynamicManaAbility' and len(args) in (4, 5, 6) \
                and (len(args) == 6 or args[-1] in ('true', 'false', args[3])) \
                and (n := re.fullmatch(r'Mana\.(White|Blue|Black|Red|Green|Colorless|Any)Mana\(1\)', canonical(args[0]))) \
                and (re.fullmatch(r'"(?:[^"]|"\s*\+\s*")*"', args[3], re.S) or args[3] == 'null'):
            if n.group(1) == 'Any':
                costs, no_tap = self.mana_cost_part(args[2])
                one = len(args) >= 5 and args[4] == 'true'
                amt = self.amount(args[1])
                k = {'k': 'any_one_color', 'amount': amt} if one else {'k': 'combination', 'amount': amt, 'colors': any5, 'dynamic': True}
                return {'class': 'ManaAbility', 'make': k, 'cost': costs, 'no_tap': no_tap}
            out = {'class': 'DynamicManaAbility', 'amount': self.amount(args[1])}
            if n.group(1) != 'Colorless':
                out['color'] = COLOR_LETTERS[n.group(1)]
            costs, no_tap = self.mana_cost_part(args[2])
            if no_tap:
                out['cost'], out['no_tap'] = costs, True
            return out
        # "{T}: Add {R}. Spend this mana only to …" with a card's own builder (or a Powerstone's), any cost
        if cls == 'ConditionalColoredManaAbility' and len(args) in (2, 3):
            cost = args[0] if len(args) == 3 else 'new TapSourceCost()'
            mana = self.java_mana(args[-2])
            if mana is None or mana['colorless']:
                return None
            if re.fullmatch(r'new (ConditionalSpellManaBuilder|InstantOrSorcerySpellManaBuilder|CastleGarenbrigManaBuilder|ElfhameDruidManaBuilder)\(.*\)', args[-1], re.S) \
                    and len(args) == 2 and sum(mana['colored']) == 1 and args[-1].startswith('new ConditionalSpellManaBuilder'):
                return None
            if canonical(args[-1]) not in MANA_BUILDERS_MORE and not args[-1].startswith('new InstantOrSorcerySpellManaBuilder') \
                    and not args[-1].startswith('new ConditionalSpellManaBuilder'):
                return None
            costs, no_tap = self.mana_cost_part(cost)
            out = {'class': 'ConditionalManaAbility', 'cost': costs}
            if no_tap:
                out['no_tap'] = True
            colors = [k for k, n in enumerate(mana['colored']) if n]
            if len(colors) == 1:
                out['color'], out['amount'] = 'WUBRG'[colors[0]], mana['colored'][colors[0]]
            else:
                out['mana'] = mana
            out.update(self.mana_builder(args[-1]))
            return out
        # "{T}: Add {C}. Spend this mana only to …" with a cost other than tapping (Lord of the Forsaken's 1 life), or
        # a card's own builder
        if cls == 'ConditionalColorlessManaAbility' and len(args) == 3 and args[1].isdigit() \
                and canonical(args[2]) in MANA_BUILDERS_MORE:
            costs, no_tap = self.mana_cost_part(args[0])
            if no_tap and costs[0].get('class') != 'PayLifeCost':
                return None
            out = {'class': 'ConditionalManaAbility', 'colorless': True, 'amount': int(args[1]), 'cost': costs}
            if no_tap:
                out['no_tap'] = True
            out.update(self.mana_builder(args[2]))
            return out
        return None

    def build(self, cls, args, spec, what):
        if len(args) > len(spec) or any(k not in ('bool', 'string', 'false', 'no_pointer', 'outcome', 'while_on_battlefield', 'while_on_battlefield_or_custom') and n not in DEFAULTS
                                        for n, k in spec[len(args):]):
            raise Unsupported(what + ' ' + cls + '(' + ','.join(args) + ')')
        out = {'class': cls}
        for name, _ in spec[len(args):]:
            if name in DEFAULTS:
                out[name] = DEFAULTS[name]
        for (name, kind), arg in zip(spec, args):
            # the engine's effect numbers may be dynamic
            if what == 'effect' and kind == 'int' and name in ('amount', 'power', 'toughness'):
                kind = 'amount'
            # "remove any number of counters" (Rhys, the Evermore)
            if cls == 'RemoveUpToAmountCountersEffect' and arg.strip() == 'Integer.MAX_VALUE':
                v = 2147483647
            else:
                v = self.value(kind, arg)
            if name:
                out[name] = v
        return out

    def stack_effect(self, expr):
        """Control, spell-copy and "its controller" effects (wave 2's stack-control-copy bucket); None when the
        expression isn't one of them"""
        x = canonical(self.strip_setters(expr))
        m = re.fullmatch(r'new (\w+)\((.*)\)', x, re.S)
        if not m or not balanced(x):
            return None
        cls = m.group(1)
        args = [a.strip() for a in split_args(m.group(2))] if m.group(2).strip() else []
        # control for as long as a condition holds (`ConditionalContinuousEffect(new GainControlTargetEffect(...), ...)`):
        # source on battlefield, source tapped, target enchanted, or a LockedInCondition choosing between two durations
        if cls == 'ConditionalContinuousEffect' and args and args[0].startswith('new GainControlTargetEffect('):
            # 4-arg form with LockedInCondition choosing between two GainControlTargetEffects (Evil's Thrall)
            if len(args) == 4 and args[1].startswith('new GainControlTargetEffect('):
                lc = re.fullmatch(r'new LockedInCondition\((.*)\)', canonical(args[2]), re.S)
                if lc:
                    return {'class': 'ConditionalOneShotEffect',
                            'effect': self.stack_effect(args[0]),
                            'otherwise': self.stack_effect(args[1]),
                            'condition': self.condition(lc.group(1))}
            if len(args) in (2, 3):
                gc = re.fullmatch(r'new GainControlTargetEffect\((.*)\)', canonical(args[0]), re.S)
                if gc:
                    gc_args = [a.strip() for a in split_args(gc.group(1))]
                    dur_arg = gc_args[0] if gc_args else ''
                    cond_arg = canonical(args[1])
                    if cond_arg in ('new SourceRemainsInZoneCondition(Zone.BATTLEFIELD)',
                                    'SourceOnBattlefieldCondition.instance') \
                            and dur_arg in ('Duration.Custom', 'Duration.EndOfGame'):
                        return {'class': 'GainControlTargetEffect', 'duration': 'UntilSourceLeaves'}
                    if cond_arg == 'SourceTappedCondition.TAPPED':
                        if dur_arg == 'Duration.WhileControlled':
                            return {'class': 'GainControlTargetEffect', 'duration': 'WhileControlledAndTapped'}
                        if dur_arg in ('Duration.Custom', 'Duration.OneUse'):
                            return {'class': 'GainControlTargetEffect', 'duration': 'WhileSourceTapped'}
                    if cond_arg == 'EnchantedTargetCondition.instance' and dur_arg == 'Duration.Custom':
                        return {'class': 'GainControlTargetEffect', 'duration': 'WhileTargetEnchanted'}
            raise Unsupported('conditional GainControlTargetEffect')
        # `GainControlTargetEffect(duration[, fixedControl])`
        if cls == 'GainControlTargetEffect' and (len(args) == 1 or (len(args) == 2 and args[1] in ('true', 'false'))):
            duration = {'Duration.EndOfTurn': 'EndOfTurn', 'Duration.Custom': 'Forever', 'Duration.EndOfGame': 'Forever',
                        'Duration.WhileControlled': 'WhileControlled',
                        'Duration.UntilSourceLeavesBattlefield': 'UntilSourceLeaves',
                        'Duration.UntilEndOfYourNextTurn': 'UntilEndOfYourNextTurn'}.get(args[0])
            if duration is None:
                raise Unsupported('effect ' + x)
            return {'class': cls, 'duration': duration}
        # "its controller …": the first target's controller
        if cls in ('DamageTargetControllerEffect', 'LoseLifeTargetControllerEffect', 'DrawCardTargetControllerEffect') \
                and (len(args) == 1 or (len(args) == 2 and re.fullmatch(r'"[^"]*"', args[1]))):
            return {'class': cls, 'amount': self.amount(args[0])}
        if cls == 'DamageTargetAndTargetControllerEffect' and len(args) == 2 and all(re.fullmatch(r'\d+', a) for a in args):
            return {'class': cls, 'first': int(args[0]), 'second': int(args[1])}
        # `SacrificeControllerEffect(filter, count, preText)`: you sacrifice
        if cls == 'SacrificeControllerEffect' and len(args) == 3 and re.fullmatch(r'"[^"]*"|null', args[2]):
            return {'class': cls, 'filter': self.filter(args[0]), 'amount': self.amount(args[1])}
        if cls == 'ReturnToHandChosenControlledPermanentEffect' \
                and (len(args) == 1 or (len(args) == 2 and re.fullmatch(r'\d+', args[1]))):
            return {'class': cls, 'filter': self.filter(args[0]), 'amount': int(args[1]) if len(args) == 2 else 1}
        # exile the target card, copy it, and (you may) cast the copy, free or not (`ExileTargetCardCopyAndCastEffect`)
        if cls == 'ExileTargetCardCopyAndCastEffect' and ','.join(a.strip() for a in args) in ('true', 'false', 'true,true', 'true,false', 'false,true', 'false,false'):
            a = [x.strip() for x in args]
            return {'class': cls, 'no_mana': a[0] == 'true', 'optional': len(a) == 1 or a[1] == 'true'}
        # "you may choose new targets for" / "change the target of" (one target) target spell or ability
        if cls == 'ChooseNewTargetsTargetEffect' and ','.join(a.strip() for a in args) in ('', 'false,false', 'true,true'):
            return {'class': cls, 'force': bool(args) and args[0].strip() == 'true'}
        # `CopyStackObjectEffect(["that spell"])`: the pointed stack object copied under your control, new targets
        # allowed, as `CopyTargetStackObjectEffect` (both fall back to the last known spell)
        if cls == 'CopyStackObjectEffect' and (not args or (len(args) == 1 and args[0].strip().startswith('"'))):
            return {'class': 'CopyTargetSpellEffect'}
        # `CopyTargetStackObjectEffect` copying a spell under your control, new targets allowed (checked against
        # its targets by `copies_spells_only`)
        if cls == 'CopyTargetStackObjectEffect' and ','.join(args) in ('', 'true', 'false', 'false,false,true'):
            return {'class': 'CopyTargetSpellEffect'}
        # `(useController, useLKI, chooseTargets[, amount, applier])`: under your control, once, with new targets or
        # not, the copy not legendary with `RemoveTypeCopyApplier(SuperType.LEGENDARY)`
        if cls == 'CopyTargetStackObjectEffect' and len(args) in (3, 5) and args[0] == 'false' \
                and args[1] in ('true', 'false') and args[2] in ('true', 'false') \
                and (len(args) == 3 or (args[3] == '1' and args[4] in ('null', 'new RemoveTypeCopyApplier(SuperType.LEGENDARY)'))):
            out = {'class': 'CopyTargetSpellEffect'}
            # (an applier asks for new targets anyway: `Spell.createSingleCopy`'s `chooseNewTargets || applier != null`)
            if args[2] == 'false' and (len(args) == 3 or args[4] == 'null'):
                out['keep_targets'] = True
            if len(args) == 5 and args[4] != 'null':
                out['not_legendary'] = True
            return out
        return None

    def peel_chain(self, expr):
        """`new X(…).a(…).b(…)` -> ('new X(…)', [('a', '…'), ('b', '…')]), text setters dropped"""
        expr = self.strip_setters(expr)
        chain = []
        while expr.endswith(')'):
            depth, i = 0, len(expr) - 1
            while i >= 0:
                depth += {')': 1, '(': -1}.get(expr[i], 0)
                if depth == 0:
                    break
                i -= 1
            m = re.search(r'\.(\w+)$', expr[:i])
            if not m:
                break
            chain.insert(0, (m.group(1), expr[i + 1:-1].strip()))
            expr = self.strip_setters(expr[:m.start()])
        return expr, chain

    def token_copy_effect(self, expr):
        """`CreateTokenCopyTargetEffect(playerId, additionalCardType, hasHaste, number, tapped, attacking,
        attackedPlayer, power, toughness, gainsFlying)` and its setters, as `applyAdditionsToToken` applies them"""
        base, chain = self.peel_chain(expr)
        m = re.fullmatch(r'new CreateTokenCopyTargetEffect\((.*)\)', base, re.S)
        if not m:
            return None
        args = [a.strip() for a in split_args(m.group(1))] if m.group(1).strip() else []
        out = {'class': 'CreateTokenCopyTargetEffect'}
        if args == ['true']:
            # `useLKI`: the first target as it last was (what the engine's copy does)
            args = []
        if args and (len(args) not in (3, 4, 6, 7, 10) or args[0] != 'null'):
            raise Unsupported('token copy arguments ' + ','.join(args))
        if len(args) >= 3:
            if args[1] != 'null':
                t = re.fullmatch(r'CardType\.(\w+)', args[1])
                if not t:
                    raise Unsupported('token copy type ' + args[1])
                out['add_types'] = [t.group(1)]
            if args[2] == 'true':
                out['haste'] = True
            elif args[2] != 'false':
                raise Unsupported('token copy haste ' + args[2])
        if len(args) >= 4:
            if not args[3].isdigit():
                raise Unsupported('token copy number ' + args[3])
            if int(args[3]) != 1:
                out['number'] = int(args[3])
        if len(args) >= 6 and args[4:6] == ['true', 'false']:
            out['tapped'] = True
        elif len(args) >= 6 and args[4:6] == ['true', 'true']:
            out['tapped'] = True
            out['attacking'] = True
        elif len(args) >= 6 and args[4:6] != ['false', 'false']:
            raise Unsupported('token copy tapped or attacking')
        if len(args) >= 7 and args[6] != 'null':
            raise Unsupported('token copy attacked player')
        if len(args) == 10:
            if not re.fullmatch(r'-?\d+', args[7]) or not re.fullmatch(r'-?\d+', args[8]) or args[9] not in ('true', 'false'):
                raise Unsupported('token copy power and toughness')
            out['power'], out['toughness'] = int(args[7]), int(args[8])
            if args[9] == 'true':
                out['flying'] = True
        subtypes = subtype_names()
        for name, a in chain:
            if name == 'setIsntLegendary' and a == 'true':
                out['not_legendary'] = True
            elif name in ('setPower', 'setToughness') and re.fullmatch(r'-?\d+', a):
                out['power' if name == 'setPower' else 'toughness'] = int(a)
            elif name == 'setHasHaste' and a == 'true':
                out['haste'] = True
            elif name == 'setBecomesArtifact' and a == 'true':
                out['becomes_artifact'] = True
            elif name == 'withAdditionalSubType' and a.startswith('SubType.') and a[8:] in subtypes:
                out.setdefault('add_subtypes', []).append(subtypes[a[8:]])
            elif name == 'setOnlySubType' and a.startswith('SubType.') and a[8:] in subtypes:
                out['only_subtype'] = subtypes[a[8:]]
            elif name == 'setOnlyColor' and (c := re.fullmatch(r'ObjectColor\.(WHITE|BLUE|BLACK|RED|GREEN)', a)):
                out['only_color'] = [{'WHITE': 'W', 'BLUE': 'U', 'BLACK': 'B', 'RED': 'R', 'GREEN': 'G'}[c.group(1)]]
            elif name == 'addAdditionalAbilities':
                xs = split_args(a)
                if len(xs) == 1 and xs[0].strip() in getattr(self, 'arrays', {}) \
                        and None not in self.arrays[xs[0].strip()]:
                    xs = self.arrays[xs[0].strip()]
                for x in xs:
                    ab = self.ability(x)
                    # a keyword; or a triggered ability (the token's "At the beginning of the end step, sacrifice
                    # this token."), its rule the effect text's quoted part (`token_copy_rules`)
                    if ab.get('class') not in KEYWORDS and ab.get('class') != 'TriggeredAbility':
                        raise Unsupported('token copy ability ' + x.strip()[:60])
                    if ab.get('class') in KEYWORDS:
                        ab.pop('java', None)
                    else:
                        ab['token_copy_rule'] = True
                    out.setdefault('abilities', []).append(ab)
            elif name == 'setPermanentModifier' and re.fullmatch(
                    r'(\w+)\s*->\s*\1\.addSuperType\(SuperType\.LEGENDARY\)', a.strip()):
                # "except it's legendary" (Adagia's)
                out['legendary'] = True
            else:
                raise Unsupported('token copy ' + name + ' ' + a[:40])
        if ('power' in out) != ('toughness' in out):
            raise Unsupported('token copy power or toughness alone')
        return out

    def effect(self, expr):
        # "you may choose a … card from it" (`DiscardCardYouChooseTargetEffect(filter).setOptional(true)`: Extract the
        # Truth): the choice may be nothing (`TargetCard(0, n, …)`)
        m = re.fullmatch(r'\s*new DiscardCardYouChooseTargetEffect\(([\w.]+)\)\.setOptional\(true\)\s*', expr)
        if m:
            return {'class': 'DiscardCardYouChooseTargetEffect', 'filter': self.filter(m.group(1)), 'optional': True}
        # rummage: `DoIfCostPaid` of drawing a card and a discard cost, by name (Battlefield Scavenger)
        if re.fullmatch(r'\s*new RummageEffect\(\)\s*', expr):
            expr = 'new DoIfCostPaid(new DrawCardSourceControllerEffect(1),new DiscardCardCost())'
        # Predatory Sliver's static boost says `Duration.WhileInGraveyard`: a static ability's effect lasts while it's
        # in its usable zone whatever the duration (`ContinuousEffects.getLayeredEffects`), and no objects are fixed
        # (`initAffectedObjectsSet` only for non-static abilities), so it's a "while on the battlefield" boost
        expr = re.sub(r'^(\s*new BoostControlledEffect\(\d+,\d+,)Duration\.WhileInGraveyard,', r'\1Duration.WhileOnBattlefield,', expr)
        # `BecomesCreatureTargetEffect(…).withLoseOtherCardTypes(true)` of a `CreatureToken` that isn't "still a
        # land": the token sets the card types, so its types replace the old ones either way (`applyTypes`)
        m = re.fullmatch(r'\s*(new BecomesCreatureTargetEffect\((.*)\))\.withLoseOtherCardTypes\(true\)\s*', expr, re.S)
        if m and balanced(m.group(1)) and len(a := split_args(m.group(2))) == 4 and a[2].strip() == 'false' \
                and ('CreatureToken(' in a[0] or 'CreatureToken(' in getattr(self, 'sources', {}).get(a[0].strip(), '')):
            expr = m.group(1)
        # `BecomesCreatureTargetEffect(token, lose, false, duration).withKeepPriorTypes(true)`: "in addition to its
        # other types", the prior types kept as "it's still a land" keeps them (`keepPriorTypes`; the text is set)
        m = re.fullmatch(r'\s*new BecomesCreatureTargetEffect\((.*)\)\.withKeepPriorTypes\(true\)(.*)', expr, re.S)
        if m and balanced('x(' + m.group(1) + ')') and len(a := split_args(m.group(1))) == 4 and a[2].strip() == 'false':
            expr = 'new BecomesCreatureTargetEffect(' + ','.join([a[0], a[1], 'true', a[3]]) + ')' + m.group(2)
        # an enum constant's effect (`XEffectType.DISCARD.makeEffect()`, Lord Xander's): the handler
        # `Outer.XEffectType.DISCARD`
        if (m := re.fullmatch(r'(\w+\.[A-Z][A-Z0-9_]*)\.makeEffect\(\)', expr.strip())) \
                and (h := card_handlers.effect(self, m.group(1), [])) is not None:
            return h
        # `ConditionalOneShotEffect(effect, otherwise, condition, text).addOtherwiseEffect(more)`: the otherwise
        # effects in order (Behold the Unspeakable's "Otherwise, scry 2, then draw two cards")
        m = re.fullmatch(r'\s*(new ConditionalOneShotEffect\(.*\))\.addOtherwiseEffect\((.*)\)\s*', expr, re.S)
        if m and balanced(m.group(1)) and balanced('x(' + m.group(2) + ')'):
            e = self.effect(m.group(1))
            if e.get('class') == 'ConditionalOneShotEffect' and e.get('otherwise'):
                e['otherwise'] = {'class': 'Effects', 'effects': [e['otherwise'], self.effect(m.group(2))]}
                return e
        # a handler named for this card's use of a class (`OuterCardClass.Class`, card_handlers.py): before any form
        # of the class the translator knows
        # (a resolving static handler lasts until the turn's cleanup: `.setDuration(Duration.EndOfTurn)` is how it
        # always ends, Armor Wars's chapter II)
        own = re.sub(r'\)\.setDuration\(Duration\.EndOfTurn\)$', ')', self.strip_setters(expr.strip()))
        m = re.fullmatch(r'new (\w+)\((.*)\)', own, re.S)
        if m and balanced(m.group(0)) and getattr(self, 'source', None) \
                and (h := card_handlers.effect(self, m.group(1), split_args(m.group(2)), own_only=True)) is not None \
                and (own == self.strip_setters(expr.strip()) or h.get('class') == 'CardStatic'):
            return h
        # (the name its text gives the source)
        s_expr = self.strip_setters(expr.strip())
        if re.fullmatch(r'new SpellsCostReductionControllerEffect\(.*\)\.setDuration\(Duration\.EndOfTurn\)', s_expr, re.S):
            inner = s_expr[:-len('.setDuration(Duration.EndOfTurn)')]
            if balanced(inner):
                out = self.effect(inner)
                out['duration'] = 'EndOfTurn'
                return out
        if re.fullmatch(r'new GainAbilityAttachedEffect\(.*\)\.setDoesntRemoveItself\(true\)', s_expr, re.S):
            inner = s_expr[:-len('.setDoesntRemoveItself(true)')]
            if balanced(inner):
                out = self.effect(inner)
                out['doesnt_remove_itself'] = True
                return out
        m = re.fullmatch(r'(new SpellsCostModificationThatTargetSourceEffect\(.*\))\.withTargetName\("[^"]*"\)',
                         self.strip_setters(expr.strip()), re.S)
        if m and balanced(m.group(1)):
            return self.effect(m.group(1))
        # conditional mana an effect adds (a trigger's, a spell's, a loyalty ability's)
        m = re.fullmatch(r'new (AddConditionalManaEffect|AddConditionalManaOfAnyColorEffect|'
                         r'AddConditionalColorlessManaEffect)\((.*)\)', canonical(self.strip_setters(expr.strip())), re.S)
        if m and balanced(m.group(0)):
            a = [x.strip() for x in split_args(m.group(2))]
            ability = None
            if m.group(1) == 'AddConditionalManaOfAnyColorEffect' and len(a) in (3, 4) \
                    and (n := re.fullmatch(r'StaticValue\.get\((\d+)\)', a[0])) and a[1] == a[0] \
                    and (len(a) == 3 or a[3] in ('true', 'false')):
                ability = self.conditional_mana('ConditionalAnyColorManaAbility',
                                                ['new TapSourceCost()', n.group(1), a[2],
                                                 'true' if len(a) == 3 else a[3]])
            elif len(a) == 2:
                ability = self.conditional_mana('SimpleManaAbility', [expr.strip(), 'new TapSourceCost()'])
            if ability is not None:
                ability.pop('cost', None)
                return {'class': 'AddConditionalManaEffect', 'ability': ability}
        # `FractalToken.getEffect([amount,] xValue, text)`: 0/0 Fractal tokens, then X +1/+1 counters on each
        m = re.fullmatch(r'FractalToken\.getEffect\((.*)\)', self.strip_setters(expr.strip()), re.S)
        if m and balanced(m.group(0)):
            a = split_args(m.group(1))
            if len(a) == 3 and a[0].strip().isdigit():
                n, a = int(a[0]), a[1:]
            else:
                n = 1
            if len(a) == 2:
                return {'class': 'FractalTokenEffect', 'amount': n, 'value': self.amount(a[0]),
                        'token': token('FractalToken')}
        if expr.strip().startswith('new CreateTokenCopyTargetEffect(') and (e := self.token_copy_effect(expr)):
            return e
        # "… If you didn't put a card into your hand this way, draw a card." (Adventure Awaits)
        m = re.fullmatch(r'(new LookLibraryAndPickControllerEffect\(.*\))\.withOtherwiseEffect\((new .*)\)',
                         self.strip_setters(expr.strip()), re.S)
        if m and balanced(m.group(1)) and balanced(m.group(2)):
            e = self.effect(m.group(1))
            if e.get('class') == 'LookLibraryAndPickControllerEffect':
                return dict(e, otherwise=[self.effect(m.group(2))])
        # "counter target spell unless its controller pays {2}. If they do, surveil 2." (Don't Make a Sound)
        m = re.fullmatch(r'(new CounterUnlessPaysEffect\(.*\))\.withIfTheyDo\((new .*)\)', self.strip_setters(expr.strip()), re.S)
        # (the effect may have its own text: Divert Disaster's `.setText("you create a Lander token")`)
        if m and balanced(m.group(1)) and balanced(self.strip_setters(m.group(2))):
            e = self.effect(m.group(1))
            if e.get('class') == 'CounterUnlessPaysEffect':
                return dict(e, if_they_do=[self.effect(m.group(2))])
        # meld (`MeldEffect`): exile this and the permanent named `with`, then meld them into `into`, a card of its own
        # (`MeldCard`) put in later by `melded_cards`, as that card's whole translation
        m = re.fullmatch(r'new MeldEffect\("([^"]+)","([^"]+)"(?:,(true|false))?\)', canonical(self.strip_setters(expr.strip())))
        if m:
            return {'class': 'MeldEffect', 'with': m.group(1), 'into': {'meld': m.group(2)}, 'attacking': m.group(3) == 'true'}
        # an enchantment that becomes a creature keeps its creature types by default (`keepCreatureSubtypes`); so does
        # an artifact, which has none to lose (Haunted Screen)
        m = re.fullmatch(r'(new BecomesCreatureSourceEffect\(.*,\s*CardType\.(?:ENCHANTMENT|ARTIFACT)\s*,[^,]*\))'
                         r'\.withKeepCreatureSubtypes\(true\)', self.strip_setters(expr.strip()), re.S)
        if m and balanced(m.group(1)):
            return self.effect(m.group(1))
        # untap every target's permanents (Nissa, Genesis Mage's creatures and lands)
        if re.fullmatch(r'new UntapTargetEffect\((?:"[^"]*")?\)\.setTargetPointer\(new EachTargetPointer\(\)\)', canonical(expr.strip())):
            return {'class': 'UntapEachTargetEffect'}
        # Aether Tradewinds: every target returns, one from each of its targets (Rise from the Wreck's four "up to one
        # target …" slots)
        if re.fullmatch(r'new Return(?:FromGraveyard)?ToHandTargetEffect\(\)\.setTargetPointer\(new EachTargetPointer\(\)\)'
                        r'(?:\.setText\(".*, and up to one target .*"\))?', canonical(expr.strip()), re.S):
            return {'class': 'ReturnToHandEachTargetEffect'}
        # `DoIfCostPaid` with `EachTargetPointer` (Goblin Grenadiers): wrap inner effect in `EachTargetEffect`
        m = re.fullmatch(r'new DoIfCostPaid\((new (?:Damage|Destroy)TargetEffect\((?:[^()]|\([^()]*\))*\)),(.*)\)'
                         r'\.setTargetPointer\(new EachTargetPointer\(\)\)((?:\.setText\(.*\))?)',
                         canonical(expr.strip()), re.S)
        if m:
            inner = self.effect(m.group(1))
            if inner.get('class') in ('DamageTargetEffect', 'DestroyTargetEffect', 'DestroyNoRegenerateTargetEffect'):
                rest = self.effect('new DoIfCostPaid(' + m.group(1) + ',' + m.group(2) + ')' + m.group(3))
                if rest.get('class') == 'DoIfCostPaid':
                    rest['effect'] = {'class': 'EachTargetEffect', 'effect': inner}
                    return rest
        # damage to each of the ability's targets (Dragonspark Reactor's player and creature), or each destroyed
        # (Spiteful Blow's creature and land)
        m = re.fullmatch(r'(new (?:Damage|Destroy)TargetEffect\((?:[^()]|\([^()]*\))*\))((?:\.setText\(.*\))?)'
                         r'\.setTargetPointer\(new EachTargetPointer\(\)\)', canonical(expr.strip()), re.S)
        if m:
            e = self.effect(m.group(1) + m.group(2))
            if e.get('class') in ('DamageTargetEffect', 'DestroyTargetEffect', 'DestroyNoRegenerateTargetEffect'):
                return {'class': 'EachTargetEffect', 'effect': e}
        # an ability given to each target of the ability's several targets (Arm the Cathars' "Those creatures gain
        # vigilance": its three target slots)
        m = re.fullmatch(r'(new GainAbilityTargetEffect\((?:[^()]|\((?:[^()]|\([^()]*\))*\))*\))'
                         r'\.setTargetPointer\(new EachTargetPointer\(\)\)((?:\.setText\(.*\))?)',
                         canonical(expr.strip()), re.S)
        if m and len(re.findall(r'\.addTarget\(', getattr(self, 'source', None) or '')) > 1:
            e = self.effect(m.group(1) + m.group(2))
            if e.get('class') == 'GainAbilityTargetEffect':
                return {'class': 'EachTargetEffect', 'effect': e}
        # every target (the one target a duel's "for each opponent" adjuster leaves)
        expr = re.sub(r'\.setTargetPointer\(new EachTargetPointer\(\)\)((?:\.setText\(.*\))?)$', r'\1', expr.strip(), flags=re.S)
        # the first target is the default target pointer
        expr = re.sub(r'\.setTargetPointer\(new FirstTargetPointer\(\)\)((?:\.setText\(.*\))?)$', r'\1', expr.strip(), flags=re.S)
        # exile, then return, then an effect that doesn't read the target pointer (`withAfterEffect`: Splash
        # Portal's conditional draw), only once something was exiled
        m = re.fullmatch(r'(new ExileThenReturnTargetEffect\((?:true|false),(?:true|false)\))\.withAfterEffect\(new SplashPortalDrawEffect\(\)\)',
                         canonical(self.strip_setters(expr)), re.S)
        if m:
            return {'class': 'ExileThenReturnDrawIfEffect', 'filter': [
                {'p': 'or', 'xs': [{'p': 'subtype', 's': s} for s in ('Bird', 'Frog', 'Otter', 'Rat')]}
            ]}
        m = re.fullmatch(r'(new ExileThenReturnTargetEffect\((?:true|false),(?:true|false)\))\.withAfterEffect\((new ConditionalOneShotEffect\(new DrawCardSourceControllerEffect\(\d+\),.*\))\)',
                         canonical(self.strip_setters(expr)), re.S)
        if m and balanced(m.group(2)):
            return {'class': 'Effects', 'effects': [self.effect(m.group(1)), self.effect(m.group(2))]}
        # exile, then return with +1/+1 counters (`withEnterWithCounters`: Daydream, Planar Incision)
        m = re.fullmatch(r'(new ExileThenReturnTargetEffect\((?:true|false),(?:true|false)\))'
                         r'\.withEnterWithCounters\(CounterType\.P1P1\.createInstance\((\d*)\)\)',
                         canonical(self.strip_setters(expr)))
        # (a card with its own handler for it, Lilysplash Mentor, keeps that)
        if m and (e := self.effect(m.group(1))).get('class') in ('ExileThenReturnTargetEffect',
                                                                 'ExileThenReturnUnderTargetEffect'):
            if e.get('class') == 'ExileThenReturnTargetEffect':
                e = {'class': 'ExileThenReturnUnderTargetEffect', 'your_control': False, 'tapped': False}
            if e.get('attacking'):
                raise Unsupported('effect ' + expr)
            e['p1p1'] = int(m.group(2) or 1)
            return e
        # the ability's second target (`SecondTargetPointer`): counters put on it
        m = re.fullmatch(r'(new AddCountersTargetEffect\(.*\))\.setTargetPointer\(new SecondTargetPointer\(\)\)', canonical(self.strip_setters(expr)), re.S)
        if m:
            e = self.effect(m.group(1))
            if e.get('class') == 'AddCountersTargetEffect':
                e['second'] = True
                return e
        # any other effect on the ability's second target: the same effect, pointed at it
        # (a `concatBy` before the pointer only joins the texts)
        # (and one after it: Unstable Experiment's ", then")
        # (the third target the same way, `ThirdTargetPointer`: Bounty of Might's third +3/+3)
        for nth, index in (('Second', 1), ('Third', 2)):
            ptr = r'\.setTargetPointer\(new %sTargetPointer\(\)\)' % nth
            second = re.sub(r'(?:\.concatBy\("[^"]*"\))+(' + ptr + ')', r'\1',
                            re.sub(r'(' + ptr + r')\.concatBy\("[^"]*"\)$', r'\1', canonical(expr)))
            m = re.fullmatch(r'(new \w+\(.*\))((?:\.setText\("[^"]*"\))?)' + ptr + r'((?:\.setText\(.*\))?)', second, re.S)
            # (a text set before the pointer: the call is the shortest part that matches, Ragnarok's return)
            if m and not balanced(m.group(1)):
                m = re.fullmatch(r'(new \w+\(.*?\))((?:\.setText\("[^"]*"\))?)' + ptr + r'((?:\.setText\(.*\))?)',
                                 second, re.S)
            if m and balanced(m.group(1)) and not (index == 1 and m.group(1).startswith('new AddCountersTargetEffect(')):
                return {'class': 'TargetPointerEffect', 'target': index, 'effect': self.effect(m.group(1))}
        m = re.fullmatch(r'new RemoveCounterTargetEffect\((CounterType\.\w+)\.createInstance\(\)\)', canonical(self.strip_setters(expr)))
        if m and m.group(1) in COUNTERS:
            return {'class': 'RemoveCounterTargetEffect', 'counter': COUNTERS[m.group(1)]}
        # `BoostControlledEffect(p, t, duration, excludeSource)`: creatures you control
        m = re.fullmatch(r'new BoostControlledEffect\((-?\d+),(-?\d+),(Duration\.\w+),(true|false)\)', canonical(self.strip_setters(expr)))
        if m:
            return self.effect('new BoostControlledEffect({},{},{},StaticFilters.FILTER_PERMANENT_CREATURES,{})'.format(*m.groups()))
        # exiled "with" the source (Ghost Vacuum, Kaldra Compleat)
        if re.fullmatch(r'new ExileTargetEffect\((?:null,"[^"]*",Zone\.(?:BATTLEFIELD|GRAVEYARD))?\)\.setToSourceExileZone\(true\)',
                        canonical(self.strip_setters(expr))):
            return {'class': 'ExileTargetForSourceEffect'}
        # a damage effect whose damage can't be prevented (`DamageTargetEffect(n).withCantBePrevented()`)
        if (m := re.fullmatch(r'(.*)\.withCantBePrevented\(\)', self.strip_setters(expr).strip(), re.S)):
            e = self.effect(m.group(1))
            if e.get('class') != 'DamageTargetEffect':
                raise Unsupported('withCantBePrevented on ' + e.get('class', ''))
            return {'class': 'DamageTargetUnpreventableEffect', 'amount': e['amount']}
        # a cost reduction that only counts while the spell is cast
        if (m := re.fullmatch(r'(.*)\.setCanWorksOnStackOnly\(true\)', self.strip_setters(expr).strip(), re.S)):
            e = self.effect(m.group(1))
            # a cost handler reads where the spell is itself (card_statics.rs)
            # (`SpellCostReductionForEachSourceEffect` never reads the flag: Huskburster Swarm)
            if e.get('class') in ('CardStatic', 'SpellCostReductionForEachSourceEffect'):
                return e
            if e.get('class') not in ('SpellCostReductionSourceEffect', 'SpellCostIncreaseSourceEffect'):
                raise Unsupported('setCanWorksOnStackOnly on ' + e.get('class'))
            e['stack_only'] = True
            return e
        m = re.fullmatch(r'(new CreateTokenEffect\(.*\))\.withAdditionalTokens\((.*)\)', self.strip_setters(expr), re.S)
        if m and balanced(m.group(1)):
            additional = split_args(m.group(2))
            if additional and all(re.fullmatch(r'new \w+Token\(\)', token.strip()) for token in additional):
                e = self.effect(m.group(1))
                tokens = [self.value('token', token.strip()) for token in additional]
                e['also'] = tokens[0]
                if len(tokens) > 1:
                    e['additional_tokens'] = tokens[1:]
                return e
            raise Unsupported('CreateTokenEffect with unsupported additional tokens')
        # `new DoIfCostPaid(…).addEffect(…)`: more effects if it's paid
        m = re.fullmatch(r'(new DoIfCostPaid\(.*\))\.addEffect\((new .*)\)', self.strip_setters(expr), re.S)
        if m and balanced(m.group(1)):
            e = self.effect(m.group(1))
            e.setdefault('also', []).append(self.effect(m.group(2)))
            return e
        # attacks each combat if able (while a condition holds)
        m = re.fullmatch(r'new ConditionalRequirementEffect\(new AttacksIfAbleSourceEffect\(Duration\.WhileOnBattlefield(?:,(?:true|false))?\),(.*?)(?:,"[^"]*")?\)', canonical(self.strip_setters(expr)), re.S)
        if m:
            return {'class': 'AttacksIfAbleSourceEffect', 'condition': self.condition(m.group(1))}
        m = re.fullmatch(r'new ConditionalRequirementEffect\((.*)\)', self.strip_setters(expr), re.S)
        if m and balanced(self.strip_setters(expr)):
            args = split_args(m.group(1))
            if len(args) in (2, 3) and args[0].strip().startswith('new '):
                return {'class': 'ConditionalContinuousEffect', 'effect': self.effect(args[0]),
                        'condition': self.condition(args[1])}
        if re.fullmatch(r'new AttacksIfAbleSourceEffect\(Duration\.WhileOnBattlefield(?:,(?:true|false))?\)', canonical(self.strip_setters(expr))):
            return {'class': 'AttacksIfAbleSourceEffect'}
        if expr.strip() == 'PlayFromGraveyardControllerEffect.playLands()':
            return {'class': 'PlayLandsFromGraveyardControllerEffect'}
        # "you may play cards (cast spells of the filter) from your graveyard [this turn]"
        if self.strip_setters(expr) == 'PlayFromGraveyardControllerEffect.playCards()':
            return {'class': 'PlayFromGraveyardControllerEffect', 'filter': []}
        m = re.fullmatch(r'PlayFromGraveyardControllerEffect\.playLandsAndCastSpells\(Duration\.(\w+)\)',
                         self.strip_setters(expr))
        if m and m.group(1) in ('EndOfTurn', 'WhileOnBattlefield'):
            e = {'class': 'PlayFromGraveyardControllerEffect', 'filter': []}
            if m.group(1) == 'EndOfTurn':
                e['duration'] = 'EndOfTurn'
            return e
        m = re.fullmatch(r'new PlayFromGraveyardControllerEffect\((.*)\)', self.strip_setters(expr), re.S)
        if m and balanced(self.strip_setters(expr)):
            a = split_args(m.group(1))
            if len(a) == 1 or (len(a) == 2 and a[1] in ('Duration.EndOfTurn', 'Duration.WhileOnBattlefield')):
                e = {'class': 'PlayFromGraveyardControllerEffect', 'filter': self.filter(a[0])}
                if len(a) == 2 and a[1] == 'Duration.EndOfTurn':
                    e['duration'] = 'EndOfTurn'
                return e
        if (e := self.zones_effect(expr)) is not None:
            return e
        if (e := self.stack_effect(expr)) is not None:
            return e
        # `new ConditionalOneShotEffect(…)[.addEffect(…)].setTargetPointer(new SecondTargetPointer())`: its effects
        # (`ConditionalOneShotEffect.setTargetPointer` sets theirs) on the ability's second target (Mind Spiral's tap
        # and stun counter)
        m = re.fullmatch(r'(new ConditionalOneShotEffect\(.*\))\.setTargetPointer\(new SecondTargetPointer\(\)\)', canonical(expr), re.S)
        if m and '.setTargetPointer(' not in m.group(1):
            e = self.effect(m.group(1))
            if e.get('class') == 'ConditionalOneShotEffect' and e.get('effect') and not e.get('otherwise'):
                e['effect'] = {'class': 'TargetPointerEffect', 'target': 1, 'effect': e['effect']}
                e['also'] = [{'class': 'TargetPointerEffect', 'target': 1, 'effect': x} for x in e.get('also', [])]
                return e
        # `new ConditionalOneShotEffect(…).addEffect(e)[.addEffect(f)…]`: e (and f) too, when it holds
        m = re.fullmatch(r'(new ConditionalOneShotEffect\(.*\))\s*\.addEffect\((.*)\)', expr.strip(), re.S)
        if m and not balanced(expr.strip()):
            head, more = expr.strip(), []
            while not balanced(head):
                m = re.fullmatch(r'(new ConditionalOneShotEffect\(.*\))\s*\.addEffect\((.*)\)', head, re.S)
                if not m or not balanced(m.group(2)):
                    raise Unsupported('expression ' + expr)
                head, more = m.group(1), [m.group(2)] + more
            e = self.effect(head)
            e.setdefault('also', []).extend(self.effect(x) for x in more)
            return e
        obj = self.new_expr(expr)
        if isinstance(obj, dict):
            return obj
        cls, args = obj
        if (e := self.static_continuous(cls, [a.strip() for a in args])) is not None:
            return e
        # "if a permanent dealt damage by {this} would die this turn, exile it instead": a single-target damage spell's
        # target
        if cls == 'DealtDamageToCreatureBySourceDies' and [a.strip() for a in args] == ['this', 'Duration.EndOfTurn']:
            return {'class': 'ExileTargetIfDiesEffect'}
        if cls == 'DealtDamageToCreatureBySourceDies' and [a.strip() for a in args] == ['this', 'Duration.WhileOnBattlefield']:
            return {'class': 'ExileDealtDamageBySourceEffect'}
        # `new DoWhenCostPaid(reflexive, cost, "Forage?")`
        if cls == 'DoWhenCostPaid' and len(args) == 3 and re.fullmatch(r'"[^"]*"', args[2].strip()):
            r = self.vars.get(args[0].strip()) or self.ability(args[0])
            if r.get('class') != 'Reflexive':
                raise Unsupported('reflexive ability ' + args[0])
            # the reflexive trigger's text: its own, else what follows "when you do," in the ability's (filled in
            # by `in_java_order`)
            return {'class': cls, 'cost': [self.cost(args[1])], 'message': args[2].strip()[1:-1],
                    'rule': r.get('rule', WHEN_YOU_DO), 'targets': r['targets'], 'effects': r['effects']}
        # `new DoWhenCostPaid(reflexive, cost, message|null|"", optional)`: its rule is read from the card's text
        # after "When you do, " (`fill_when_you_do`)
        if cls == 'DoWhenCostPaid' and len(args) == 4 and args[3].strip() in ('true', 'false') \
                and re.fullmatch(r'null|"[^"]*"', args[2].strip()):
            r = self.vars.get(args[0].strip()) or self.ability(args[0])
            if r.get('class') != 'Reflexive':
                raise Unsupported('reflexive ability ' + args[0])
            msg = args[2].strip()[1:-1] if args[2].strip() != 'null' else ''
            # (a reflexive made with its own text keeps it: `getRule`, capitalized, Death to Our Enemies)
            return {'class': cls, 'cost': [self.cost(args[1])], 'message': msg, 'rule': r.get('rule', WHEN_YOU_DO),
                    'targets': r['targets'], 'effects': r['effects'], 'optional': args[3].strip() == 'true'}
        # `new DoIfCostPaid(null, otherwise, cost)`: only what's done when it isn't paid
        # `new DoIfCostPaid(effect, null, cost, optional)`
        if cls == 'DoIfCostPaid' and len(args) == 4 and args[1].strip() == 'null' and args[3].strip() in ('true', 'false'):
            return {'class': cls, 'effect': self.effect(args[0]), 'cost': [self.cost(args[2])],
                    'optional': args[3].strip() == 'true'}
        if cls == 'DoIfCostPaid' and len(args) == 3 and args[0].strip() == 'null':
            return {'class': cls, 'cost': [self.cost(args[2])], 'otherwise': [self.effect(args[1])]}
        # `new DoIfCostPaid(effect, cost, message|null[, optional])`
        if cls == 'DoIfCostPaid' and (len(args) == 4 and args[3].strip() in ('true', 'false') or len(args) == 3) \
                and re.fullmatch(r'null|"[^"]*"(?:\+"[^"]*")*', args[2].strip()) and args[0].strip() != 'null':
            return {'class': cls, 'effect': self.effect(args[0]), 'cost': [self.cost(args[1])],
                    'optional': len(args) == 3 or args[3].strip() == 'true'}
        # `new DoIfCostPaid(effect|null, otherwise, cost[, optional])`
        if cls == 'DoIfCostPaid' and len(args) in (3, 4) and args[1].strip() != 'null' \
                and not re.fullmatch(r'null|"[^"]*"(?:\+"[^"]*")*', args[2].strip()) and (len(args) == 3 or args[3].strip() in ('true', 'false')):
            e = {'class': cls, 'cost': [self.cost(args[2])], 'otherwise': [self.effect(args[1])],
                 'optional': len(args) == 3 or args[3].strip() == 'true'}
            if args[0].strip() != 'null':
                e['effect'] = self.effect(args[0])
            return e
        # Skyclave Apparition: an X/X token for the cards its source exiled
        if cls == 'CreateXXTokenExiledEffectManaValueEffect' and len(args) == 2 \
                and args[0].strip() == 'CustomIllusionToken::new':
            illusion = {'class': 'CustomIllusionToken', 'name': 'Illusion Token', 'types': ['CREATURE'], 'colors': ['U'], 'subtypes': ['Illusion'],
                        'abilities': []}
            if EXTRA.get('token:CustomIllusionToken', {}).get('images'):
                illusion['images'] = EXTRA['token:CustomIllusionToken']['images']
            return {'class': 'CreateXXTokenExiledEffect', 'token': illusion}
        # Severance Priest's: a `SpiritXXToken` (X/X white Spirit) for the cards its source exiled
        if cls == 'CreateXXTokenExiledEffectManaValueEffect' and len(args) == 2 \
                and args[0].strip() == 'SpiritXXToken::new':
            return {'class': 'CreateXXTokenExiledEffect', 'token': token('SpiritXXToken')}
        # a one-shot wrapper that starts a continuous effect: the effect itself
        if cls == 'AddContinuousEffectToGame' and len(args) == 1:
            return self.effect(args[0])
        # several effects in one: each in order (`new Effects(…)`, `AddContinuousEffectToGame(e1, e2)`)
        if cls in ('Effects', 'AddContinuousEffectToGame') and len(args) > 1:
            return {'class': 'Effects', 'effects': [self.effect(a) for a in args]}
        # Java's own default target pointer, or the ability's second target
        if cls == 'DestroyTargetEffect' and len(args) == 1 and (args[0].strip() == 'true' or args[0].strip() == 'false'
                                                                 or re.fullmatch(r'"[^"]*"(?:\+"[^"]*")*', canonical(args[0]))):
            return {'class': 'DestroyNoRegenerateTargetEffect' if args[0].strip() == 'true' else 'DestroyTargetEffect'}
        if cls == 'DestroyTargetEffect' and len(args) == 2 and args[1].strip() in ('true', 'false') \
                and re.fullmatch(r'"[^"]*"(?:\+"[^"]*")*', canonical(args[0])):
            return {'class': 'DestroyNoRegenerateTargetEffect' if args[1].strip() == 'true' else 'DestroyTargetEffect'}
        if cls == 'FightTargetsEffect' and [a.strip() for a in args] in (['true'], ['false']):
            return {'class': cls}
        # "sacrifice this unless you pay": not paid, it's sacrificed
        if cls == 'SacrificeSourceUnlessPaysEffect' and len(args) == 1 and not re.fullmatch(r'\w+', args[0].strip()):
            return {'class': 'DoIfCostPaid', 'cost': [self.cost(args[0])],
                    'otherwise': [{'class': 'SacrificeSourceEffect'}], 'rollback': False}
        if cls == 'SacrificeSourceUnlessPaysEffect' and len(args) == 1 and args[0].strip() in self.vars:
            return {'class': 'DoIfCostPaid', 'cost': [self.vars[args[0].strip()]],
                    'otherwise': [{'class': 'SacrificeSourceEffect'}], 'rollback': False}
        if cls == 'DamageTargetEffect' and args == ['SourcePermanentPowerValue.NOT_NEGATIVE']:
            return {'class': 'DamageTargetSourcePowerEffect'}
        if cls.startswith('SearchLibraryPutIn'):
            return self.search_library(cls, [a.strip() for a in args])
        # "each player may play an additional land on each of their turns" (Ghirapur Orrery)
        if cls == 'PlayAdditionalLandsAllEffect' and not [a for a in args if a.strip()]:
            return {'class': 'PlayAdditionalLandsControllerEffect', 'amount': 1, 'all': True}
        # "until your next turn, creatures your opponents control attack each combat if able" (Kardur)
        if cls == 'AttacksIfAbleAllEffect' and len(args) == 2 and args[1].strip() == 'Duration.UntilYourNextTurn':
            return {'class': 'AttacksIfAbleAllUntilYourNextTurnEffect', 'filter': self.filter(args[0])}
        if cls == 'PlayAdditionalLandsControllerEffect' and len(args) == 2 and args[1].strip() == 'Duration.WhileOnBattlefield' \
                and re.fullmatch(r'\d+', args[0].strip()):
            return {'class': cls, 'amount': int(args[0])}
        if cls == 'CreaturesCantGetOrHaveAbilityEffect' and len(args) == 2 and args[1].strip() == 'Duration.WhileOnBattlefield':
            return {'class': cls, 'ability': self.ability(args[0]),
                    'filter': self.filter('StaticFilters.FILTER_OPPONENTS_PERMANENT_CREATURES')}
        if cls == 'ReturnToLibrarySpellEffect' and len(args) == 1 and args[0].strip() in ('true', 'false'):
            return {'class': cls, 'top': args[0].strip() == 'true'}
        if cls == 'PlayAdditionalLandsControllerEffect' and len(args) == 2 and args[1].strip() == 'Duration.EndOfTurn' \
                and re.fullmatch(r'\d+', args[0].strip()):
            return {'class': 'PlayAdditionalLandsThisTurnEffect', 'amount': int(args[0])}
        # Urborg: "Each land is a Swamp in addition to its other land types"
        if cls == 'AddBasicLandTypeAllLandsEffect' and len(args) == 1 \
                and args[0].strip() in ('SubType.PLAINS', 'SubType.ISLAND', 'SubType.SWAMP', 'SubType.MOUNTAIN', 'SubType.FOREST'):
            return {'class': cls, 'subtype': subtype_names()[args[0].strip()[8:]]}
        # Teferi, Who Slows the Sunset's emblem: "you draw a card during each opponent's draw step"
        # (`setDrawsOnOpponentsTurn`, read by the draw step)
        if cls == 'TeferiWhoSlowsTheSunsetEmblemEffect' and not args \
                and 'class TeferiWhoSlowsTheSunsetEmblemEffect' in (getattr(self, 'source', None) or ''):
            return {'class': 'DrawsOnOpponentsTurnEffect'}
        if cls == 'RottenmouthViperEffect' and [a.strip() for a in args] == ['new CountersSourceCount(CounterType.BLIGHT)']:
            return {'class': cls}
        # Laughing Jasper Flint: "creatures you control but don't own are Mercenaries in addition to their other types"
        if cls == 'AddCardSubtypeAllEffect' and len(args) == 3 and re.fullmatch(r'SubType\.\w+', args[1].strip()) \
                and args[2].strip() in ('DependencyType.AddingCreatureType', 'null'):
            return {'class': cls, 'filter': self.filter(args[0].strip()), 'subtype': subtype_names()[args[1].strip()[8:]]}
        # Evolved Sleeper: "becomes a Human Cleric with base power and toughness 2/2" until it leaves
        if cls == 'AddCardSubTypeSourceEffect' and len(args) > 1 and args[0].strip() == 'Duration.Custom' \
                and all(re.fullmatch(r'SubType\.\w+', a.strip()) for a in args[1:]):
            names = subtype_names()
            return {'class': 'BecomesSubtypesSourceEffect', 'subtypes': [names[a.strip()[8:]] for a in args[1:]]}
        if cls == 'SetBaseToughnessSourceEffect' and len(args) == 1:
            return {'class': 'SetBaseToughnessSourceEffect', 'amount': self.amount(args[0])}
        if cls == 'DoUnlessControllerPaysEffect' and len(args) in (2, 3):
            return {'class': cls, 'effect': self.effect(args[0]), 'cost': self.cost(args[1])}
        if cls == 'SetBasePowerToughnessSourceEffect' and len(args) == 3 and args[2].strip() == 'Duration.Custom' \
                and all(re.fullmatch(r'\d+', a.strip()) for a in args[:2]):
            return {'class': 'SetBasePowerToughnessUntilLeavesEffect', 'power': int(args[0]), 'toughness': int(args[1])}
        # (amount[, withReminderText]): the flag is only text
        if cls == 'EarthbendTargetEffect' and (len(args) == 1 or (len(args) == 2 and args[1].strip() in ('true', 'false'))):
            return {'class': cls, 'amount': self.value('amount', args[0].strip())}
        # (itBecomes): only text
        if cls == 'BecomePreparedSourceEffect' and len(args) == 1 and args[0].strip() in ('true', 'false'):
            return {'class': cls}
        # (amount): an int or a `DynamicValue` ("where X is the number of creatures you control": Repurposed Enforcer)
        if cls == 'EmpowerJaceEffect' and len(args) == 1:
            return {'class': cls, 'amount': self.amount(args[0].strip()), 'token': token('JacePlaneswalkerToken')}
        # a Role token attached to the source (a handler: only while it's on the battlefield)
        if cls == 'CreateRoleAttachedSourceEffect' and len(args) == 1 and (m := re.fullmatch(r'RoleType\.(\w+)', args[0].strip())):
            return {'class': 'CardEffect', 'handler': cls, 'effects': [
                {'class': 'CreateRoleAttachedTargetEffect', 'token': token(m.group(1).title().replace('_', '') + 'RoleToken')}]}
        # a Role token attached to each target
        if cls == 'CreateRoleAttachedTargetEffect' and len(args) == 1 and (m := re.fullmatch(r'RoleType\.(\w+)', args[0].strip())):
            return {'class': cls, 'token': token(m.group(1).title().replace('_', '') + 'RoleToken')}
        if cls == 'LoseAllAbilitiesTargetEffect' and [a.strip() for a in args] == ['Duration.UntilSourceLeavesBattlefield']:
            return {'class': 'LoseAllAbilitiesUntilSourceLeavesEffect'}
        if cls == 'BecomesBasicLandTargetEffect' and args:
            aa = [a.strip() for a in args]
            land_durations = {
                'Duration.EndOfTurn': 'EndOfTurn',
                'Duration.EndOfGame': 'EndOfGame',
                'Duration.WhileOnBattlefield': 'EndOfGame',
                'Duration.UntilSourceLeavesBattlefield': 'UntilSourceLeavesBattlefield',
            }
            if (dur := land_durations.get(aa[0])) is not None:
                rest = aa[1:]
                choose = False
                lose_other = True
                if not rest:
                    choose = True
                else:
                    if rest[0] in ('true', 'false'):
                        choose = rest[0] == 'true'
                        rest = rest[1:]
                        if rest and rest[0] in ('true', 'false'):
                            lose_other = rest[0] == 'true'
                            rest = rest[1:]
                basic_subtypes = ('SubType.PLAINS', 'SubType.ISLAND', 'SubType.SWAMP', 'SubType.MOUNTAIN', 'SubType.FOREST')
                if all(a in basic_subtypes for a in rest) and (choose or rest):
                    out = {'class': cls, 'duration': dur}
                    if choose:
                        out['choose_land_type'] = True
                    if not lose_other:
                        out['lose_other'] = False
                    if rest:
                        names = subtype_names()
                        out['land_types'] = [names[a[8:]] for a in rest]
                    return out
        if cls == 'AddManaOfAnyColorEffect' and len(args) == 1 and re.fullmatch(r'\d+', args[0].strip()):
            return {'class': cls, 'amount': int(args[0])}
        if cls == 'AddManaOfAnyColorEffect' and not args:
            return {'class': cls, 'amount': 1}
        # "can block an additional creature (each combat)", "any number of creatures" (0)
        if cls in ('CanBlockAdditionalCreatureEffect', 'CanBlockAdditionalCreatureTargetEffect'):
            aa = [x.strip() for x in args]
            if not aa:
                aa = ['Duration.WhileOnBattlefield' if cls == 'CanBlockAdditionalCreatureEffect' else 'Duration.EndOfTurn', '1']
            elif len(aa) == 1 and cls == 'CanBlockAdditionalCreatureEffect':
                aa = ['Duration.WhileOnBattlefield'] + aa
            if len(aa) == 2 and aa[0] in ('Duration.WhileOnBattlefield', 'Duration.EndOfTurn') and re.fullmatch(r'\d+', aa[1]):
                if cls == 'CanBlockAdditionalCreatureTargetEffect':
                    if aa[0] == 'Duration.EndOfTurn':
                        return {'class': cls, 'amount': int(aa[1])}
                else:
                    return {'class': cls, 'amount': int(aa[1]), 'duration': DURATIONS[aa[0]]}
        if cls == 'CanBlockAdditionalCreatureAllEffect' and len(args) == 3 and re.fullmatch(r'\d+', args[0].strip()) \
                and args[2].strip() in ('Duration.WhileOnBattlefield', 'Duration.EndOfTurn'):
            return {'class': cls, 'amount': int(args[0].strip()), 'filter': self.filter(args[1]),
                    'duration': DURATIONS[args[2].strip()]}
        # "flip a coin; if you win the flip, …" (`FlipCoinEffect(won[, lost])`)
        if cls == 'FlipCoinEffect' and 1 <= len(args) <= 2:
            parts = [None if x.strip() == 'null' else self.effect(x) for x in args]
            return {'class': cls, 'won': [parts[0]] if parts[0] else [],
                    'lost': [parts[1]] if len(parts) == 2 and parts[1] else []}
        if cls == 'AdditionalCombatPhaseEffect' and len(args) <= 1 and (not args or re.fullmatch(r'\d+', args[0].strip())):
            return {'class': cls, 'amount': int(args[0]) if args else 1}
        # combat requirements (`RequirementEffect`): lures, provokes, "attacks/blocks if able"
        aa = [x.strip() for x in args]
        if cls == 'MustBeBlockedByAllSourceEffect' and len(aa) <= 2 \
                and (not aa or aa[0] in ('Duration.WhileOnBattlefield', 'Duration.EndOfTurn')):
            return {'class': cls, 'duration': DURATIONS[aa[0]] if aa else 'WhileOnBattlefield',
                    'filter': self.filter(aa[1]) if len(aa) == 2 else [CREATURE]}
        if cls in ('MustBeBlockedByAllTargetEffect', 'AttacksIfAbleTargetEffect', 'MustBeBlockedByTargetSourceEffect') \
                and (aa in (['Duration.EndOfTurn'], ['Duration.EndOfCombat'])
                     or (not aa and cls == 'MustBeBlockedByTargetSourceEffect')):
            if not (cls == 'MustBeBlockedByAllTargetEffect' and aa == ['Duration.EndOfCombat']):
                return {'class': cls, 'end_of_combat': aa == ['Duration.EndOfCombat']}
        if cls == 'AttacksIfAbleAttachedEffect' and len(aa) == 2 and aa[0] == 'Duration.WhileOnBattlefield' \
                and aa[1] in ('AttachmentType.AURA', 'AttachmentType.EQUIPMENT'):
            return {'class': cls}
        if cls == 'BlocksIfAbleSourceEffect' and aa == ['Duration.WhileOnBattlefield']:
            return {'class': cls}
        # "target creature blocks this turn if able": a requirement it has until end of turn
        if cls == 'BlocksIfAbleTargetEffect' and [a.strip() for a in args] == ['Duration.EndOfTurn']:
            return {'class': 'GainAbilityTargetEffect', 'ability': {'class': 'BlocksIfAbleAbility'}, 'duration': 'EndOfTurn'}
        # Urza's Saga's chapters: it gains the ability for as long as it's on the battlefield
        if cls == 'GainAbilitySourceEffect' and len(args) == 1:
            return {'class': cls, 'ability': self.ability(args[0]), 'duration': 'WhileOnBattlefield'}
        if cls == 'GainAbilitySourceEffect' and len(args) == 2 and args[1].strip() == 'Duration.Custom':
            gained = self.ability(args[0])
            if gained.get('class') == 'SimpleActivatedAbility':
                # (Urza's Saga's: its `getRule`)
                gained.setdefault('rule', '{2}, {T}: Create a 0/0 colorless Construct artifact creature token with '
                                          '"This token gets +1/+1 for each artifact you control."'
                                  if gained.get('effects', [{}])[0].get('token', {}).get('class') == 'KarnConstructToken' else '')
            return {'class': 'GainAbilityPermanentlyEffect', 'ability': gained}
        # "this can't be blocked this turn"
        if cls == 'CantBeBlockedSourceEffect' and [a.strip() for a in args] == ['Duration.EndOfTurn']:
            return {'class': 'GainAbilitySourceEffect', 'ability': {'class': 'CantBeBlockedSourceAbility'}, 'duration': 'EndOfTurn'}
        # Ephemerate: exile, then return under its owner's control
        if cls == 'ExileThenReturnTargetEffect' and [a.strip() for a in args] in (['false', 'false'], ['false', 'false', 'PutCards.BATTLEFIELD']):
            return {'class': cls}
        # its rule text only (or `(null, "...", Zone.*)` with no custom exile id: Necropotence, Skullsnatcher)
        if cls == 'ExileTargetEffect' and len(args) == 1 and re.fullmatch(r'"[^"]*"', args[0].strip()):
            return {'class': cls}
        if cls == 'ExileTargetEffect' and len(args) == 3 and args[0].strip() == 'null' \
                and re.fullmatch(r'"[^"]*"', args[1].strip()) and args[2].strip() in ('Zone.BATTLEFIELD', 'Zone.GRAVEYARD'):
            return {'class': cls}
        # Bloodthirsty Adversary: pay {2}{R} any number of times; when you do, that many counters and copies
        if cls == 'DoIfAnyNumberCostPaid' and len(args) == 2 and args[0].strip() == 'new BloodthirstyAdversaryEffect()' \
                and (m := re.fullmatch(r'new ManaCostsImpl<>\("(\{[^"]*\})"\)', args[1].strip())):
            return {'class': 'BloodthirstyAdversaryEffect', 'cost': m.group(1)}
        if cls == 'ChooseACardNameEffect' and [a.strip() for a in args] in (['ChooseACardNameEffect.TypeOfName.LAND_NAME'], ['ChooseACardNameEffect.TypeOfName.ALL']):
            return {'class': 'ChooseLandNameEffect'}
        if cls == 'ChooseCreatureTypeEffect' and len(args) == 1 and args[0].strip().startswith('Outcome.'):
            return {'class': cls}
        # (outcome, SubType...): one of these (Dawn-Blessed Pennant)
        if cls == 'ChooseCreatureTypeEffect' and len(args) > 1 and args[0].strip().startswith('Outcome.') \
                and all((m := re.fullmatch(r'SubType\.(\w+)', a.strip())) and m.group(1) in self.subtypes
                        for a in args[1:]):
            return {'class': cls, 'only': [self.subtypes[a.strip()[len('SubType.'):]] for a in args[1:]]}
        # a Siege's "choose Khans or Dragons", kept on the permanent for its anchor-word abilities
        if cls == 'ChooseModeEffect' and args and all(re.fullmatch(r'ModeChoice\.\w+', a.strip()) for a in args):
            return {'class': cls, 'modes': [mode_choice(a) for a in args]}
        if cls == 'ChooseBasicLandTypeEffect' and len(args) == 1 and args[0].strip().startswith('Outcome.'):
            return {'class': cls}
        if cls in ('CreateTokenCopyTargetEffect', 'CreateTokenCopySourceEffect') and not args:
            return {'class': cls}
        # "copy this spell" (a cast trigger of the spell itself: `getValue("spellCast")`, else the source spell)
        if cls == 'CopySourceSpellEffect' and not args:
            return {'class': cls}
        if cls == 'CreateTokenCopySourceEffect' and len(args) in (1, 2) and args[0].strip().isdigit() \
                and (len(args) == 1 or args[1].strip() in ('true', 'false')):
            out = {'class': cls}
            if int(args[0]) != 1:
                out['number'] = int(args[0])
            if len(args) == 2 and args[1].strip() == 'true':
                out['tapped'] = True
            return out
        # the snarls and check lands: reveal a card of the filter from your hand, or it enters tapped
        if cls == 'TapSourceUnlessPaysEffect' and len(args) == 1 and (
                m := re.fullmatch(r'new RevealTargetFromHandCost\(new TargetCardInHand\((\w+)\)\)', canonical(args[0]))) \
                and m.group(1) in getattr(self, 'filter_texts', {}):
            return {'class': 'TapSourceUnlessRevealsEffect', 'filter': self.filter(m.group(1)),
                    'message': self.filter_texts[m.group(1)]}
        if cls == 'TapSourceUnlessPaysEffect' and len(args) == 2 and args[1].strip() == 'false' and (
                m := re.fullmatch(r'new PayLifeCost\((\d+)\)', canonical(args[0]))):
            return {'class': 'TapSourceUnlessPaysEffect', 'life': int(m.group(1))}
        if cls == 'TapSourceUnlessPaysEffect' and len(args) == 1 and (
                m := re.fullmatch(r'new BeholdCost\(SubType\.(\w+)\)', args[0].strip())):
            return {'class': 'TapSourceUnlessBeholdEffect', 'subtype': subtype_names()[m.group(1)]}
        if cls == 'TransformSourceEffect' and not args:
            return {'class': cls}
        # "then shuffle" as a spell's own effect (Through the Forest Gate) or optional (Ponder)
        if cls == 'ShuffleLibrarySourceEffect' and not args:
            return {'class': cls}
        if cls == 'ShuffleLibrarySourceEffect' and args == ['true']:
            return {'class': 'ShuffleLibrarySourceOptionalEffect'}
        if cls == 'NonbasicLandsAreMountainsEffect' and not args:
            return {'class': cls}
        if cls == 'CreateTwiceThatManyTokensEffect' and not args:
            return {'class': cls}
        # resolving, until end of turn (Kaya, Geist Hunter's -2): the same effect, kept for the turn
        if cls == 'CreateTwiceThatManyTokensEffect' and args == ['Duration.EndOfTurn']:
            return {'class': cls}
        # "if one or more (+1/+1) counters would be put on a … you control, that many plus one are put on it instead"
        if cls == 'ModifyCountersAddedEffect' and len(args) == 2 \
                and (args[1].strip() == 'null' or args[1].strip() in COUNTERS):
            out = {'class': cls, 'filter': self.filter(args[0]), 'plus': 1}
            if args[1].strip() != 'null':
                out['counter'] = COUNTERS[args[1].strip()]
            return out
        if cls == 'MaximumHandSizeControllerEffect' and [a.strip() for a in args] in ([
                'Integer.MAX_VALUE', 'Duration.WhileOnBattlefield', 'MaximumHandSizeControllerEffect.HandSizeModification.SET'], [
                'Integer.MAX_VALUE', 'Duration.WhileOnBattlefield', 'HandSizeModification.SET']):
            return {'class': 'NoMaximumHandSizeEffect'}
        if cls == 'MaximumHandSizeControllerEffect' and [a.strip() for a in args] in ([
                'Integer.MAX_VALUE', 'Duration.WhileOnBattlefield', 'MaximumHandSizeControllerEffect.HandSizeModification.SET',
                'TargetController.ANY'], ['Integer.MAX_VALUE', 'Duration.WhileOnBattlefield', 'HandSizeModification.SET',
                                         'TargetController.ANY']):
            return {'class': 'NoMaximumHandSizeAllEffect'}
        # "{this} can't attack or block unless you pay {2}" (Qal Sisma Behemoth: the `ManaCosts` constructor makes it
        # `ATTACK_AND_BLOCK` whatever restriction it's given)
        if cls == 'CantAttackBlockUnlessPaysSourceEffect' and len(args) == 2 \
                and (mc := re.fullmatch(r'new ManaCostsImpl<?>?\("(\{[^"]*\})"\)', args[0].strip())):
            return {'class': cls, 'cost': mc.group(1), 'attack': True, 'block': True}
        # "enchanted creature can't attack or block unless its controller pays {3}" (Oppressive Rays)
        if cls == 'CantAttackBlockUnlessPaysAttachedEffect' and len(args) == 2 \
                and args[1].strip() == 'AttachmentType.AURA' \
                and (mc := re.fullmatch(r'new ManaCostsImpl<?>?\("(\{[^"]*\})"\)', args[0].strip())):
            return {'class': 'CantAttackBlockUnlessPaysSourceEffect', 'cost': mc.group(1), 'attack': True,
                    'block': True, 'attached': True}
        # (text): "sacrifice that creature", the target's controller sacrificing it (a delayed threaten's)
        if cls == 'SacrificeTargetEffect' and len(args) == 1 and re.fullmatch(r'"[^"]*"', args[0].strip()):
            return {'class': cls}
        # "you don't lose the game for having 0 or less life" (Marina Vendrell's Grimoire)
        if cls == 'DontLoseByZeroOrLessLifeEffect' and [a.strip() for a in args] == ['Duration.WhileOnBattlefield']:
            return {'class': cls}
        # Iroh, Grand Lotus: during your turn, each non-Lesson instant and sorcery card in your graveyard has flashback
        # for its mana cost (`false`), each Lesson card flashback {1} (`true`)
        if cls == 'IrohGrandLotusEffect' and len(args) == 1 and args[0].strip() in ('true', 'false') \
                and 'class IrohGrandLotusEffect' in (getattr(self, 'source', None) or ''):
            if args[0].strip() == 'true':
                return {'class': 'GraveyardFlashbackEffect', 'filter': [{'p': 'subtype', 's': 'Lesson'}],
                        'cost': '{1}', 'your_turn': True}
            return {'class': 'GraveyardFlashbackEffect', 'your_turn': True,
                    'filter': [_INSTANT_OR_SORCERY, {'p': 'not', 'x': {'p': 'subtype', 's': 'Lesson'}}]}
        # "your maximum hand size is eight" (Doctor Octopus)
        if cls == 'MaximumHandSizeControllerEffect' and len(args) == 3 and re.fullmatch(r'\d+', args[0].strip()) \
                and args[1].strip() == 'Duration.WhileOnBattlefield' \
                and args[2].strip() in ('MaximumHandSizeControllerEffect.HandSizeModification.SET', 'HandSizeModification.SET'):
            return {'class': 'MaximumHandSizeSetEffect', 'size': int(args[0])}
        # adapt N as an ability's effect: "if this has no +1/+1 counters, put N on it"
        if cls == 'AdaptEffect' and len(args) == 1 and re.fullmatch(r'\d+', args[0].strip()):
            return {'class': cls, 'amount': int(args[0])}
        # ("again" text after it, reminder shown): the words are the rule's only
        if cls == 'ProliferateEffect' and len(args) == 2 and re.fullmatch(r'"[^"]*"', args[0].strip()) \
                and args[1].strip() in ('true', 'false'):
            return {'class': cls}
        # (counter, amount, outcome): the outcome is only for the AI
        if cls == 'AddCountersTargetEffect' and len(args) == 3 and re.fullmatch(r'Outcome\.\w+', args[2].strip()):
            args = args[:2]
        # "your maximum hand size is equal to the number of hour counters on {this}" (Midnight Oil)
        if cls == 'MaximumHandSizeControllerEffect' and len(args) == 4 and args[0].strip().startswith('new ') \
                and args[1].strip() == 'Duration.WhileOnBattlefield' and args[3].strip() == 'TargetController.YOU' \
                and args[2].strip() in ('MaximumHandSizeControllerEffect.HandSizeModification.SET', 'HandSizeModification.SET'):
            return {'class': 'MaximumHandSizeSetEffect', 'size': self.amount(args[0])}
        # (counter, outcome): the outcome is only the AI's
        if cls == 'AddCountersTargetEffect' and len(args) == 2 and re.fullmatch(r'Outcome\.\w+', args[1].strip()):
            return {'class': cls, 'counter': self.value('counter', args[0].strip())}
        if cls == 'AddCountersTargetEffect' and len(args) == 2:
            return {'class': cls, 'counter': self.value('counter', args[0].strip()), 'value': self.amount(args[1])}
        # (effect, condition[, text])
        if cls == 'ConditionalOneShotEffect' and len(args) in (2, 3) \
                and (re.fullmatch(r'\w+Condition\.\w+', args[1].strip()) or args[1].strip() in self.conditions
                     or args[1].strip() in CONDITIONS
                     or card_handlers.condition(self, args[1]) is not None
                     or re.fullmatch(r'new InvertCondition\(\w+Condition\.\w+\)', args[1].strip())
                     or re.fullmatch(r'new \w+Condition\(.*\)', args[1].strip(), re.S)):
            return {'class': cls, 'effect': self.effect(args[0]), 'condition': self.condition(locked_in(args[1]))}
        # (null, otherwise, condition, text): the otherwise unless the condition holds (Mindwrack Demon)
        if cls == 'ConditionalOneShotEffect' and len(args) == 4 and args[0].strip() == 'null':
            return {'class': cls, 'effect': self.effect(args[1]),
                    'condition': self.condition('new InvertCondition(' + args[2].strip() + ')')}
        # (effect, otherwise, condition, text)
        if cls == 'ConditionalOneShotEffect' and len(args) == 4:
            return {'class': cls, 'effect': self.effect(args[0]), 'otherwise': self.effect(args[1]),
                    'condition': self.condition(args[2])}
        # "{this} doesn't untap during your untap step unless …" (Bombur): checked at the untap step
        if cls == 'ConditionalContinuousRuleModifyingEffect' and len(args) == 2 \
                and not args[1].strip().startswith('new LockedInCondition('):
            try:
                inner = self.effect(args[0])
            except Unsupported:
                inner = None
            if inner in ({'class': 'DontUntapInControllersUntapStepSourceEffect'},
                         {'class': 'DontUntapInControllersUntapStepEnchantedEffect'}):
                return {'class': 'ConditionalContinuousEffect', 'effect': inner, 'condition': self.condition(args[1])}
        # a spell's "if …, damage can't be prevented this turn" (Wild Slash's ferocious): worked out as it resolves
        # (`LockedInCondition`)
        if cls == 'ConditionalContinuousRuleModifyingEffect' and len(args) == 2 \
                and (l := re.fullmatch(r'new LockedInCondition\((.*)\)', args[1].strip(), re.S)):
            inner = self.effect(args[0])
            # (Icy Blast's ferocious: "those creatures don't untap during their controllers' next untap steps";
            # Scorching Lava: "that creature can't be regenerated this turn")
            if (inner.get('class') != 'DamageCantBePreventedEffect' or inner.get('duration') != 'EndOfTurn') \
                    and inner.get('class') not in ('DontUntapInControllersNextUntapStepTargetEffect',
                                                   'CantRegenerateTargetEffect'):
                raise Unsupported('effect ' + cls)
            return {'class': 'ConditionalOneShotEffect', 'effect': inner, 'condition': self.condition(l.group(1))}
        # a static "can't be countered" or "doesn't untap during your untap step" while a condition holds
        # (Exquisite Firecraft's spell mastery, Alirios): read where the engine reads the effect
        # (or a rule handler's, Gideon of the Trials' emblem: the condition is read around handlers' effects)
        if cls == 'ConditionalContinuousRuleModifyingEffect' and len(args) == 2 \
                and not args[1].strip().startswith('new LockedInCondition('):
            inner = self.effect(args[0])
            if inner.get('class') not in ('CantBeCounteredSourceEffect', 'DontUntapInControllersUntapStepSourceEffect',
                                          'CardStatic'):
                raise Unsupported('effect ' + cls)
            return {'class': 'ConditionalContinuousEffect', 'effect': inner, 'condition': self.condition(args[1])}
        # "gets +P/+T for as long as {this} remains tapped"
        if cls == 'ConditionalContinuousEffect' and len(args) in (2, 3) \
                and args[1].strip() == 'SourceTappedCondition.TAPPED' \
                and (bt := re.fullmatch(r'new BoostTargetEffect\(([^,]+),([^,]+),Duration\.Custom\)', canonical(args[0].strip()))):
            return {'class': 'BoostTargetWhileSourceTappedEffect',
                    'power': self.value('amount', bt.group(1).strip()),
                    'toughness': self.value('amount', bt.group(2).strip())}
        # "gets +2/+2 until end of turn if …" with no otherwise: worked out as it resolves (`LockedInCondition`)
        if cls == 'ConditionalContinuousEffect' and len(args) == 3 \
                and (re.fullmatch(r'new Boost(Target|Source|Controlled)Effect\(-?\d+,-?\d+(,Duration\.EndOfTurn(?:,[^()]+)?)?\)', canonical(args[0].strip()))
                     or re.fullmatch(r'new GainAbilityTargetEffect\((new \w+Ability\(\)|\w+Ability\.getInstance\(\))(,Duration\.EndOfTurn)?\)', canonical(args[0].strip()))
                     or re.fullmatch(r'new (GainAbilityControlled|GainAbilityAll|LoseAbilityAll)Effect\(.*,Duration\.EndOfTurn(?:,[^()]+)*\)', canonical(args[0].strip()))) \
                and (l := re.fullmatch(r'new LockedInCondition\((.*)\)', args[1].strip(), re.S)):
            return {'class': 'ConditionalOneShotEffect', 'effect': self.effect(args[0]), 'condition': self.condition(l.group(1))}
        # a spell's "+2/+2, or +4/+4 instead if …": worked out as it resolves (`LockedInCondition`)
        if cls == 'ConditionalContinuousEffect' and len(args) == 4 \
                and (all(re.fullmatch(r'new Boost(Target|Source)Effect\(-?\d+,-?\d+(,Duration\.EndOfTurn)?\)', a.strip()) for a in args[:2])
                     or all(re.fullmatch(r'new GainAbilityTargetEffect\(\w+Ability\.getInstance\(\)(,Duration\.EndOfTurn)?\)', canonical(a.strip())) for a in args[:2])
                     or all(re.fullmatch(r'new BecomesCreatureTargetEffect\(.*,false,false,Duration\.EndOfTurn\)', canonical(a.strip())) for a in args[:2])):
            c = args[2].strip()
            if (l := re.fullmatch(r'new LockedInCondition\((.*)\)', c, re.S)):
                c = l.group(1)
            return {'class': 'ConditionalOneShotEffect', 'effect': self.effect(args[0]), 'otherwise': self.effect(args[1]),
                    'condition': self.condition(c)}
        # "discard a card at random" (`randomDiscard`: Curse-Marred Demon)
        if cls == 'DiscardControllerEffect' and len(args) == 2 and re.fullmatch(r'\d+', args[0].strip()) \
                and args[1].strip() == 'true':
            return {'class': cls, 'amount': int(args[0]), 'random': True}
        # "discards cards at random" (`randomDiscard`: Black Cat, Mind Twist, Mind Shatter)
        if cls == 'DiscardTargetEffect' and len(args) == 2 and args[1].strip() == 'true':
            return {'class': cls, 'amount': self.amount(args[0]), 'random': True}
        if cls == 'DrawCardTargetEffect' and len(args) == 2 and args[1].strip() in ('true', 'false'):
            return {'class': cls, 'amount': self.amount(args[0]), 'optional': args[1].strip() == 'true'}
        if cls == 'GoadTargetEffect' and (not args or (len(args) == 1 and args[0].strip() == 'Duration.UntilYourNextTurn')):
            return {'class': cls}
        if cls == 'DrawDiscardTargetEffect' and len(args) == 2 and all(re.fullmatch(r'\d+', a.strip()) for a in args):
            return {'class': cls, 'draw': int(args[0]), 'discard': int(args[1])}
        if cls == 'CreateTokenTargetEffect' and len(args) == 1 and (m := re.fullmatch(r'new (\w+Token)\(\)', args[0].strip())):
            return {'class': cls, 'token': token(m.group(1))}
        if cls == 'CreateTokenTargetEffect' and len(args) == 2 and (m := re.fullmatch(r'new (\w+Token)\(\)', args[0].strip())):
            return {'class': cls, 'token': token(m.group(1)), 'amount': self.value('amount', args[1])}
        # "target opponent creates a tapped Powerstone token" (Thran Spider)
        if cls == 'CreateTokenTargetEffect' and len(args) == 3 and args[2].strip() in ('true', 'false') \
                and (m := re.fullmatch(r'new (\w+Token)\(\)', args[0].strip())):
            out = {'class': cls, 'token': token(m.group(1)), 'amount': self.value('amount', args[1])}
            if args[2].strip() == 'true':
                out['tapped'] = True
            return out
        # "it becomes an artifact creature until end of turn"
        if cls == 'AddCardTypeSourceEffect' and len(args) >= 2 and args[0].strip() == 'Duration.EndOfTurn' \
                and all(re.fullmatch(r'CardType\.[A-Z]+', a.strip()) for a in args[1:]):
            return {'class': cls, 'types': [a.strip()[9:] for a in args[1:]], 'duration': 'EndOfTurn'}
        if cls == 'AddCardTypeTargetEffect' and len(args) >= 2 \
                and args[0].strip() in ('Duration.EndOfTurn', 'Duration.WhileOnBattlefield', 'Duration.Custom') \
                and all(re.fullmatch(r'CardType\.[A-Z]+', a.strip()) for a in args[1:]):
            return {'class': cls, 'types': [a.strip()[9:] for a in args[1:]],
                    'duration': 'EndOfTurn' if args[0].strip() == 'Duration.EndOfTurn' else 'WhileOnBattlefield'}
        # "target player gets N poison counters": `Player.addCounters` on the pointer's player
        if cls == 'AddPoisonCounterTargetEffect' and len(args) == 1 and re.fullmatch(r'\d+', args[0].strip()):
            return self.effect('new AddCountersTargetEffect(CounterType.POISON.createInstance(%s))' % args[0].strip())
        # "target creature becomes a Dinosaur in addition to its other types" (until end of turn, or for as long as
        # it stays: `Duration.Custom`; `WhileOnBattlefield` would end with the source, which the engine doesn't keep)
        if cls == 'AddCardSubTypeTargetEffect' and len(args) == 2 and re.fullmatch(r'SubType\.\w+', args[0].strip()) \
                and args[1].strip() in ('Duration.EndOfTurn', 'Duration.Custom', 'Duration.WhileOnBattlefield'):
            return {'class': cls, 'subtype': subtype_names()[args[0].strip()[8:]],
                    'duration': 'EndOfTurn' if args[1].strip() == 'Duration.EndOfTurn' else 'WhileOnBattlefield'}
        # `BecomesCreatureTypeTargetEffect(duration, subtype, false)`: "it becomes a Vampire in addition to its other
        # types" (Olivia, Mobilized for War). `WhileOnBattlefield` from a resolving ability ends only when the source
        # is gone from the game (`ContinuousEffectsList.removeInactiveEffects`), so it lasts as long as the target stays
        if cls == 'BecomesCreatureTypeTargetEffect' and len(args) == 3 and re.fullmatch(r'SubType\.\w+', args[1].strip()) \
                and args[2].strip() == 'false' \
                and args[0].strip() in ('Duration.EndOfTurn', 'Duration.Custom', 'Duration.WhileOnBattlefield', 'Duration.EndOfGame'):
            return {'class': 'AddCardSubTypeTargetEffect', 'subtype': subtype_names()[args[1].strip()[8:]],
                    'duration': 'EndOfTurn' if args[0].strip() == 'Duration.EndOfTurn' else 'WhileOnBattlefield'}
        if cls == 'BecomesColorTargetEffect' and len(args) in (1, 2, 3):
            a = [x.strip() for x in args]
            dur_s = a[-1]
            if dur_s in ('Duration.EndOfTurn', 'Duration.Custom', 'Duration.WhileOnBattlefield', 'Duration.EndOfGame', 'Duration.WhileOnStack'):
                dur = 'EndOfTurn' if dur_s == 'Duration.EndOfTurn' else ('WhileOnStack' if dur_s == 'Duration.WhileOnStack' else 'WhileOnBattlefield')
                col, colorless, retain = None, False, False
                cmap = {'ObjectColor.WHITE': 'W', 'ObjectColor.BLUE': 'U', 'ObjectColor.BLACK': 'B',
                        'ObjectColor.RED': 'R', 'ObjectColor.GREEN': 'G'}
                ok = True
                if len(a) >= 2:
                    if a[0] in cmap:
                        col = cmap[a[0]]
                    elif a[0] == 'ObjectColor.COLORLESS':
                        colorless = True
                    elif a[0] == 'null':
                        col = None
                    else:
                        ok = False
                if len(a) == 3:
                    if a[1] in ('true', 'false'):
                        retain = a[1] == 'true'
                    else:
                        ok = False
                if ok:
                    out = {'class': cls, 'duration': dur}
                    if col is not None:
                        out['color'] = col
                    if colorless:
                        out['colorless'] = True
                    if retain:
                        out['retain'] = True
                    return out
        # (a Phyrexian, not black, is the per-card handler's: Portal to Phyrexia)
        if cls == 'AddCreatureTypeAdditionEffect' and len(args) == 2 and re.fullmatch(r'SubType\.\w+', args[0].strip()) \
                and args[1].strip() in ('true', 'false') \
                and (args[0].strip(), args[1].strip()) != ('SubType.PHYREXIAN', 'false'):
            return {'class': cls, 'subtype': subtype_names()[args[0].strip()[8:]], 'black': args[1].strip() == 'true'}
        # "this Vehicle becomes an artifact creature" (exhaust): for as long as it stays (`Duration.Custom` and
        # `WhileOnBattlefield` both end as it leaves); a resolving effect only (`static_effect` refuses it)
        if cls == 'AddCardTypeSourceEffect' and len(args) >= 2 and args[0].strip() in ('Duration.Custom', 'Duration.WhileOnBattlefield') \
                and all(re.fullmatch(r'CardType\.[A-Z]+', a.strip()) for a in args[1:]):
            return {'class': cls, 'types': [a.strip()[9:] for a in args[1:]], 'duration': 'WhileOnBattlefield'}
        # (its text may quote the granted ability: `\"When this creature dies, …\"`, Feign Death)
        if cls == 'GainAbilityTargetEffect' and len(args) == 3 \
                and re.fullmatch(r'"(?:[^"\\]|\\.)*"(?:\+"(?:[^"\\]|\\.)*")*', args[2].strip()):
            return self.effect('new GainAbilityTargetEffect(' + args[0] + ',' + args[1] + ')')
        if cls == 'UntapAttachedEffect' and (not args or (len(args) == 2 and args[0].strip() in (
                'AttachmentType.AURA', 'AttachmentType.EQUIPMENT') and re.fullmatch(r'"[^"]*"', args[1].strip()))):
            return {'class': cls}
        if cls in ('UntapAllControllerEffect', 'UntapAllEffect') and 1 <= len(args) <= 2:
            f = self.filter(args[0])
            # `UntapAllControllerEffect`: only the controller's permanents (Paradox Engine)
            if cls == 'UntapAllControllerEffect' and {'p': 'controller', 'who': 'you'} not in f:
                f = f + [{'p': 'controller', 'who': 'you'}]
            return {'class': 'UntapAllEffect', 'filter': f}
        # `UntapAllLandsControllerEffect()`: the lands you control (Beledros Witherbloom)
        if cls == 'UntapAllLandsControllerEffect' and not args:
            return {'class': 'UntapAllEffect', 'filter': [{'p': 'type', 't': 'LAND'}, {'p': 'controller', 'who': 'you'}]}
        if cls == 'DamageWithPowerFromOneToAnotherTargetEffect' and len(args) == 1 and re.fullmatch(r'"[^"]*"', args[0].strip()):
            return {'class': cls}
        # `("", 2)`: twice its power (Animist's Might)
        if cls == 'DamageWithPowerFromOneToAnotherTargetEffect' and len(args) == 2 \
                and re.fullmatch(r'"[^"]*"', args[0].strip()) and re.fullmatch(r'\d+', args[1].strip()):
            return {'class': cls, 'multiplier': int(args[1])} if int(args[1]) != 1 else {'class': cls}
        if cls == 'DamageAllControlledTargetEffect' and 1 <= len(args) <= 2:
            return {'class': cls, 'amount': self.amount(args[0]),
                    'filter': self.filter(args[1]) if len(args) == 2 else [CREATURE]}
        if cls == 'DistributeCountersEffect' and [a.strip() for a in args] == ['CounterType.M1M1']:
            return {'class': 'DistributeM1M1CountersEffect'}
        if cls == 'DistributeCountersEffect' and [a.strip() for a in args] == ['CounterType.P1P1']:
            return {'class': 'DistributeCountersEffect'}
        if cls == 'PreventDamageByChosenSourceEffect' and len(args) == 2 and args[1].strip() == 'true':
            return {'class': 'PreventCombatDamageByChosenEffect', 'filter': self.filter(args[0])}
        if cls == 'PreventAllDamageToSourceEffect' and [a.strip() for a in args] == ['Duration.EndOfTurn']:
            return {'class': cls}
        if cls == 'RevealHandTargetEffect' and len(args) <= 1:
            return {'class': cls}
        if cls == 'PreventDamageToSourceEffect' and len(args) == 2:
            dur, amt = args[0].strip(), args[1].strip()
            if dur == 'Duration.EndOfTurn' and re.fullmatch(r'\d+', amt):
                return {'class': 'PreventDamageToSourceEffect', 'amount': int(amt)}
            if dur == 'Duration.WhileOnBattlefield' and amt == 'Integer.MAX_VALUE':
                return {'class': 'PreventAllDamageToSourceEffect'}
        if cls == 'TapAllEffect' and len(args) == 1:
            return {'class': cls, 'filter': self.filter(args[0])}
        if cls == 'RevealCardsFromLibraryUntilEffect' and len(args) == 3 \
                and [a.strip() for a in args[1:]] == ['PutCards.HAND', 'PutCards.BOTTOM_RANDOM']:
            return {'class': 'RevealUntilToHandEffect', 'filter': self.filter(args[0])}
        if cls == 'GainControlAllControlledTargetEffect' and len(args) == 1:
            return {'class': cls, 'filter': self.filter(args[0])}
        if cls == 'CantAttackTargetEffect' and len(args) == 1 \
                and args[0].strip() in ('Duration.EndOfTurn', 'Duration.UntilYourNextTurn'):
            return {'class': 'GainAbilityTargetEffect', 'ability': {'class': 'CantAttackAbility'},
                    'duration': DURATIONS[args[0].strip()]}
        if cls in ('TapEnchantedEffect', 'DontUntapInControllersUntapStepEnchantedEffect') and len(args) <= 1:
            return {'class': cls}
        if cls in ('DiscardHandDrawSameNumberSourceEffect', 'MustBeBlockedByAtLeastOneSourceEffect') and not args:
            return {'class': cls}
        if cls == 'MustBeBlockedByAtLeastOneAttachedEffect' and not args:
            return {'class': cls}
        if cls == 'MustBeBlockedByAtLeastOneSourceEffect' and [a.strip() for a in args] == ['Duration.WhileOnBattlefield']:
            return {'class': cls}
        # "the \"legend rule\" doesn't apply to <filter>" (a static's; every permanent without a filter)
        if cls == 'LegendRuleDoesntApplyEffect' and len(args) <= 1:
            return {'class': cls, 'filter': self.filter(args[0]) if args else []}
        # "{this} can't be blocked except by N or more creatures" (a static's, `setMinBlockedBy`)
        if cls == 'CantBeBlockedByOneEffect' and len(args) == 1 and re.fullmatch(r'\d+', args[0].strip()):
            return {'class': cls, 'amount': int(args[0].strip())}
        # "each creature of the filter can't be blocked except by N or more creatures" (a static's, Sonorous Howlbonder)
        if cls == 'CantBeBlockedByOneAllEffect' and len(args) == 2 and re.fullmatch(r'\d+', args[0].strip()):
            return {'class': cls, 'amount': int(args[0].strip()), 'filter': self.filter(args[1].strip())}
        # "… for as long as you control this" (taken as for good)
        if cls == 'GainAbilityTargetEffect' and len(args) in (2, 3) and args[1].strip() == 'Duration.Custom' \
                and (len(args) == 2 or args[2].strip().startswith('"')):
            # `Duration.Custom` with nothing to end it: while the permanent stays (The Book of Exalted Deeds)
            return self.effect('new GainAbilityTargetEffect(' + args[0] + ',Duration.WhileOnBattlefield)')
        if cls == 'GainAbilityTargetEffect' and len(args) == 2 and args[1].strip() == 'Duration.WhileControlled':
            return self.effect('new GainAbilityTargetEffect(' + args[0] + ',Duration.WhileOnBattlefield)')
        # "this spell has flash as long as …" (`Zone.ALL`): the card's own conditional "as though it had flash"
        if cls == 'ConditionalContinuousEffect' and len(args) == 3 and re.fullmatch(
                r'new GainAbilitySourceEffect\(FlashAbility\.getInstance\(\),Duration\.(?:WhileOnBattlefield|EndOfGame),true\)',
                canonical(args[0].strip())):
            return {'class': 'ConditionalAsThoughEffect', 'effect': {'class': 'CastAsThoughItHadFlashSourceEffect'},
                    'condition': self.condition(args[1].strip())}
        if cls == 'GainAbilitySourceEffect' and len(args) == 3 and args[1].strip() == 'Duration.WhileOnStack' \
                and args[2].strip() == 'true':
            return {'class': 'GainAbilitySourceEffect', 'ability': self.ability(args[0]), 'duration': 'WhileOnStack'}
        # (the engine's enchanted-loses-all is unconditional)
        if cls == 'ConditionalContinuousEffect' and args and 'LoseAllAbilitiesAttachedEffect' in args[0]:
            raise Unsupported('conditional LoseAllAbilitiesAttachedEffect')
        # a static "prevent all damage that would be dealt to {this} during your turn" (Gideon Blackblade)
        if cls == 'ConditionalPreventionEffect' and len(args) == 3 \
                and canonical(args[0].strip()) == 'new PreventAllDamageToSourceEffect(Duration.WhileOnBattlefield)' \
                and not args[1].strip().startswith('new LockedInCondition('):
            return {'class': 'ConditionalContinuousEffect', 'effect': {'class': 'PreventAllDamageToSourceEffect'},
                    'condition': self.condition(args[1])}
        # "if it's an artifact, it gains …": worked out as it resolves
        if cls == 'ConditionalContinuousEffect' and len(args) == 3 \
                and re.fullmatch(r'new GainAbilityTargetEffect\(.*,Duration\.EndOfTurn\)', canonical(args[0].strip()), re.S) \
                and (l := re.fullmatch(r'new LockedInCondition\((.*)\)', args[1].strip(), re.S)):
            return {'class': 'ConditionalOneShotEffect', 'effect': self.effect(args[0]), 'condition': self.condition(l.group(1))}
        # "target creature can't block this turn"
        # "this creature can't block" (a static): it has can't block
        if cls == 'CantBlockSourceEffect' and [a.strip() for a in args] == ['Duration.WhileOnBattlefield']:
            return {'class': 'GainAbilitySourceEffect', 'ability': {'class': 'CantBlockAbility'},
                    'duration': DURATIONS['Duration.WhileOnBattlefield']}
        # "{this} deals N damage to target creature and M damage to you"
        if cls == 'DamageTargetAndYouEffect' and len(args) in (1, 2) and all(re.fullmatch(r'\d+', a.strip()) for a in args):
            n = [int(a) for a in args]
            return {'class': 'Effects', 'effects': [{'class': 'DamageTargetEffect', 'amount': n[0]},
                                                    {'class': 'DamageControllerEffect', 'amount': n[-1]}]}
        # "sacrifice {this} unless <condition>"
        if cls == 'SacrificeSourceUnlessConditionEffect' and len(args) == 1:
            return {'class': 'ConditionalOneShotEffect', 'condition': self.condition(args[0]),
                    'otherwise': {'class': 'SacrificeSourceEffect'}}
        if cls == 'CantBlockTargetEffect' and [a.strip() for a in args] == ['Duration.EndOfTurn']:
            return {'class': 'GainAbilityTargetEffect', 'ability': {'class': 'CantBlockAbility'}, 'duration': 'EndOfTurn'}
        # "target creature can't attack or block until your next turn" (Spara's Adjudicators; the end-of-turn one is
        # a handler, cant_attack_block_target_effect.rs): the engine's "can't attack" and "can't block" until then
        if cls == 'CantAttackBlockTargetEffect' and [a.strip() for a in args] == ['Duration.UntilYourNextTurn']:
            return {'class': 'Effects', 'effects': [
                {'class': 'GainAbilityTargetEffect', 'ability': {'class': k}, 'duration': 'UntilYourNextTurn'}
                for k in ('CantAttackAbility', 'CantBlockAbility')]}
        # "target creature can't be blocked by <filter> this turn"
        if cls == 'CantBeBlockedByAllTargetEffect' and len(args) == 2 and args[1].strip() == 'Duration.EndOfTurn':
            return {'class': 'GainAbilityTargetEffect', 'ability': {'class': 'CantBeBlockedByAbility', 'filter': self.filter(args[0])},
                    'duration': 'EndOfTurn'}
        if cls == 'SearchLibraryGraveyardPutInHandEffect' and 1 <= len(args) <= 3 \
                and all(a.strip() in ('true', 'false') for a in args[1:]):
            return {'class': cls, 'filter': self.filter(args[0]), 'both': len(args) >= 2 and args[1].strip() == 'true'}
        if cls == 'ScryTargetEffect' and len(args) == 1:
            return {'class': cls, 'amount': self.value('amount', args[0])}
        if cls == 'ExileTopXMayPlayUntilEffect' and len(args) in (2, 3) \
                and args[-1].strip() in ('Duration.EndOfTurn', 'Duration.UntilEndOfYourNextTurn',
                                         'Duration.UntilYourNextEndStep', 'Duration.WhileControlled'):
            return {'class': cls, 'amount': self.value('amount', args[0]),
                    'choose_one': len(args) == 3 and args[1].strip() == 'true',
                    'duration': args[-1].strip().split('.')[1]}
        if cls == 'CastAsThoughItHadFlashAllEffect' and len(args) == 3 and args[0].strip() == 'Duration.WhileOnBattlefield' \
                and args[2].strip() in ('false', 'true'):
            out = {'class': cls, 'filter': self.filter(args[1])}
            if args[2].strip() == 'true':
                out['any_player'] = True
            return out
        if cls == 'BlocksIfAbleAllEffect' and len(args) in (1, 2):
            out = {'class': cls, 'filter': self.filter(args[0])}
            if len(args) == 2:
                ds = args[1].strip()
                if ds == 'Duration.EndOfTurn':
                    out['duration'] = 'EndOfTurn'
                elif ds == 'Duration.WhileOnBattlefield':
                    out['duration'] = 'WhileOnBattlefield'
                else:
                    raise Unsupported('effect ' + x)
            return out
        if cls == 'SetCardColorAttachedEffect' and len(args) == 3 \
                and args[1].strip() == 'Duration.WhileOnBattlefield' \
                and args[2].strip().startswith('AttachmentType.'):
            cmap = {'ObjectColor.WHITE': 'W', 'ObjectColor.BLUE': 'U', 'ObjectColor.BLACK': 'B',
                    'ObjectColor.RED': 'R', 'ObjectColor.GREEN': 'G'}
            c0 = args[0].strip()
            if c0 in cmap:
                return {'class': cls, 'colors': [cmap[c0]]}
            if c0 == 'ObjectColor.COLORLESS':
                return {'class': cls, 'colors': []}
        if cls == 'SetCardSubtypeAttachedEffect' and len(args) >= 3 \
                and args[0].strip() == 'Duration.WhileOnBattlefield' \
                and args[1].strip().startswith('AttachmentType.') \
                and all(re.fullmatch(r'SubType\.\w+', a.strip()) for a in args[2:]):
            return {'class': cls, 'subtypes': [subtype_names()[a.strip()[8:]] for a in args[2:]]}
        if cls == 'ActivateAbilitiesAnyTimeYouCouldCastInstantEffect' and len(args) in (1, 2):
            ac = args[0].strip()
            if ac in ('EquipAbility.class', 'LoyaltyAbility.class'):
                return {'class': cls, 'ability_class': ac[:-6]}
        if cls == 'CastAsThoughItHadFlashAllEffect' and len(args) == 2 and args[0].strip() == 'Duration.UntilYourNextTurn':
            return {'class': 'CastAsThoughItHadFlashUntilYourNextTurnEffect', 'filter': self.filter(args[1])}
        if cls == 'CastAsThoughItHadFlashAllEffect' and len(args) == 2 and args[0].strip() == 'Duration.EndOfTurn':
            return {'class': 'CastAsThoughItHadFlashThisTurnEffect', 'filter': self.filter(args[1])}
        if cls == 'CastAsThoughItHadFlashAllEffect' and len(args) == 3 and args[0].strip() == 'Duration.EndOfTurn' \
                and args[2].strip() == 'false':
            return {'class': 'CastAsThoughItHadFlashThisTurnEffect', 'filter': self.filter(args[1])}
        if cls == 'ConniveSourceEffect' and args in (['"{this}"'], []):
            return {'class': cls}
        if cls == 'DynamicManaEffect' and len(args) in (2, 3) \
                and (n := re.fullmatch(r'Mana\.(White|Blue|Black|Red|Green|Colorless)Mana\(1\)', args[0].strip())) \
                and (len(args) == 2 or re.fullmatch(r'"[^"]*"', args[2].strip())):
            out = {'class': cls, 'amount': self.amount(args[1])}
            if n.group(1) != 'Colorless':
                out['color'] = COLOR_LETTERS[n.group(1)]
            return out
        # "add {R}. Until end of turn, you don't lose this mana as steps and phases end" (`UntilEndOfTurnManaEffect`)
        if cls == 'UntilEndOfTurnManaEffect' and len(args) == 1:
            out = self.effect('new BasicManaEffect(' + args[0] + ')')
            out['until_end_of_turn'] = True
            return out
        # a triggered ability's "add {R}{R}" (Gloin): the same mana, into the controller's pool as it resolves
        if cls == 'AddManaToManaPoolSourceControllerEffect' and len(args) == 1:
            return self.effect('new BasicManaEffect(' + args[0] + ')')
        # "you gain hexproof until end of turn" (as it resolves), or "protection from everything until your next turn" (The One Ring)
        if cls == 'GainAbilityControllerEffect' and len(args) == 2 and args[1].strip() == 'Duration.EndOfTurn':
            return {'class': cls, 'ability': self.ability(args[0]), 'until_end_of_turn': True}
        if cls == 'GainAbilityControllerEffect' and len(args) == 2 and args[1].strip() == 'Duration.UntilYourNextTurn':
            return {'class': cls, 'ability': self.ability(args[0]), 'until_your_next_turn': True}
        if cls == 'BasicManaEffect' and len(args) == 1:
            a = args[0].strip()
            if (n := re.fullmatch(r'newMana\(ManaType\.(WHITE|BLUE|BLACK|RED|GREEN|COLORLESS),(\d+)\)', a.replace(' ', ''))):
                colored = [0] * 5
                if n.group(1) == 'COLORLESS':
                    return {'class': cls, 'colored': colored, 'colorless': int(n.group(2))}
                colored[['WHITE', 'BLUE', 'BLACK', 'RED', 'GREEN'].index(n.group(1))] = int(n.group(2))
                return {'class': cls, 'colored': colored, 'colorless': 0}
            n = re.fullmatch(r'newMana\((\d+),(\d+),(\d+),(\d+),(\d+),0,0,(\d+)\)', a.replace(' ', ''))
            if n:
                v = [int(x) for x in n.groups()]
                return {'class': cls, 'colored': v[:5], 'colorless': v[5]}
            n = re.fullmatch(r'Mana\.(White|Blue|Black|Red|Green|Colorless)Mana\((\d+)\)', a)
            if n:
                colored = [0] * 5
                if n.group(1) == 'Colorless':
                    return {'class': cls, 'colored': colored, 'colorless': int(n.group(2))}
                colored[['White', 'Blue', 'Black', 'Red', 'Green'].index(n.group(1))] = int(n.group(2))
                return {'class': cls, 'colored': colored, 'colorless': 0}
        # amass: the Army token of the subtype (`AmassEffect.makeToken`)
        if cls == 'AmassEffect' and len(args) in (2, 3) and (m := re.fullmatch(r'SubType\.(ORC|ZOMBIE|SLIVER|GOBLIN)', args[1].strip())) \
                and (len(args) == 2 or args[2].strip() in ('true', 'false')):
            return {'class': cls, 'amount': self.amount(args[0].strip()), 'subtype': subtype_names()[m.group(1)],
                    'token': token(m.group(1).title() + 'ArmyToken')}
        if cls == 'CreateTokenControllerTargetEffect' and len(args) == 1 and (m := re.fullmatch(r'new (\w+Token)\(\)', args[0].strip())):
            return {'class': cls, 'token': token(m.group(1)), 'amount': 1, 'tapped': False}
        if cls == 'CreateTokenControllerTargetEffect' and len(args) == 3 \
                and (m := re.fullmatch(r'new (\w+Token)\(\)', args[0].strip())) and re.fullmatch(r'\d+', args[1].strip()):
            return {'class': cls, 'token': token(m.group(1)), 'amount': int(args[1]), 'tapped': args[2].strip() == 'true'}
        if cls == 'BoostOpponentsEffect' and len(args) == 3 and re.fullmatch(r'-?\d+', args[0].strip()) \
                and re.fullmatch(r'-?\d+', args[1].strip()):
            return {'class': 'BoostAllEffect', 'power': int(args[0]), 'toughness': int(args[1]),
                    'duration': self.value('duration', args[2].strip()),
                    'filter': [CREATURE, {'p': 'controller', 'who': 'opponent'}], 'exclude_source': False}
        # `BoostAllOfChosenSubtypeEffect(power, toughness, duration, excludeSource)`
        if cls == 'BoostAllOfChosenSubtypeEffect' and len(args) == 4 and args[3].strip() in ('true', 'false') \
                and re.fullmatch(r'-?\d+', args[0].strip()) and re.fullmatch(r'-?\d+', args[1].strip()):
            return {'class': cls, 'power': int(args[0]), 'toughness': int(args[1]),
                    'exclude_source': args[3].strip() == 'true'}
        # `BoostAllEffect(power, toughness, duration, excludeSource)`: all creatures (`FILTER_PERMANENT_CREATURES`),
        # "all other creatures" with `true`
        if cls == 'BoostAllEffect' and len(args) == 4 and args[3].strip() in ('true', 'false') \
                and re.fullmatch(r'-?\d+', args[0].strip()) and re.fullmatch(r'-?\d+', args[1].strip()):
            return {'class': cls, 'power': int(args[0]), 'toughness': int(args[1]),
                    'duration': self.value('duration', args[2].strip()),
                    'filter': self.filter('StaticFilters.FILTER_PERMANENT_CREATURES'),
                    'exclude_source': args[3].strip() == 'true'}
        if cls == 'SpellCostReductionForEachSourceEffect' and len(args) == 2 and re.fullmatch(r'\d+', args[0].strip()):
            return {'class': cls, 'per': int(args[0]), 'amount': self.amount(args[1])}
        if cls == 'ReturnCardChosenFromGraveyardEffect' and len(args) == 3 and args[2].strip() == 'PutCards.HAND' \
                and args[0].strip() in ('true', 'false'):
            return {'class': cls, 'filter': self.filter(args[1]), 'optional': args[0].strip() == 'true'}
        if cls == 'RevealLibraryPickControllerEffect' and len(args) in (5, 6) and re.fullmatch(r'\d+', args[0].strip()) \
                and re.fullmatch(r'\d+', args[1].strip()) and args[4].strip() == 'PutCards.GRAVEYARD' \
                and args[3].strip() in ('PutCards.BATTLEFIELD', 'PutCards.BATTLEFIELD_TAPPED') \
                and (len(args) == 5 or args[5].strip() in ('true', 'false')):
            return {'class': cls, 'amount': int(args[0]), 'pick': int(args[1]), 'filter': self.filter(args[2]),
                    'optional': len(args) == 5 or args[5].strip() == 'true', 'to': args[3].strip()[9:]}
        if cls == 'RevealLibraryPickControllerEffect' and len(args) in (5, 6) and re.fullmatch(r'\d+', args[0].strip()) \
                and re.fullmatch(r'\d+', args[1].strip()) and [a.strip() for a in args[3:5]] == ['PutCards.HAND', 'PutCards.GRAVEYARD'] \
                and (len(args) == 5 or args[5].strip() in ('true', 'false')):
            return {'class': cls, 'amount': int(args[0]), 'pick': int(args[1]), 'filter': self.filter(args[2]),
                    'optional': len(args) == 5 or args[5].strip() == 'true'}
        # Ainok Wayfarer: "If you don't, put a +1/+1 counter on this creature" (the otherwise effect)
        if cls == 'MillThenPutInHandEffect' and len(args) == 3 and re.fullmatch(r'\d+', args[0].strip()) \
                and args[2].strip().startswith('new '):
            return {'class': cls, 'amount': int(args[0]), 'filter': self.filter(args[1]), 'optional': True,
                    'otherwise': self.effect(args[2])}
        # (Patient Naturalist: "If you don't, create a Treasure token", not optional)
        if cls == 'MillThenPutInHandEffect' and len(args) == 4 and re.fullmatch(r'\d+', args[0].strip()) \
                and args[2].strip().startswith('new ') and args[3].strip() in ('true', 'false'):
            return {'class': cls, 'amount': int(args[0]), 'filter': self.filter(args[1]),
                    'optional': args[3].strip() == 'true', 'otherwise': self.effect(args[2])}
        # "up to M of them" (Smuggler's Surprise): `(n, filter, null, optional, M)`
        if cls == 'MillThenPutInHandEffect' and len(args) == 5 and re.fullmatch(r'\d+', args[0].strip()) \
                and args[2].strip() == 'null' and re.fullmatch(r'\d+', args[4].strip()):
            return {'class': cls, 'amount': int(args[0]), 'filter': self.filter(args[1]),
                    'optional': args[3].strip() == 'true', 'max': int(args[4])}
        if cls == 'MillThenPutInHandEffect' and len(args) in (2, 3) and re.fullmatch(r'\d+', args[0].strip()):
            return {'class': cls, 'amount': int(args[0]), 'filter': self.filter(args[1]),
                    'optional': len(args) == 2 or args[2].strip() == 'true'}
        # "gets +p/+t as long as you control a <filter>" (Wild Nacatl)
        if cls == 'BoostSourceWhileControlsEffect' and len(args) == 3 and all(re.fullmatch(r'-?\d+', a.strip()) for a in args[1:]):
            return {'class': 'ConditionalContinuousEffect',
                    'effect': {'class': 'BoostSourceEffect', 'power': int(args[1]), 'toughness': int(args[2]),
                               'duration': 'WhileOnBattlefield'},
                    'condition': {'c': 'permanents', 'filter': self.filter(args[0]), 'cmp': 'OR_GREATER', 'n': 1}}
        # "this spell costs {2}{U} less to cast if …" (colored symbols and generic; not hybrid ones)
        if cls == 'SpellCostReductionSourceEffect' and len(args) == 2 \
                and (m := re.fullmatch(r'new ManaCostsImpl<>\("((?:\{(?:\d+|[WUBRGC])\})+)"\)', args[0].strip())):
            return {'class': cls, 'amount': 0, 'mana': m.group(1), 'condition': self.condition(args[1])}
        if cls == 'TimeTravelEffect' and len(args) <= 2:
            return {'class': 'TimeTravelEffect'}
        if cls == 'NextSpellCastHasAbilityEffect' and 1 <= len(args) <= 3:
            ab = self.ability(args[0].strip())
            filt = self.filter(args[1].strip()) if len(args) >= 2 else []
            tc = args[2].strip() if len(args) >= 3 else 'TargetController.SOURCE_CONTROLLER'
            if tc in ('TargetController.SOURCE_CONTROLLER', 'TargetController.SOURCE_TARGETS'):
                out = {'class': 'NextSpellCastHasAbilityEffect', 'ability': ab, 'filter': filt}
                if tc == 'TargetController.SOURCE_TARGETS':
                    out['target_player'] = True
                return out
        if cls == 'SpellCostReductionSourceEffect' and len(args) == 1 and not re.fullmatch(r'\d+', args[0].strip()):
            return {'class': 'SpellCostReductionForEachSourceEffect', 'per': 1, 'amount': self.amount(args[0])}
        if cls in ('SpellCostReductionSourceEffect', 'SpellCostIncreaseSourceEffect') and len(args) in (1, 2) \
                and re.fullmatch(r'\d+', args[0].strip()):
            out = {'class': cls, 'amount': int(args[0])}
            if len(args) == 2:
                out['condition'] = self.condition(args[1])
            return out
        # the "additional" flag only changes the text
        # Rest in Peace's: any player's cards, and tokens
        if cls == 'GraveyardFromAnywhereExileReplacementEffect' and [a.strip() for a in args] == ['false', 'true']:
            return {'class': cls}
        # yours only, tokens too (Hades)
        if cls == 'GraveyardFromAnywhereExileReplacementEffect' and [a.strip() for a in args] == ['true', 'true']:
            return {'class': cls, 'only_you': True}
        # yours only, cards only, this turn (Forgotten Cellar)
        if cls == 'GraveyardFromAnywhereExileReplacementEffect' and [a.strip() for a in args] == ['Duration.EndOfTurn']:
            return {'class': cls, 'only_you': True, 'cards_only': True, 'duration': 'EndOfTurn'}
        # the target card (a dies trigger's) back onto the battlefield, under your control or its owner's
        if cls == 'ReturnToBattlefieldUnderYourControlTargetEffect' and args in ([], ['false']):
            return {'class': 'ReturnFromGraveyardToBattlefieldTargetEffect', 'tapped': False}
        if cls == 'ReturnToBattlefieldUnderYourControlTargetEffect' and [a.strip() for a in args] == ['false', 'true']:
            return {'class': 'ReturnFromGraveyardToBattlefieldTargetEffect', 'tapped': True}
        # (…, description): the description is only its text ("return it", Journey to Eternity)
        if cls == 'ReturnToBattlefieldUnderYourControlTargetEffect' and len(args) == 3 \
                and [a.strip() for a in args[:2]] in (['false', 'false'], ['false', 'true']) \
                and re.fullmatch(r'"[^"]*"', args[2].strip()):
            return {'class': 'ReturnFromGraveyardToBattlefieldTargetEffect', 'tapped': args[1].strip() == 'true'}
        if cls == 'ReturnToBattlefieldUnderOwnerControlTargetEffect' and len(args) == 2 \
                and args[0].strip() in ('true', 'false') and args[1].strip() == 'false':
            return {'class': 'ReturnFromGraveyardToBattlefieldTargetEffect', 'tapped': args[0].strip() == 'true',
                    'owner': True, 'from_exile': True}
        # (counter, additional, tapped, returnFromExileZoneOnly): "additional" only changes the text
        if cls == 'ReturnToBattlefieldUnderOwnerControlWithCounterTargetEffect' and len(args) == 4 \
                and [a.strip() for a in args[1:]] in (['false', 'false', 'false'], ['false', 'true', 'false'],
                                                      ['true', 'false', 'false'], ['true', 'true', 'false']):
            return {'class': 'ReturnFromGraveyardToBattlefieldTargetEffect', 'tapped': args[2].strip() == 'true',
                    'owner': True, 'counters': self.value('counter', args[0].strip())}
        if cls == 'ReturnFromGraveyardToBattlefieldWithCounterTargetEffect' and len(args) in (1, 2) \
                and (len(args) == 1 or args[0].strip() in ('true', 'false')):
            return {'class': 'ReturnFromGraveyardToBattlefieldTargetEffect', 'tapped': False,
                    'counters': self.value('counter', args[-1].strip())}
        # (additional, tapped, attacking, counter): "tapped and attacking with a finality counter" (Grim Reaper)
        if cls == 'ReturnFromGraveyardToBattlefieldWithCounterTargetEffect' and len(args) == 4 \
                and all(a.strip() in ('true', 'false') for a in args[:3]):
            return {'class': 'ReturnFromGraveyardToBattlefieldTargetEffect', 'tapped': args[1].strip() == 'true',
                    'attacking': args[2].strip() == 'true', 'counters': self.value('counter', args[3].strip())}
        # (counter, additional, tapped, returnFromExileZoneOnly): "additional" only changes the text
        if cls == 'ReturnToBattlefieldUnderOwnerControlWithCounterTargetEffect' and len(args) == 4 \
                and all(a.strip() in ('true', 'false') for a in args[1:]) and args[3].strip() == 'false':
            return {'class': 'ReturnFromGraveyardToBattlefieldTargetEffect', 'tapped': args[2].strip() == 'true',
                    'owner': True, 'counters': self.value('counter', args[0].strip())}
        if cls == 'AddCountersAllEffect' and len(args) == 3:
            return {'class': cls, 'counter': self.value('counter', args[0].strip()), 'amount': self.amount(args[1]),
                    'filter': self.filter(args[2].strip())}
        # manifest dread, then counters on it
        if cls == 'ManifestDreadEffect':
            return {'class': cls, 'counters': [self.value('counter', a.strip()) for a in args if a.strip()]}
        # cloak (`ManifestEffect(amount, isPlural, cloakNotManifest)`)
        if cls == 'ManifestEffect' and len(args) == 3 and args[1].strip() in ('true', 'false') \
                and args[2].strip() in ('true', 'false'):
            return {'class': cls, 'amount': self.amount(args[0]), 'cloak': args[2].strip() == 'true'}
        # "as this is turned face up, put N +1/+1 counters on it" (a replacement of `TURN_FACE_UP`, not optional)
        if cls == 'AsTurnedFaceUpEffect' and len(args) == 2 and args[1].strip() == 'false':
            inner = self.effect(args[0])
            if inner.get('class') != 'AddCountersSourceEffect' or inner.get('amount'):
                raise Unsupported('AsTurnedFaceUpEffect ' + inner.get('class', ''))
            return {'class': cls, 'counter': inner['counter']}
        if cls == 'AddCountersSourceEffect' and len(args) == 2:
            return {'class': cls, 'counter': self.value('counter', args[0].strip()), 'amount': self.amount(args[1])}
        if cls == 'ReturnFromGraveyardAtRandomEffect' and len(args) in (2, 3) \
                and args[1].strip() in ('Zone.HAND', 'Zone.BATTLEFIELD') \
                and (len(args) == 2 or re.fullmatch(r'\d+', args[2].strip())):
            return {'class': 'ReturnFromGraveyardAtRandomEffect', 'filter': self.filter(args[0]),
                    'to': args[1].strip()[5:].lower(), 'amount': int(args[2]) if len(args) == 3 else 1}
        # investigate: create a Clue
        # "target player investigates": each target player creates a Clue
        if cls == 'InvestigateTargetEffect' and not args:
            return {'class': 'CreateTokenTargetEffect', 'token': token('ClueArtifactToken')}
        if cls == 'InvestigateEffect' and len(args) <= 1 and args != ['true'] and args != ['false']:
            return {'class': 'CreateTokenEffect', 'token': token('ClueArtifactToken'),
                    'amount': self.value('amount', args[0]) if args else 1}
        # `InvestigateEffect(false)`: no reminder text (a spell's text is Java's own, so only the Clue matters: Kellan,
        # Inquisitive Prodigy's Tail the Suspect)
        if cls == 'InvestigateEffect' and [a.strip() for a in args] == ['false']:
            return {'class': 'CreateTokenEffect', 'token': token('ClueArtifactToken'), 'amount': 1}
        # create a token, then (you may) attach this Equipment to it
        if cls == 'RegenerateAttachedEffect' and len(args) == 1 and args[0].startswith('AttachmentType.'):
            return {'class': 'RegenerateAttachedEffect'}
        if cls == 'DestroyAttachedToEffect' and len(args) in (1, 2):
            return {'class': 'DestroyAttachedToEffect', 'no_regen': len(args) == 2 and args[1].strip() == 'true'}
        if cls == 'BecomesColorSourceEffect' and len(args) in (1, 2):
            if len(args) == 1:
                return {'class': 'BecomesColorSourceEffect', 'duration': self.value('duration', args[0])}
            cm = re.fullmatch(r'ObjectColor\.(\w+)', canonical(args[0]))
            if cm and cm.group(1) in COLORS:
                return {'class': 'BecomesColorSourceEffect', 'color': COLORS[cm.group(1)], 'duration': self.value('duration', args[1])}
        if cls == 'AssignNoCombatDamageSourceEffect' and len(args) in (1, 2):
            dur = canonical(args[0])
            if dur in ('Duration.EndOfCombat', 'Duration.EndOfTurn'):
                return {'class': 'AssignNoCombatDamageSourceEffect', 'end_of_combat': dur == 'Duration.EndOfCombat'}
        if cls == 'FlipSourceEffect' and len(args) == 1:
            tok_expr = args[0].strip()
            tok = None
            if tok_expr in self.vars and isinstance(self.vars[tok_expr], dict) and 'types' in self.vars[tok_expr]:
                tok = self.vars[tok_expr]
            elif (tm := re.fullmatch(r'new (\w+)\(\)', tok_expr)):
                tcls = tm.group(1)
                if getattr(self, 'source', None) and re.search(r'\bclass\s+' + re.escape(tcls) + r'\s+extends\s+TokenImpl\b', self.source):
                    raise Unsupported('effect FlipSourceEffect ' + tcls)
                tok = token(tcls)
            elif tok_expr in getattr(self, 'sources', {}):
                tok = self.creature_token(self.sources[tok_expr])
            elif tok_expr.startswith('new CreatureToken(') or re.fullmatch(r'\w+', tok_expr):
                tok = self.creature_token(tok_expr)
            if tok is not None:
                return {'class': 'FlipSourceEffect', 'token': tok}
        if cls == 'BecomesCreatureAttachedWithActivatedAbilityOrSpellEffect' and len(args) == 3:
            return {'class': cls, 'token': self.creature_token(args[0]),
                    'duration': self.value('duration', args[2].strip())}
        if cls == 'CreateTokenAttachSourceEffect' and len(args) in (1, 2, 3):
            return {'class': 'CreateTokenEffect', 'token': self.value('token', args[0].strip()), 'amount': 1,
                    'attach_source': len(args) == 3 and args[2].strip() == 'true'}
        if cls == 'CreateTokenEffect' and len(args) == 4 and [a.strip() for a in args[2:]] == ['false', 'true']:
            return {'class': cls, 'token': self.value('token', args[0].strip()),
                    'amount': self.value('amount', args[1].strip()), 'attacking': True}
        # created tapped
        if cls == 'CreateTokenEffect' and len(args) == 4 and [a.strip() for a in args[2:]] == ['true', 'false']:
            return {'class': cls, 'token': self.value('token', args[0].strip()),
                    'amount': self.value('amount', args[1].strip()), 'tapped': True}
        if cls == 'EntersBattlefieldWithXCountersEffect' and len(args) == 1:
            return {'class': 'AddCountersSourceEffect', 'counter': self.value('counter', args[0].strip()),
                    'amount': {'v': 'x'}}
        if cls == 'DoIfAnyNumberCostPaid' and len(args) == 2 and args[0].strip() == 'new IntrepidAdversaryEffect()':
            return {'class': cls, 'cost': [self.cost(args[1].strip())],
                    'effects': [{'class': 'AddCountersSourceEffect', 'counter': {'name': 'valor', 'amount': 1},
                                 'amount': {'v': 'x'}}],
                    'reflexive': 'Put that many valor counters on {this}.'}
        # Tainted Adversary: pay any number of times; when you do, that many +1/+1 counters and twice that many Zombies
        if cls == 'DoIfAnyNumberCostPaid' and len(args) == 2 and args[0].strip() == 'new TaintedAdversaryEffect()':
            tokens = self.effect('new CreateTokenEffect(new ZombieDecayedToken())')
            tokens['amount'] = {'v': 'times', 'of': {'v': 'x'}, 'n': 2}
            return {'class': cls, 'cost': [self.cost(args[1].strip())],
                    'effects': [{'class': 'AddCountersSourceEffect', 'counter': {'name': '+1/+1', 'amount': 1},
                                 'amount': {'v': 'x'}}, tokens],
                    'reflexive': 'Put that many +1/+1 counters on {this}, '
                                 'then create twice that many 2/2 black Zombie creature tokens with decayed.'}
        # a cost reduction that applies while a condition holds
        if cls == 'ConditionalCostModificationEffect' and len(args) == 3:
            e = self.effect(args[0].strip())
            # a static handler's cost change (Nahiri, Storm of Stone's equip discount): visited only while the
            # condition holds, as a `ConditionalContinuousEffect` around a handler is
            if e.get('class') == 'CardStatic':
                return {'class': 'ConditionalContinuousEffect', 'effect': e,
                        'condition': self.value('condition', args[1].strip())}
            # (Paladin Class: "spells your opponents cast during your turn cost {1} more")
            if e.get('class') not in ('SpellsCostReductionControllerEffect', 'SpellsCostIncreasingAllEffect'):
                raise Unsupported('conditional cost modification ' + e.get('class', ''))
            e['condition'] = self.value('condition', args[1].strip())
            return e
        if cls == 'SpellsCostReductionControllerEffect' and len(args) == 2 and re.fullmatch(r'\d+', args[1].strip()):
            return {'class': cls, 'filter': self.filter(args[0].strip()), 'amount': int(args[1])}
        if cls == 'SpellsCostReductionControllerEffect' and len(args) == 3 \
                and re.fullmatch(r'\d+', args[1].strip()) and args[2].strip() in ('true', 'false'):
            return {'class': cls, 'filter': self.filter(args[0].strip()), 'amount': int(args[1]),
                    'up_to': args[2].strip() == 'true'}
        if cls == 'SpellsCostReductionControllerEffect' and len(args) == 2 \
                and args[1].strip() == 'SourcePermanentPowerValue.NOT_NEGATIVE':
            return {'class': cls, 'filter': self.filter(args[0].strip()), 'amount': 0,
                    'dynamic': {'v': 'source_power'}}
        # "Minotaur spells you cast cost {B}{R} less" (`ManaCosts`: Ragemonger)
        if cls == 'SpellsCostReductionControllerEffect' and len(args) == 2 \
                and (m := re.fullmatch(r'new ManaCostsImpl(?:<>)?\("((?:\{[WUBRGC0-9]\})+)"\)', args[1].strip())):
            return {'class': cls, 'filter': self.filter(args[0].strip()), 'amount': 0, 'mana': m.group(1)}
        if cls == 'SpellsCostIncreasingAllEffect' and len(args) == 3 \
                and (m := re.fullmatch(r'new ManaCostsImpl(?:<>)?\("((?:\{[WUBRGC0-9]\})+)"\)', args[0].strip())):
            return {'class': cls, 'amount': 0, 'mana': m.group(1),
                    'filter': self.filter(args[1].strip()), 'who': self.value('target_controller', args[2].strip())}
        if cls == 'ExileSpellWithTimeCountersEffect' and len(args) in (1, 2) and re.fullmatch(r'\d+', args[0].strip()):
            return {'class': cls, 'gains_suspend': len(args) == 2 and args[1].strip() == 'true'}
        if cls == 'ProtectionChosenColorAttachedEffect' and len(args) == 1 and args[0].strip() in ('true', 'false'):
            eff = {'class': cls, 'not_remove_itself': args[0].strip() == 'true'}
            if '.setNotRemoveControlled(true)' in expr:
                eff['not_remove_controlled'] = True
            return eff
        if cls == 'BecomesSubtypeAllEffect' and len(args) == 4 \
                and args[0].strip() == 'Duration.WhileOnBattlefield' \
                and args[3].strip() == 'false' \
                and (sm := re.fullmatch(r'Arrays\.asList\((SubType\.\w+(?:,SubType\.\w+)*)\)', canonical(args[1]))):
            sts = []
            for raw in sm.group(1).split(','):
                key = raw.strip().split('.')[-1]
                if key not in self.subtypes:
                    raise Unsupported('subtype ' + raw)
                sts.append(self.subtypes[key])
            return {'class': cls, 'subtypes': sts, 'filter': self.filter(args[2])}
        if cls == 'SpellsCostReductionControllerEffect' and len(args) == 2 and args[1].strip() == 'ControllerSpeedCount.instance':
            return {'class': cls, 'filter': self.filter(args[0].strip()), 'amount': 0, 'dynamic': {'v': 'speed'}}
        # "it gains your choice of …": the choice is each ability's rule text
        # (a target description and whether the text has the duration: text only, Argivian Avenger)
        if cls == 'GainsChoiceOfAbilitiesEffect' and len(args) >= 5 and args[0].strip() == 'GainsChoiceOfAbilitiesEffect.TargetType.Source' \
                and re.fullmatch(r'"[^"]*"', args[1].strip()) and args[2].strip() in ('true', 'false'):
            args = args[:1] + args[3:]
        if cls == 'GainsChoiceOfAbilitiesEffect' and len(args) >= 3 and args[0].strip() == 'GainsChoiceOfAbilitiesEffect.TargetType.Source':
            abilities = [self.ability(a.strip()) for a in args[1:]]
            names = []
            for a in args[1:]:
                n = re.fullmatch(r'(\w+)Ability\.getInstance\(\)', a.strip())
                # (menace without its reminder: its rule is "menace", Wingnut)
                n = n or re.fullmatch(r'new (Menace)Ability\(false\)', a.strip())
                if not n:
                    raise Unsupported('choice of ' + a)
                names.append(re.sub(r'(?<!^)([A-Z])', r' \1', n.group(1)).lower())
            return {'class': cls, 'abilities': abilities, 'names': names}
        if cls == 'ChooseCreatureEffect' and not args:
            return {'class': cls, 'filter': [{'p': 'type', 't': 'CREATURE'}, {'p': 'controller', 'who': 'you'},
                                             {'p': 'another'}]}
        if cls == 'RegenerateSourceEffect' and len(args) <= 1:
            return {'class': cls}
        # "enchanted creature assigns combat damage equal to its toughness rather than its power" (Gauntlets of Light)
        if cls == 'CombatDamageByToughnessAttachedEffect' and len(args) == 2 and args[0].strip() == 'null':
            return {'class': cls}
        # "until end of turn, target creature assigns combat damage equal to its toughness rather than its power"
        # (Walking Bulwark): the target is given the static until end of turn, as the engine's grants keep one
        if cls == 'CombatDamageByToughnessTargetEffect' and len(args) == 1 and args[0].strip() == 'Duration.EndOfTurn':
            ability = {'class': 'SimpleStaticAbility', 'effects': [
                {'class': 'CombatDamageByToughnessSourceEffect', 'duration': 'WhileOnBattlefield'}]}
            return {'class': 'GainAbilityTargetEffect', 'ability': ability, 'duration': 'EndOfTurn'}
        # "as long as enchanted creature has vigilance, it assigns …" (a static's, under its condition)
        if cls == 'CombatDamageByToughnessAttachedEffect' and len(args) == 2 and args[0].strip() != 'null':
            return {'class': 'ConditionalContinuousEffect', 'effect': {'class': cls},
                    'condition': self.condition(args[0].strip())}
        if cls == 'CounterUnlessPaysEffect' and len(args) == 1 and not args[0].strip().startswith('new '):
            return {'class': cls, 'generic': self.value('amount', args[0].strip())}
        # "… {X}. If that spell is countered this way, exile it instead" (Syncopate)
        if cls == 'CounterUnlessPaysEffect' and len(args) == 2 and not args[0].strip().startswith('new ') \
                and args[1].strip() == 'true':
            return {'class': cls, 'generic': self.value('amount', args[0].strip()), 'exile': True}
        # a `DynamicValue` constructed in place (`new CardsInControllerGraveyardCount()`): {1} for each
        if cls == 'CounterUnlessPaysEffect' and len(args) == 1 \
                and re.fullmatch(r'new \w+(?:Count|Value)\(.*\)', args[0].strip(), re.S):
            return {'class': cls, 'generic': self.value('amount', args[0].strip())}
        # a characteristic-defining power and toughness of any count (Pack Rat, Territorial Kavu)
        if cls == 'SetBasePowerToughnessSourceEffect' and len(args) == 1 and args[0].strip() not in COUNTS:
            return {'class': 'SetBasePowerToughnessAmountSourceEffect', 'amount': self.amount(args[0])}
        if cls == 'CounterTargetWithReplacementEffect' and args == ['PutCards.EXILED']:
            return {'class': 'CounterTargetExileEffect'}
        if cls == 'LoseAllAbilitiesTargetEffect' and args == ['Duration.EndOfTurn']:
            return {'class': cls}
        if cls in ('DontUntapInControllersUntapStepSourceEffect', 'UntapSourceEffect', 'RegenerateTargetEffect') and not args:
            return {'class': cls}
        # (messageToUser, messageToLog): only what's told
        if cls == 'DontUntapInControllersUntapStepSourceEffect' and len(args) == 2 \
                and all(a.strip() in ('true', 'false') for a in args):
            return {'class': cls}
        if cls == 'CantGainLifeAllEffect' and args == ['Duration.EndOfTurn']:
            return {'class': 'CantGainLifeThisTurnEffect'}
        if cls == 'SetBasePowerSourceEffect' and len(args) == 1:
            return {'class': cls, 'amount': self.amount(args[0])}
        # `DontCauseTriggerEffect(filterEntering, orDying, filterTriggering)`: permanents of the first filter entering
        # (or dying) don't cause abilities (of permanents of the second filter, unless it's null) to trigger
        if cls == 'DontCauseTriggerEffect' and len(args) == 3 and args[1].strip() in ('true', 'false'):
            out = {'class': cls, 'entering': self.filter(args[0])}
            if args[1].strip() == 'true':
                out['or_dying'] = True
            if args[2].strip() != 'null':
                out['triggering'] = self.filter(args[2])
            return out
        # created tapped and attacking
        if cls == 'CreateTokenEffect' and len(args) == 4 and [a.strip() for a in args[2:]] == ['true', 'true']:
            return {'class': cls, 'token': self.value('token', args[0].strip()),
                    'amount': self.value('amount', args[1].strip()), 'tapped_and_attacking': True}
        # `BecomesCreatureTargetEffect(token, loseAllAbilities, stillALand, duration[, loseName])` as Java's
        # `applyTypes` reads it: "it's still a land" keeps every prior type, "loses all abilities" (Turn to Frog);
        # `Duration.Custom` lasts until it leaves the battlefield (Roaring Earth's lands), as `Duration.EndOfGame` does
        # on a fixed target (Noyan Dar's land)
        if cls == 'BecomesCreatureTargetEffect' and len(args) in (4, 5) \
                and ([a.strip() for a in args[1:3]] != ['false', 'false'] or (len(args) == 5 and args[4].strip() != 'false')):
            lose, still = args[1].strip(), args[2].strip()
            durations = {'Duration.EndOfTurn': 'EndOfTurn', 'Duration.Custom': 'WhileOnBattlefield',
                         'Duration.WhileOnBattlefield': 'WhileOnBattlefield', 'Duration.EndOfGame': 'WhileOnBattlefield'}
            # "until your next turn, it becomes a 5/5 Elemental creature with haste. It's still a land." (Nissa, Vital
            # Force; Wrenn and Realmbreaker)
            if lose == 'false' and still == 'true' and len(args) == 4:
                durations['Duration.UntilYourNextTurn'] = 'UntilYourNextTurn'
            if lose not in ('true', 'false') or still not in ('true', 'false') or args[3].strip() not in durations \
                    or (len(args) == 5 and args[4].strip() not in ('true', 'false')):
                raise Unsupported('becomes creature target ' + ','.join(a.strip() for a in args[1:]))
            tok = args[0].strip()
            if tok in getattr(self, 'sources', {}) and tok not in self.vars and 'CreatureToken(' in self.sources[tok]:
                tok = self.sources[tok]
            made = self.creature_token(tok) if 'CreatureToken(' in tok else self.value('token', tok)
            if any(t not in ('CREATURE', 'ARTIFACT') for t in made['types']):
                raise Unsupported('becomes creature target of types ' + ','.join(made['types']))
            out = {'class': cls, 'token': made, 'duration': durations[args[3].strip()]}
            if lose == 'true':
                out['lose_abilities'] = True
            if still == 'true':
                out['still_land'] = True
            if len(args) == 5 and args[4].strip() == 'true':
                n = re.search(r'\.withName\("((?:[^"\\]|\\.)*)"\)', tok)
                if not n:
                    raise Unsupported('becomes creature target named without a name')
                out['named'] = json.loads('"' + n.group(1) + '"')
            return out
        if cls == 'BecomesCreatureAllEffect' and len(args) in (5, 7):
            durations = {'Duration.EndOfTurn': 'EndOfTurn', 'Duration.WhileOnBattlefield': 'WhileOnBattlefield'}
            dur_raw = args[3].strip()
            if dur_raw not in durations or args[4].strip() not in ('true', 'false'):
                raise Unsupported('becomes creature all ' + dur_raw)
            if len(args) == 7 and (args[5].strip() not in ('true', 'false') or args[6].strip() not in ('true', 'false')):
                raise Unsupported('becomes creature all flags')
            tok = args[0].strip()
            if tok in getattr(self, 'sources', {}) and tok not in self.vars and 'CreatureToken(' in self.sources[tok]:
                tok = self.sources[tok]
            made = self.creature_token(tok) if 'CreatureToken(' in tok else self.value('token', tok)
            out = {
                'class': cls,
                'token': made,
                'filter': self.filter(args[2].strip()),
                'duration': durations[dur_raw],
                'lose_color': args[4].strip() == 'true',
                'keep_prior': args[1].strip() != 'null',
            }
            if len(args) == 7:
                out['lose_name'] = args[5].strip() == 'true'
                out['lose_types'] = args[6].strip() == 'true'
            return out
        # `CopyPermanentEffect([filter][, applier])`: entering as a copy (Clone), with what a simple applier adds
        if cls == 'CopyPermanentEffect' and len(args) <= 2:
            filt = [{'p': 'type', 't': 'CREATURE'}]
            applier = None
            rest = [a.strip() for a in args]
            if rest and not re.fullmatch(r'new \w*Applier\(.*\)', rest[0], re.S):
                filt = self.filter(rest.pop(0))
            if rest:
                applier = rest.pop(0)
            out = {'class': cls, 'filter': filt}
            if applier and applier != 'new EmptyCopyApplier()':
                out.update(self.copy_applier(applier))
            return out
        # `CopyPermanentEffect(applier)`: a creature, with what the applier changes
        if cls == 'CopyPermanentEffect' and len(args) == 1 and re.fullmatch(r'new \w*Applier\(.*\)', args[0].strip(), re.S):
            out = {'class': cls, 'filter': [{'p': 'type', 't': 'CREATURE'}]}
            out.update(self.copy_applier(args[0]))
            return out
        # an Aura's "enchanted creature loses all abilities and is a blue Frog …" (`LoseType`, Frogify)
        if cls == 'BecomesCreatureAttachedEffect' and len(args) in (4, 5) and args[2].strip() == 'Duration.WhileOnBattlefield':
            m = re.fullmatch(r'BecomesCreatureAttachedEffect\.LoseType\.(ALL|ALL_BUT_COLOR|ABILITIES|ABILITIES_SUBTYPE|COLOR|SUBTYPE|NONE)',
                             args[3].strip())
            if not m or (len(args) == 5 and not args[4].strip().startswith('Outcome.')):
                raise Unsupported('becomes creature attached ' + args[3].strip())
            out = {'class': cls, 'token': self.creature_token(args[0])}
            if m.group(1) != 'NONE':
                out['lose'] = m.group(1)
            return out
        # it becomes the token's kind of creature in place of what it was (types and subtypes), keeping its abilities
        if cls == 'BecomesCreatureTargetEffect' and len(args) == 4 and [a.strip() for a in args[1:3]] == ['false', 'false']:
            return {'class': cls, 'token': self.creature_token(args[0]), 'duration': self.value('duration', args[3].strip())}
        if cls == 'BecomesCreatureSourceEffect' and len(args) == 3:
            retain = args[1].strip()
            if retain not in ('CardType.LAND', 'CardType.ARTIFACT', 'CardType.ENCHANTMENT', 'CardType.PLANESWALKER', 'CardType.CREATURE', 'null'):
                raise Unsupported('becomes creature retaining ' + retain)
            # `Duration.Custom`: the source as it was (`affectedObjectList`) until it leaves, as a resolved
            # "while on the battlefield"
            duration = 'WhileOnBattlefield' if args[2].strip() == 'Duration.Custom' else (
                'EndOfCombat' if args[2].strip() == 'Duration.EndOfCombat' else self.value('duration', args[2].strip()))
            if duration not in ('EndOfTurn', 'EndOfCombat', 'WhileOnBattlefield'):
                raise Unsupported('becomes creature ' + args[2])
            return {'class': cls, 'token': self.creature_token(args[0]), 'retain': retain != 'null',
                    'duration': duration}
        if cls == 'ExploreSourceEffect' and (not args or len(args) in (2, 3)):
            return {'class': cls, 'amount': self.value('amount', args[0]) if len(args) == 3 else 1}
        if cls == 'DiscardEachPlayerEffect' and len(args) <= 1:
            who = self.value('target_controller', args[0]) if args else 'any'
            return {'class': cls, 'amount': 1, 'who': who}
        if cls == 'DiscardEachPlayerEffect' and len(args) == 2 and args[1].strip() == 'false':
            return {'class': cls, 'amount': self.value('amount', args[0]), 'who': 'any'}
        if cls == 'ExileGraveyardAllTargetPlayerEffect' and args in ([], ['false']):
            return {'class': cls}
        # `new SacrificeAllEffect(filter)`: each player sacrifices one
        if cls == 'SacrificeAllEffect' and len(args) == 1:
            return {'class': cls, 'amount': 1, 'filter': self.filter(args[0])}
        # `new DamagePlayersEffect(Outcome.Damage, StaticValue.get(2), TargetController.OPPONENT)`
        if cls == 'DamagePlayersEffect' and len(args) == 3 and args[0].strip().startswith('Outcome.'):
            n = re.fullmatch(r'StaticValue\.get\((\d+)\)', args[1].strip())
            if n:
                return {'class': cls, 'amount': int(n.group(1)), 'controller': self.value('target_controller', args[2].strip())}
            # a `DynamicValue` amount (Meria's Outrider's domain count)
            return {'class': cls, 'amount': self.amount(args[1]), 'controller': self.value('target_controller', args[2].strip())}
        # a card's own delayed triggered ability with an event trigger (a trigger handler for its class): it waits for
        # its event, pointing where this ability points
        if cls == 'CreateDelayedTriggeredAbilityEffect' \
                and (len(args) == 1 or len(args) == 2 and args[1].strip() == 'false') \
                and (m := re.fullmatch(r'new (\w+)\((.*)\)', canonical(args[0].strip()), re.S)) \
                and (dc := delayed_class(getattr(self, 'source', None), m.group(1))) is not None \
                and card_handlers.find(getattr(self, 'source', None), m.group(1), 'trigger', True):
            a = card_handlers.trigger(self, m.group(1), split_args(m.group(2)) if m.group(2).strip() else [])
            if dc['duration'] not in ('Duration.EndOfTurn', 'Duration.EndOfGame', 'Duration.UntilEndOfYourNextTurn') \
                    or dc['optional'] != a.get('optional', False):
                raise Unsupported('delayed ability %s: %s' % (m.group(1), dc['duration']))
            if dc['rule'] is not None:
                a['rule'] = dc['rule']
            elif dc['phrase'] is not None and ', ' in a.get('rule', ''):
                a['rule'] = dc['phrase'] + a['rule'].split(', ', 1)[1]
            elif dc['phrase'] is not None and 'rule' not in a:
                # a base with no text of its own: the creating ability's text from the phrase on (Thunder of
                # Unity's chapter "Whenever a creature you control enters this turn, …"), set with the granted texts
                a['delayed_phrase'] = dc['phrase']
            out = {'class': 'CreateDelayedTriggerEffect', 'ability': a}
            if dc['duration'] == 'Duration.EndOfTurn':
                out['end_of_turn'] = True
            elif dc['duration'] == 'Duration.UntilEndOfYourNextTurn':
                out['until_end_of_next_turn'] = True
            if dc['once']:
                out['once'] = True
            # `copyTargets` false: it points at nothing until its trigger sets a pointer
            if len(args) == 2:
                out['no_copy_targets'] = True
            return out
        # `WhenYouAttackDelayedTriggeredAbility(effect)`: "Whenever you attack this turn, <effect>" (Dalkovan Encampment)
        if cls == 'CreateDelayedTriggeredAbilityEffect' and len(args) == 1 \
                and (m := re.fullmatch(r'new WhenYouAttackDelayedTriggeredAbility\((.*)\)', canonical(args[0].strip()), re.S)) \
                and balanced('x(' + m.group(1) + ')'):
            inner_args = split_args(m.group(1))
            if len(inner_args) == 1:
                eff = self.effect(inner_args[0])
                text = None
                if (c := re.fullmatch(r'new (\w+)\(\)', inner_args[0].strip())):
                    text = class_static_text(getattr(self, 'source', None), c.group(1))
                elif inner_args[0].strip() == 'new DamageTargetEffect(new AttackingCreatureCount())':
                    text = '{this} deals X damage to target creature an opponent controls for each attacking creature'
                rule = ('Whenever you attack this turn, ' + text + '.') if text else 'Whenever you attack this turn.'
                return {'class': 'CreateDelayedTriggerEffect', 'end_of_turn': True, 'ability': {
                    'class': 'TriggeredAbility',
                    'on': {'e': 'attacks_with', 'min': 1, 'filter': [CREATURE]},
                    'effects': [eff],
                    'optional': False,
                    'rule': rule,
                }}
        # "at the beginning of the next end step, …": its effects then
        no_copy_targets = False
        if cls == 'CreateDelayedTriggeredAbilityEffect' and len(args) == 2 and args[1].strip() == 'false':
            args = args[:1]
            no_copy_targets = True
        # (ability, true): the one-argument default, its targets copied; a third argument is only the spell text's
        # prefix ("Choose target creature. "): "when that creature dies" and "at end of combat, return that creature"
        # (Scrappy Bruiser, whose effect points at the copied target)
        copy_targets = False
        if cls == 'CreateDelayedTriggeredAbilityEffect' and len(args) in (2, 3) and args[1].strip() == 'true' \
                and (len(args) == 2 or re.fullmatch(r'"[^"]*"', args[2].strip())) \
                and (re.match(r'new (WhenTargetDiesDelayedTriggeredAbility|AtTheEndOfCombatDelayedTriggeredAbility|AtTheBeginOfNextEndStepDelayedTriggeredAbility|AtTheBeginOfNextUpkeepDelayedTriggeredAbility)\(',
                              args[0].strip())
                     or (args[0].strip() in self.vars and self.vars[args[0].strip()].get('class') in (
                         'EndOfCombatDelayed', 'NextEndStepDelayed', 'NextUpkeepDelayed'))):
            args = args[:1]
            copy_targets = True
        if cls == 'CreateDelayedTriggeredAbilityEffect' and len(args) == 1:
            if args[0].strip() == 'new CopyNextSpellDelayedTriggeredAbility()':
                return {'class': 'CreateCopyNextSpellDelayedEffect'}
            # Sea Gate Stormcaller's: the next instant or sorcery spell with mana value 2 or less this turn, copied
            # once, or twice (kicked)
            m = re.fullmatch(r'new SeaGateStormcallerDelayedTriggeredAbility\((true|false)\)', args[0].strip())
            if m and getattr(self, 'source', None) and 'class SeaGateStormcallerDelayedTriggeredAbility' in self.source:
                twice = m.group(1) == 'true'
                return {'class': 'CreateCopyNextSpellDelayedEffect',
                        'filter': [{'p': 'or', 'xs': [{'p': 'type', 't': 'INSTANT'}, {'p': 'type', 't': 'SORCERY'}]},
                                   {'p': 'mv', 'cmp': 'OR_LESS', 'n': 2}],
                        'copies': 2 if twice else 1,
                        'rule': 'When you cast your next instant or sorcery spell this turn with mana value 2 or less, '
                                'copy that spell%s. You may choose new targets for the cop%s.'
                                % (' twice' if twice else '', 'ies' if twice else 'y')}
            # `CastNextSpellDelayedTriggeredAbility(CopyTargetStackObjectEffect(false, true, true, n, null), filter,
            # true)`: the next spell of the filter this turn, copied n times with new targets (Complete the Circuit)
            m = re.fullmatch(r'new CastNextSpellDelayedTriggeredAbility\(new CopyTargetStackObjectEffect\(false,true,true,(\d),null\),'
                             r'(StaticFilters\.\w+),true\)', canonical(args[0].strip()))
            if m:
                n, f = int(m.group(1)), self.filter(m.group(2))
                times = {1: '', 2: ' twice'}.get(n)
                if times is None:
                    raise Unsupported('CastNextSpellDelayedTriggeredAbility copying %d times' % n)
                return {'class': 'CreateCopyNextSpellDelayedEffect', 'filter': f, 'copies': n,
                        'rule': 'When you next cast %s this turn, copy that spell%s. You may choose new targets for the '
                                'cop%s.' % (self.filter_message(m.group(2)), times, 'ies' if n > 1 else 'y')}
            # `CopyNextSpellDelayedTriggeredAbility(filter)`: the next spell of the filter this turn
            m = re.fullmatch(r'new CopyNextSpellDelayedTriggeredAbility\(([^,()]+|StaticFilters\.\w+)\)', canonical(args[0].strip()))
            if m:
                f = m.group(1).strip()
                return {'class': 'CreateCopyNextSpellDelayedEffect', 'filter': self.filter(f),
                        'rule': 'When you next cast %s this turn, copy that spell. You may choose new targets for the '
                                'copy.' % self.filter_message(f)}
            # "sacrifice it at end of combat" (Mardu Blazebringer): decayed's delayed sacrifice, "At end of combat,
            # sacrifice {this}."
            if canonical(args[0].strip()) == 'new AtTheEndOfCombatDelayedTriggeredAbility(new SacrificeSourceEffect())':
                return {'class': 'SacrificeSourceAtEndOfCombatEffect'}
            # any other "at end of combat, …" (Runaway Carriage, Conqueror's Galleon, Fortune, Abomination): its text is the
            # trigger phrase ("At end of combat, " unless set) and the effect's text, as `TriggeredAbilityImpl.getRule`
            m = re.fullmatch(r'new AtTheEndOfCombatDelayedTriggeredAbility\((.*)\)\.setTriggerPhrase\("([^"]*)"\)',
                             canonical(args[0].strip()), re.S) \
                or (copy_targets and re.fullmatch(r'new AtTheEndOfCombatDelayedTriggeredAbility\((.*)\)\.setTriggerPhrase\(null\)()',
                                                  canonical(args[0].strip()), re.S)) \
                or re.fullmatch(r'new AtTheEndOfCombatDelayedTriggeredAbility\((.*)\)()', canonical(args[0].strip()), re.S)
            if m and balanced('x(' + m.group(1) + ')') and len(args) in (1, 2):
                inner = m.group(1)
                text = None
                std_texts = {
                    'new DestroyTargetEffect()': 'destroy that creature',
                    'new DestroyTargetEffect(true)': 'destroy that creature. It can\'t be regenerated',
                    'new DestroyTargetEffect("destroy that creature at end of combat")': 'destroy that creature at end of combat',
                    'new DestroySourceEffect()': 'destroy {this}',
                    'new SacrificeSourceEffect()': 'sacrifice {this}',
                    'new ReturnToHandTargetEffect()': 'return that creature to its owner\'s hand',
                    'new ReturnToHandSourceEffect(true)': 'return {this} to its owner\'s hand',
                    'new ExileTargetEffect()': 'exile it',
                    'new SacrificeTargetEffect()': 'sacrifice it',
                    'new PhaseOutTargetEffect()': 'it phases out',
                    'new AddCountersSourceEffect(CounterType.P1P1.createInstance())': 'put a +1/+1 counter on {this}',
                    'new AddCountersSourceEffect(CounterType.M1M1.createInstance())': 'put a -1/-1 counter on {this}',
                }
                t = re.fullmatch(r'(new \w+\(.*\))\.setText\("([^"]*)"\)', inner, re.S)
                if t and balanced(t.group(1)):
                    text = t.group(2)
                elif canonical(inner) in std_texts:
                    text = std_texts[canonical(inner)]
                elif (dm := re.fullmatch(r'new DamageTargetEffect\((\d+)\)(?:\.withTargetDescription\("([^"]*)"\))?', canonical(inner))):
                    text = '{this} deals %s damage to %s' % (dm.group(1), dm.group(2) or 'it')
                    inner = 'new DamageTargetEffect(%s)' % dm.group(1)
                elif (c := re.fullmatch(r'new PutOnLibrarySourceEffect\((?:true|false),"([^"]*)"\)', canonical(inner))):
                    text = c.group(1)
                elif (c := re.fullmatch(r'new (\w+)\(\)', inner)):
                    text = class_static_text(getattr(self, 'source', None), c.group(1))
                elif (c := re.fullmatch(r'new ExileAndReturnSourceEffect\(PutCards\.(BATTLEFIELD|BATTLEFIELD_TRANSFORMED),'
                                        r'Pronoun\.IT,(true|false)\)', inner)):
                    text = 'exile {this}, then return it to the battlefield%s under %s control' % (
                        ' transformed' if c.group(1) == 'BATTLEFIELD_TRANSFORMED' else '',
                        'your' if c.group(2) == 'true' else "its owner's")
                if text is None:
                    raise Unsupported('delayed ability ' + args[0])
                phrase = m.group(2) if m.group(0).endswith('.setTriggerPhrase("%s")' % m.group(2)) \
                    or m.group(0).endswith('.setTriggerPhrase(null)') else 'At end of combat, '
                out = {'class': 'CreateEndOfCombatDelayedEffect', 'effects': [self.effect(inner)],
                       'rule': phrase + text + '.'}
                if copy_targets or (len(args) == 2 and args[1].strip() == 'true') \
                        or (not no_copy_targets and canonical(inner) in (
                            'new DestroyTargetEffect()', 'new DestroyTargetEffect(true)',
                            'new ReturnToHandTargetEffect()', 'new ExileTargetEffect()',
                            'new SacrificeTargetEffect()')):
                    out['copy_targets'] = True
                return out
            if args[0].strip() == 'new AddCounterNextSpellDelayedTriggeredAbility()':
                return {'class': 'CreateNextCreatureSpellDelayedEffect', 'amount': 1,
                        'rule': 'When you next cast a creature spell this turn, that creature enters with an '
                                'additional +1/+1 counter on it.'}
            d = self.vars.get(args[0].strip()) or self.ability(args[0])
            if d.get('class') == 'UntilYourNextTurnDelayed':
                return {'class': 'CreateDelayedTriggerEffect', 'ability': d['ability'],
                        'until_your_next_turn': True, 'once': False}
            if d.get('class') == 'WhenTargetDiesDelayed':
                # its own trigger phrase (`.setTriggerPhrase("When it dies this turn, ")`: Turn Inside Out): the
                # sentence of the spell's rule that starts with it
                tp = re.fullmatch(r'new WhenTargetDiesDelayedTriggeredAbility\(.*\)\.setTriggerPhrase\("([^"]+)"\)',
                                  canonical(args[0].strip()), re.S)
                rule = d['rule']
                if tp and rule == RULE_FROM + 'When that creature dies this turn, >':
                    rule = RULE_FROM + tp.group(1) + '>'
                out = {'class': 'CreateWhenTargetDiesDelayedEffect', 'effects': d['effects'], 'rule': rule,
                       'to_player': d['to_player']}
                if d.get('only_controlled'):
                    out['only_controlled'] = True
                if d.get('to_card'):
                    out['to_card'] = True
                if d.get('to_permanent'):
                    out['to_permanent'] = True
                return out
            if d.get('class') == 'EndOfCombatDelayed':
                rule_s = d['rule']
                if not rule_s.endswith('.'):
                    rule_s += '.'
                out = {'class': 'CreateEndOfCombatDelayedEffect', 'effects': d['effects'], 'rule': rule_s}
                if copy_targets or d.get('copy_targets'):
                    out['copy_targets'] = True
                return out
            if d.get('class') == 'NextUpkeepDelayed':
                if d.get('has_targets'):
                    return {'class': 'CreateNextUpkeepDelayedWithTargetsEffect', 'effects': d['effects'], 'rule': d['rule']}
                return {'class': 'CreateNextUpkeepDelayedEffect', 'effects': d['effects'], 'rule': d['rule']}
            if d.get('class') == 'YourNextUpkeepDelayed':
                return {'class': 'CreateYourNextUpkeepDelayedEffect', 'effects': d['effects'], 'rule': d['rule']}
            if d.get('class') == 'NextMainDelayed':
                return {'class': 'CreateNextMainPhaseDelayedEffect', 'effects': d['effects'], 'rule': d['rule'],
                        'phase': d['phase']}
            if d.get('class') != 'NextEndStepDelayed':
                raise Unsupported('delayed ability ' + args[0])
            out = {'class': 'CreateNextEndStepDelayedEffect', 'effects': d['effects'], 'rule': d['rule']}
            if d.get('you'):
                out['your_next_end_step'] = True
            # the delayed trigger points at the creating ability's targets when copying targets for a target-reading
            # effect (`CreateDelayedTriggeredAbilityEffect` copies its target pointer: In Thrall to the Pit)
            if not no_copy_targets and (any(
                e.get('class', '').endswith('TargetEffect') or e.get('class') in ('EachTargetEffect', 'TargetPointerEffect')
                for e in d['effects']
            ) or (copy_targets and any(
                e.get('handler') == 'EndlessWhispers.ReturnSourceToBattlefieldEffect' for e in d['effects']
            ))):
                out['fixed_targets'] = True
            return out
        if cls == 'UntapLandsEffect' and len(args) == 1 and re.fullmatch(r'\d+', args[0].strip()):
            return {'class': cls, 'amount': int(args[0])}
        # "untap up to three lands you control"
        if cls == 'UntapLandsEffect' and len(args) == 3 and re.fullmatch(r'\d+', args[0].strip()) \
                and args[1].strip() == 'true' and args[2].strip() == 'true':
            return {'class': cls, 'amount': int(args[0]), 'only_controlled': True}
        if cls == 'PutIntoLibraryNFromTopTargetEffect' and len(args) == 1 and re.fullmatch(r'\d+', args[0].strip()):
            return {'class': cls, 'n': int(args[0])}
        if cls in ('GetEmblemEffect', 'GetEmblemTargetPlayerEffect') and len(args) == 1:
            n = re.fullmatch(r'new (\w+Emblem)\(\)', args[0].strip())
            if not n:
                raise Unsupported('emblem ' + args[0])
            return {'class': cls, 'emblem': emblem(n.group(1))}
        if cls == 'SacrificeOpponentsEffect' and len(args) in (1, 2):
            return {'class': cls, 'filter': self.filter(args[-1]),
                    'amount': self.value('amount', args[0]) if len(args) == 2 else 1}
        if cls == 'DiscardCardYouChooseTargetEffect' and not args:
            return {'class': cls, 'filter': []}
        # (number of cards to reveal): they reveal that many of their choice, you choose one (Acquisitions Expert)
        if cls == 'DiscardCardYouChooseTargetEffect' and len(args) == 1:
            a0 = args[0].strip()
            if re.fullmatch(r'\d+|\w+(?:Count|Value)\.instance', a0) or a0 in self.values \
                    or re.match(r'new \w+(?:Count|Value)\(', canonical(a0)):
                return {'class': cls, 'filter': [], 'reveal': self.amount(a0)}
        if cls == 'DrawDiscardControllerEffect' and len(args) <= 1:
            args = ['1', '1'] + args
        # "discard any number of cards, then draw that many (plus N)"
        if cls == 'DiscardAndDrawThatManyEffect' and len(args) in (1, 2) and args[0].strip() == 'Integer.MAX_VALUE' \
                and all(re.fullmatch(r'\d+', a.strip()) for a in args[1:]):
            out = {'class': cls, 'amount': 2 ** 31 - 1}
            if len(args) == 2 and int(args[1]) != 0:
                out['plus'] = int(args[1])
            return out
        if cls == 'RedirectDamageFromSourceToTargetEffect' and len(args) == 3 \
                and args[0].strip() == 'Duration.EndOfTurn' \
                and args[2].strip() in (
                    'UsageType.ONE_USAGE_RESETS_AFTER_USE',
                    'UsageType.ONE_USAGE_ABSOLUTE',
                    'UsageType.ACCORDING_DURATION',
                    'RedirectionEffect.UsageType.ONE_USAGE_RESETS_AFTER_USE',
                    'RedirectionEffect.UsageType.ONE_USAGE_ABSOLUTE',
                    'RedirectionEffect.UsageType.ACCORDING_DURATION',
                ):
            amt_s = args[1].strip()
            if amt_s == 'Integer.MAX_VALUE':
                amt = 2 ** 31 - 1
            elif re.fullmatch(r'\d+', amt_s):
                amt = int(amt_s)
            else:
                raise Unsupported('RedirectDamageFromSourceToTargetEffect amount ' + amt_s)
            return {'class': 'RedirectDamageFromSourceToTargetEffect', 'amount': amt,
                    'one_usage': 'ONE_USAGE' in args[2]}
        if cls == 'RevealLibraryPickControllerEffect':
            out = self.look_library(args)
            out['reveal_all'] = True
            return out
        if cls == 'LookLibraryAndPickControllerEffect':
            return self.look_library(args)
        # a text override as the last argument (rule texts come from the card facts)
        # "choose a color": the permanents of the filter gain protection from it until end of turn
        if cls == 'GainProtectionFromColorAllEffect' and len(args) == 2 and args[0].strip() == 'Duration.EndOfTurn':
            return {'class': cls, 'filter': self.filter(args[1])}
        # a reminder of devotion's rules (Aspect of Hydra): text only
        if cls == 'InfoEffect' and len(args) == 1 \
                and re.fullmatch(r'DevotionCount\.[WUBRG]+\.getReminder\(\)', args[0].strip()):
            return {'class': cls}
        if cls == 'GainAbilityAllEffect' and len(args) == 4 and args[3].strip().startswith('"'):
            # (the text names the granted ability in quotes: a `LimitedTimesPerTurnActivatedAbility` without a rule of
            # its own takes it, joining concatenated Java strings: Dementia Sliver)
            joined = re.sub(r'"\s*\+\s*"', '', args[3])
            granted_text = re.search(r'\\"(.*?)\\"', joined)
            args = args[:3]
            e = self.effect('new GainAbilityAllEffect(' + ','.join(args) + ')')
            g = e.get('ability') if isinstance(e, dict) else None
            if isinstance(g, dict) and not g.get('rule') and granted_text \
                    and g.get('class') == 'LimitedTimesPerTurnActivatedAbility':
                g['rule'] = re.sub(r'\b[Tt]his (?:permanent|creature)\b', '{this}', granted_text.group(1))
            return e
        # `LoseLifeSourceControllerEffect(n, youLose)`: the flag only changes the text ("you lose" or "lose")
        if cls == 'DestroyEquippedEffect' and not args:
            return {'class': 'DestroyTargetEffect'}
        if cls == 'SacrificeEquippedEffect' and not args:
            return {'class': 'SacrificeTargetEffect'}
        if cls == 'LoseLifeSourceControllerEffect' and len(args) == 2 and args[1].strip() in ('true', 'false'):
            args = args[:1]
        # `DamageMultiEffect("it")`: the text's name for the source only
        if cls == 'DamageMultiEffect' and len(args) == 1 and args[0].strip().startswith('"'):
            args = []
        if (k := self.keyword_effect(cls, [a.strip() for a in args])) is not None:
            return k
        if (k := self.wave4_effect(cls, [a.strip() for a in args])) is not None:
            return k
        # the framework `WishEffect`'s constructors as one: (filter, alsoFromExile, topOfLibrary, reveal); a card's
        # own `WishEffect` class (Wish) is the card's
        if cls == 'WishEffect' and not (getattr(self, 'source', None) and custom_effects.declares(self.source, cls)):
            a = [x.strip() for x in args if x.strip()]
            if len(a) <= 1 and all(x in ('true', 'false') for x in a):
                args = ['StaticFilters.FILTER_CARD', 'false', a[0] if a else 'false', 'false']
            elif 1 <= len(a) <= 3 and all(x in ('true', 'false') for x in a[1:]):
                args = [a[0]] + (a[1:] + ['false', 'false'])[:2] + ['true']
            else:
                raise Unsupported('effect WishEffect(' + ','.join(a) + ')')
        # `DamageEverythingEffect(n, "it")`: the 2nd string arg is just the source name in rules text
        if cls == 'DamageEverythingEffect' and len(args) == 2 and re.fullmatch(r'"[^"]*"', args[1].strip()):
            args = [args[0]]
        # a class written by hand in Rust (src/cards/, card_handlers.py)
        if cls not in EFFECTS and (h := card_handlers.effect(self, cls, args)) is not None:
            return h
        # the tapped overload of a framework class the table has in its one-argument form (Lumra)
        if cls == 'ReturnFromYourGraveyardToBattlefieldAllEffect' and len(args) == 2 \
                and (h := card_handlers.effect(self, cls, args)) is not None:
            return h
        if cls not in EFFECTS and getattr(self, 'source', None) and custom_effects.declares(self.source, cls):
            # a class of the card's own: its `apply` body, statement by statement (custom_effects.py)
            custom_effects.T = sys.modules[__name__]
            try:
                e = custom_effects.translate(self, cls, [a.strip() for a in args], self.source)
                custom_effects.log(getattr(self, 'card_name', ''), cls, 'OK ' + json.dumps(e, sort_keys=True))
                return e
            except (Unsupported, custom_effects.Unsupported) as e:
                custom_effects.log(getattr(self, 'card_name', ''), cls, e)
                raise Unsupported('effect ' + cls)
        if cls == 'DoUnlessTargetPlayerOrTargetsControllerPaysEffect' \
                and re.search(r'\)\.withTheyText\(\)$', self.strip_setters(expr)):
            stripped = re.sub(r'\.withTheyText\(\)$', '', self.strip_setters(expr))
            return self.effect(stripped)
        if cls not in EFFECTS:
            raise Unsupported('effect ' + cls)
        # the abilities the engine reads on a card outside the battlefield or a spell
        if cls == 'GainAbilityControlledSpellsEffect':
            out = self.build(cls, args, EFFECTS[cls], 'effect')
            # (affinity: the spell's cost reduction, Tezzeret, Master of the Bridge)
            if out['ability'].get('class') not in SPELL_GRANTED \
                    and out['ability'].get('java') not in ('AffinityForArtifactsAbility', 'AffinityAbility'):
                if (h := card_handlers.effect(self, cls, args)) is not None:
                    return h
                raise Unsupported('effect GainAbilityControlledSpellsEffect of ' + str(out['ability'].get('class')))
            return out
        try:
            return self.build(cls, args, EFFECTS[cls], 'effect')
        except Unsupported:
            # a form of a framework class the table doesn't take, written by hand in Rust
            if (h := card_handlers.effect(self, cls, args)) is not None:
                return h
            raise

    def static_continuous(self, cls, args):
        """Restriction, as-though and power-and-toughness-setting effects; None when it isn't one of these forms.
        A restriction on one permanent is a pseudo-ability it has (`CantBlockAbility`), as elsewhere here."""
        def text(a):
            return re.fullmatch(r'"(?:[^"\\]|\\.)*"(\s*\+\s*"(?:[^"\\]|\\.)*")*', a, re.S) is not None

        def plain(a):
            return text(a) or a == 'null'

        def gains(kind, ability, duration='WhileOnBattlefield'):
            return {'class': kind, 'ability': ability} if kind == 'GainAbilityAttachedEffect' else \
                {'class': kind, 'ability': ability, 'duration': duration}
        attachment = ('AttachmentType.AURA', 'AttachmentType.EQUIPMENT')
        # `GainAbilityAttachedEffect(ability, AURA, WhileOnBattlefield, null, "land")`: the last only names what's
        # enchanted in its text
        if cls == 'DoUnlessTargetPlayerOrTargetsControllerPaysEffect' and len(args) in (2, 3, 4) \
                and not any('withTheyText(' in a for a in args):
            try:
                eff = self.effect(args[0])
                otherwise = []
                prompt = ''
                cost_arg = None
                gen_amt = None
                if len(args) == 2:
                    cost_arg = args[1]
                elif len(args) == 3:
                    cost_arg = args[1]
                    a2 = args[2].strip()
                    if re.fullmatch(r'"(?:[^"\\]|\\.)*"', a2):
                        prompt = json.loads(a2)
                    elif a2.startswith('"'):
                        raise Unsupported('effect DoUnlessTargetPlayerOrTargetsControllerPaysEffect prompt expr')
                elif len(args) == 4:
                    otherwise = [self.effect(args[1])]
                    cost_arg = args[2]
                    a3 = args[3].strip()
                    if re.fullmatch(r'"(?:[^"\\]|\\.)*"', a3):
                        prompt = json.loads(a3)
                    elif a3.startswith('"'):
                        raise Unsupported('effect DoUnlessTargetPlayerOrTargetsControllerPaysEffect prompt expr')
                costs = []
                if cost_arg:
                    cs = re.sub(r'\.withTheyText\(\)$', '', cost_arg.strip())
                    if re.search(r'Cost\b', cs) or cs.startswith('new ManaCostsImpl') or cs.startswith('new GenericManaCost'):
                        costs = [self.cost(cs)]
                    else:
                        gen_amt = self.amount(cs)
                return {'class': cls, 'effects': [eff], 'otherwise': otherwise,
                        'cost': costs, 'generic_amount': gen_amt, 'prompt': prompt}
            except Unsupported:
                raise
        if cls == 'PreventNextDamageFromChosenSourceEffect' and len(args) in (2, 3, 4, 5):
            if args[0].strip() == 'Duration.EndOfTurn' and args[1].strip() in ('true', 'false'):
                to_you = args[1].strip() == 'true'
                filt = []
                only_combat = False
                gain_life = False
                for a in args[2:]:
                    as_ = a.strip()
                    if as_ == 'true':
                        only_combat = True
                    elif as_ == 'false':
                        only_combat = False
                    elif 'ON_PREVENT_YOU_GAIN_THAT_MUCH_LIFE' in as_:
                        gain_life = True
                    elif as_ != 'null':
                        filt = self.filter(as_)
                return {'class': cls, 'to_you': to_you, 'filter': filt,
                        'only_combat': only_combat, 'gain_life': gain_life}
        if cls == 'GainAbilityPairedEffect' and len(args) in (1, 2):
            ab = self.ability(args[0])
            if isinstance(ab, dict) and isinstance(ab.get('rule'), str):
                ab['rule'] = ab['rule'].replace('{this}', 'this creature')
            return {'class': 'GainAbilityPairedEffect', 'ability': ab}
        if cls == 'MaximumHandSizeControllerEffect' and len(args) in (3, 4) \
                and args[0].strip() != 'Integer.MAX_VALUE':
            dur = args[1].strip()
            mk = args[2].strip().split('.')[-1]
            tc = args[3].strip().split('.')[-1] if len(args) == 4 else 'YOU'
            if dur in ('Duration.WhileOnBattlefield', 'Duration.UntilYourNextTurn') \
                    and mk in ('SET', 'INCREASE', 'REDUCE') \
                    and tc in ('YOU', 'OPPONENT', 'ANY'):
                return {
                    'class': 'MaximumHandSizeControllerEffect',
                    'amount': self.amount(args[0]),
                    'mod_kind': mk,
                    'target_controller': tc,
                    'until_next_turn': dur == 'Duration.UntilYourNextTurn',
                }
        if cls == 'GoadAllEffect' and len(args) == 1:
            return {'class': 'GoadAllEffect', 'filter': self.filter(args[0])}
        if cls == 'ReturnToHandSpellEffect' and not args:
            return {'class': 'ReturnToHandSpellEffect'}
        if cls == 'ShuffleSpellEffect' and not args:
            return {'class': 'ShuffleSpellEffect'}
        if cls == 'CantAttackControllerAttachedEffect' and len(args) in (1, 2):
            or_pw = len(args) == 2 and args[1].strip() == 'true'
            return {'class': 'CantAttackControllerAttachedEffect', 'or_planeswalker': or_pw}
        if cls == 'BecomesChosenCreatureTypeSourceEffect' and len(args) in (0, 2):
            non_wall = len(args) == 2 and args[0].strip() == 'true'
            until_eot = len(args) == 0 or args[1].strip() == 'Duration.EndOfTurn'
            return {'class': 'BecomesChosenCreatureTypeSourceEffect', 'non_wall': non_wall, 'until_eot': until_eot}
        if cls == 'BecomesChosenCreatureTypeTargetEffect' and len(args) in (0, 1, 2):
            non_wall = len(args) >= 1 and args[0].strip() == 'true'
            until_eot = len(args) < 2 or args[1].strip() == 'Duration.EndOfTurn'
            return {'class': 'BecomesChosenCreatureTypeTargetEffect', 'non_wall': non_wall, 'until_eot': until_eot}
        if cls == 'SweepEffect' and len(args) == 1 and args[0].strip().startswith('SubType.'):
            st = subtype_names().get(args[0].strip().split('.')[1])
            if st:
                return {'class': 'SweepEffect', 'subtype': st}
        if cls == 'BecomeBlockedTargetEffect' and len(args) == 0:
            return {'class': 'BecomeBlockedTargetEffect'}
        if cls == 'EpicEffect' and len(args) == 0:
            return {'class': 'EpicEffect'}
        if cls == 'EachSpellYouCastHasReplicateEffect' and len(args) in (2, 3):
            filt = self.filter(args[0])
            fixed_cost = None
            if len(args) == 3 and args[2].strip() != 'null':
                m = re.fullmatch(r'new ManaCostsImpl<>\("([^"]+)"\)', canonical(args[2].strip()))
                if not m:
                    raise Unsupported('effect ' + cls)
                fixed_cost = m.group(1)
            return {'class': cls, 'filter': filt, 'fixed_cost': fixed_cost}
        if cls == 'CanBlockAsThoughtItHadShadowEffect' and len(args) == 1 and args[0].strip() == 'Duration.WhileOnBattlefield':
            return {'class': 'CanBlockAsThoughtItHadShadowEffect'}
        if cls == 'SkipNextTurnSourceEffect' and len(args) in (0, 1):
            cnt = int(args[0].strip()) if len(args) == 1 and re.fullmatch(r'\d+', args[0].strip()) else 1
            return {'class': 'SkipNextTurnSourceEffect', 'count': cnt}
        if cls == 'PlayWithHandRevealedEffect' and len(args) == 1 and args[0].strip().startswith('TargetController.'):
            return {'class': 'PlayWithHandRevealedEffect', 'who': args[0].strip().split('.')[1]}
        if cls == 'BecomesBasicLandEnchantedEffect' and args and all(a.strip().startswith('SubType.') for a in args):
            subs = [a.strip().split('.')[1].capitalize() for a in args]
            return {'class': 'BecomesBasicLandEnchantedEffect', 'subtypes': subs}
        if cls == 'SearchLibraryAndExileTargetEffect' and len(args) == 2 \
                and re.fullmatch(r'\d+', args[0].strip()) and args[1].strip() in ('true', 'false'):
            return {'class': 'SearchLibraryAndExileTargetEffect', 'amount': int(args[0].strip()), 'up_to': args[1].strip() == 'true'}
        if cls == 'EnterBattlefieldPayCostOrPutGraveyardEffect' and len(args) == 1:
            return {'class': 'EnterBattlefieldPayCostOrPutGraveyardEffect', 'cost': [self.cost(args[0])]}
        if cls == 'DamageEachOtherOpponentThatMuchEffect' and not args:
            return {'class': 'DamageEachOtherOpponentThatMuchEffect'}
        if cls == 'RemoveFromCombatSourceEffect' and not args:
            return {'class': 'RemoveFromCombatSourceEffect'}
        if cls == 'SkipCombatStepEffect' and len(args) == 1:
            return {'class': 'SkipCombatStepEffect', 'eot': args[0].strip() == 'Duration.EndOfTurn'}
        if cls == 'DoUnlessAnyPlayerPaysEffect' and len(args) in (2, 3):
            eff = self.effect(args[0])
            c_raw = args[1].strip()
            prompt = args[2].strip()[1:-1] if len(args) == 3 and text(args[2].strip()) else ''
            if len(args) == 2 and (re.fullmatch(r'new \w+Value\(.*\)|[\w.]+\.instance', c_raw) or c_raw.startswith('new ')):
                try:
                    c = self.cost(c_raw)
                    return {'class': 'DoUnlessAnyPlayerPaysEffect', 'effects': [eff], 'cost': [c], 'prompt': prompt}
                except Unsupported:
                    amt = self.amount(c_raw)
                    return {'class': 'DoUnlessAnyPlayerPaysEffect', 'effects': [eff], 'generic_amount': amt, 'prompt': prompt}
            c = self.cost(c_raw)
            return {'class': 'DoUnlessAnyPlayerPaysEffect', 'effects': [eff], 'cost': [c], 'prompt': prompt}
        if cls == 'DoIfClashWonEffect' and len(args) in (1, 2):
            tp = len(args) == 2 and args[1].strip() == 'true'
            return {'class': 'DoIfClashWonEffect', 'effect': self.effect(args[0]), 'set_target_pointer': tp}
        if cls == 'GainAbilityAttachedEffect' and len(args) == 5 and args[1] in attachment \
                and args[2] == 'Duration.WhileOnBattlefield' and args[3] == 'null' and text(args[4]):
            return gains('GainAbilityAttachedEffect', self.ability(args[0]))
        # `GainAbilityWithAttachmentEffect(rule, effect|effects, target|targets, attachedCost, [consumer,] costs...)`:
        # an Equipment or Aura granting an activated ability whose cost references the attachment itself
        if cls == 'GainAbilityWithAttachmentEffect' and len(args) >= 4 and plain(args[0]):
            eff_arg, tgt_arg, att_cost_arg, rest = args[1], args[2], args[3], args[4:]
            consumer = None
            if rest and ('->' in rest[0] or rest[0] == 'null'):
                if rest[0] != 'null':
                    consumer = rest[0]
                rest = rest[1:]
            sorcery = False
            if consumer:
                if 'TimingRule.SORCERY' in consumer:
                    sorcery = True
                cleaned = re.sub(r'\w+\.setTiming\(TimingRule\.SORCERY\)\s*;?', '', consumer)
                cleaned = re.sub(r'^\w+\s*->\s*\{?\s*\}?$', '', cleaned.strip(), flags=re.S)
                if cleaned.strip():
                    raise Unsupported('GainAbilityWithAttachmentEffect consumer ' + consumer)
            eff_exprs = []
            if eff_arg != 'null':
                eff_stripped = self.strip_setters(eff_arg)
                m_effs = re.fullmatch(r'new Effects\((.*)\)', eff_stripped, re.S)
                if m_effs and balanced(eff_stripped):
                    eff_exprs = split_args(m_effs.group(1))
                else:
                    eff_exprs = [eff_arg]
            effects = []
            for e_expr in eff_exprs:
                e_stripped = self.strip_setters(e_expr.strip())
                if re.fullmatch(r'new InfoEffect\((?:[^()]|\([^()]*\))*\)', e_stripped, re.S):
                    continue
                parsed_e = self.effect(e_expr)
                if parsed_e.get('class') == 'Effects' and 'effects' in parsed_e and set(parsed_e) <= {'class', 'effects'}:
                    effects.extend(x for x in parsed_e['effects'] if x.get('class') != 'InfoEffect')
                elif parsed_e.get('class') != 'InfoEffect':
                    effects.append(parsed_e)
            targets = []
            if tgt_arg != 'null':
                tgt_stripped = self.strip_setters(tgt_arg)
                m_tgts = re.fullmatch(r'new Targets\((.*)\)', tgt_stripped, re.S)
                if m_tgts and balanced(tgt_stripped):
                    for t_expr in split_args(m_tgts.group(1)):
                        if t_expr.strip() != 'null':
                            targets.append(self.target(t_expr))
                else:
                    targets.append(self.target(tgt_arg))
            costs = []
            if att_cost_arg != 'null':
                costs.append(self.cost(att_cost_arg))
            for c_expr in rest:
                if c_expr != 'null':
                    costs.append(self.cost(c_expr))
            ab_cls = 'ActivateAsSorceryActivatedAbility' if sorcery else 'SimpleActivatedAbility'
            return {'class': 'GainAbilityAttachedEffect',
                    'with_attachment': True,
                    'ability': {'class': ab_cls, 'effects': effects, 'cost': costs, 'targets': targets}}
        # "{this} can attack (this turn) as though it didn't have defender"
        if cls == 'CanAttackAsThoughItDidntHaveDefenderSourceEffect' and len(args) in (1, 2) \
                and args[0] in ('Duration.EndOfTurn', 'Duration.WhileOnBattlefield') and (len(args) == 1 or text(args[1])):
            return gains('GainAbilitySourceEffect', {'class': 'CanAttackAsThoughNoDefenderAbility'}, DURATIONS[args[0]])
        # "target creature with defender can attack this turn as though it didn't have defender" (Assault Formation)
        if cls == 'CanAttackAsThoughItDidntHaveDefenderTargetEffect' and len(args) in (1, 2) \
                and args[0] == 'Duration.EndOfTurn' and (len(args) == 1 or text(args[1])):
            return gains('GainAbilityTargetEffect', {'class': 'CanAttackAsThoughNoDefenderAbility'}, 'EndOfTurn')
        # "creatures you control can attack as though they didn't have defender"
        if cls == 'CanAttackAsThoughItDidntHaveDefenderAllEffect' and len(args) in (2, 3) \
                and args[0] == 'Duration.WhileOnBattlefield' and (len(args) == 2 or text(args[2])):
            return {'class': 'GainAbilityAllEffect', 'ability': {'class': 'CanAttackAsThoughNoDefenderAbility'},
                    'duration': 'WhileOnBattlefield', 'filter': self.filter(args[1])}
        # "as long as …, {this} can attack as though it didn't have defender" / "you may cast … as though they had flash"
        if cls == 'ConditionalAsThoughEffect' and len(args) == 2:
            inner = self.effect(args[0])
            if inner.get('class') == 'GainAbilitySourceEffect' and inner['duration'] == 'WhileOnBattlefield':
                return {'class': 'ConditionalContinuousEffect', 'effect': inner, 'condition': self.condition(args[1])}
            if inner.get('class') in ('CastAsThoughItHadFlashAllEffect', 'CastAsThoughItHadFlashSourceEffect',
                                      'PlayFromTopOfLibraryEffect', 'PlayFromGraveyardControllerEffect'):
                return {'class': 'ConditionalAsThoughEffect', 'effect': inner, 'condition': self.condition(args[1])}
            raise Unsupported('conditional as-though ' + inner.get('class', ''))
        if cls == 'CastAsThoughItHadFlashSourceEffect' and args == ['Duration.EndOfGame']:
            return {'class': cls}
        # "creatures of the filter attack this turn if able" (resolving): only those that haven't attacked yet
        if cls == 'AttacksIfAbleAllEffect' and len(args) == 2 and args[1] == 'Duration.EndOfTurn':
            return {'class': cls, 'filter': self.filter(args[0]), 'this_turn': True}
        # play from the top of your library (while on the battlefield; `setDuration` isn't a text setter, so an
        # until-end-of-turn one stays unsupported)
        if cls == 'PlayFromTopOfLibraryEffect' and len(args) <= 1:
            return {'class': cls, 'filter': self.filter(args[0]) if args else []}
        # Omniscience: an alternative cost of yours for spells of the filter
        if cls == 'CastFromHandWithoutPayingManaCostEffect' and (not args or (
                len(args) in (2, 3) and args[1] in ('true', 'false') and args[2:] in ([], ['Duration.WhileOnBattlefield']))):
            return {'class': cls, 'filter': self.filter(args[0] if args else 'StaticFilters.FILTER_CARDS_NON_LAND'),
                    'from_hand': not args or args[1] == 'true'}
        # looking at or revealing the top card only changes what players see
        if cls == 'LookAtTopCardOfLibraryAnyTimeEffect' and args in ([], ['Duration.WhileOnBattlefield']):
            return {'class': cls}
        if cls == 'LoseHalfLifeEffect' and not args:
            return {'class': cls}
        # "creatures can't attack you (or planeswalkers you control) unless their controller pays {1} for each", as a
        # static (a `ConditionalReplacementEffect` around it: while the condition holds)
        if cls == 'CantAttackYouUnlessPayAllEffect' and len(args) in (2, 3, 4) \
                and args[0] in ('Duration.WhileOnBattlefield', 'Duration.UntilYourNextTurn') \
                and (len(args) == 2 or args[2] in ('CantAttackYouUnlessPayAllEffect.Scope.YOU_ONLY',
                                                   'CantAttackYouUnlessPayAllEffect.Scope.YOU_AND_CONTROLLED_PLANESWALKERS',
                                                   'CantAttackYouUnlessPayAllEffect.Scope.CONTROLLED_PLANESWALKERS_ONLY')):
            c = re.fullmatch(r'new ManaCostsImpl(?:<>)?\("(\{[^"]*\})"\)', args[1])
            g = re.fullmatch(r'new GenericManaCost\((\d+)\)', args[1])
            lf = re.fullmatch(r'new PayLifeCost\((\d+)\)', args[1])
            if c or g or lf:
                out = {
                    'class': cls,
                    'cost': c.group(1) if c else (f'{{{g.group(1)}}}' if g else ''),
                    'planeswalkers': len(args) >= 3 and args[2].endswith('YOU_AND_CONTROLLED_PLANESWALKERS'),
                }
                if len(args) >= 3 and args[2].endswith('CONTROLLED_PLANESWALKERS_ONLY'):
                    out['only_planeswalkers'] = True
                if lf:
                    out['life'] = int(lf.group(1))
                if args[0] == 'Duration.UntilYourNextTurn':
                    out['until_your_next_turn'] = True
                if len(args) == 4:
                    out['filter'] = self.filter(args[3])
                return out
        if cls == 'ConditionalReplacementEffect' and len(args) == 2 \
                and args[0].startswith('new CantAttackYouUnlessPayAllEffect('):
            e = self.effect(args[0])
            e['condition'] = self.condition(args[1])
            return e
        # `OneShotNonTargetEffect(effect, target)`: as it resolves, the controller chooses (not targets) what the
        # target describes (`Targets.choose`), and the effect is pointed at what was chosen
        # (with an `XManaValueTargetAdjuster(cmp)` as its third argument: the mana value compared with the resolving
        # spell's X)
        adjuster = len(args) == 3 and re.fullmatch(
            r'new XManaValueTargetAdjuster\((?:ComparisonType\.(OR_LESS|EQUAL_TO|OR_GREATER))?\)', args[2].strip())
        if cls == 'OneShotNonTargetEffect' and (len(args) == 2 or adjuster):
            custom_effects.T = sys.modules[__name__]
            spec = custom_effects.Body(self).target_spec(args[1])
            if not spec or spec['zone'] not in ('graveyard', 'graveyards', 'battlefield', 'hand'):
                raise Unsupported('effect OneShotNonTargetEffect of ' + args[1][:60])
            filt = spec['filter']
            if adjuster:
                filt = filt + [{'p': 'mana_value_x', 'cmp': adjuster.group(1) or 'EQUAL_TO', 'resolving': True}]
            bind = {'name': 'chosen', 'what': 'choose', 'zone': spec['zone'], 'filter': filt,
                    'min': spec['min'], 'max': spec['max'], 'rounds': True}
            return {'class': 'Effects', 'bind': bind,
                    'effects': [{'class': 'Effects', 'effects': [self.effect(args[0])], 'to': 'chosen'}]}
        # so does looking at face-down creatures you don't control
        if cls == 'LookAtOpponentFaceDownCreaturesAnyTimeEffect' and args in (
                [], ['Duration.WhileOnBattlefield'], ['Duration.EndOfTurn'],
                ['Duration.WhileOnBattlefield', 'TargetController.OPPONENT']):
            return {'class': cls}
        if cls == 'PlayWithTheTopCardRevealedEffect' and args in ([], ['true'], ['false']):
            return {'class': cls, 'all': args == ['true']}
        if cls == 'CastAsThoughItHadFlashAllEffect' and len(args) == 2 and args[0] == 'Duration.WhileOnBattlefield':
            return {'class': cls, 'filter': self.filter(args[1])}
        # restrictions on the source or what it's attached to
        if cls == 'CantBeBlockedSourceEffect' and args in ([], ['Duration.WhileOnBattlefield']):
            return gains('GainAbilitySourceEffect', {'class': 'CantBeBlockedSourceAbility'})
        if cls == 'CantAttackSourceEffect' and args == ['Duration.WhileOnBattlefield']:
            return gains('GainAbilitySourceEffect', {'class': 'CantAttackAbility'})
        # "this creature can block only creatures with flying" (a static, Faerie tokens)
        if cls == 'CanBlockOnlyFlyingEffect' and args == ['Duration.WhileOnBattlefield']:
            return gains('GainAbilitySourceEffect', {'class': 'CanBlockOnlyFlyingAbility'})
        if cls == 'CantBeBlockedAttachedEffect' and args and args[0] in attachment and all(plain(a) for a in args[1:]):
            return gains('GainAbilityAttachedEffect', {'class': 'CantBeBlockedSourceAbility'})
        # "cards in graveyards can't be the targets of spells or abilities" (Silent Gravestone, Underworld Cerberus)
        if cls == 'CantBeTargetedCardsGraveyardsEffect' and not args:
            return {'class': cls}
        if cls == 'CantBeSacrificedSourceEffect' and not args:
            return {'class': cls}
        if cls == 'ChoosePlayerEffect' and len(args) == 1 and args[0].strip().startswith('Outcome.'):
            return {'class': cls}
        if cls == 'CantBeTargetedAttachedEffect' and len(args) == 4 \
                and args[1].strip() == 'Duration.WhileOnBattlefield' \
                and args[2].strip() in ('AttachmentType.AURA', 'AttachmentType.EQUIPMENT') \
                and args[3].strip() in ('TargetController.OPPONENT', 'TargetController.ANY'):
            return {'class': cls, 'filter': self.filter(args[0]),
                    'opponents_only': args[3].strip() == 'TargetController.OPPONENT'}
        # "enchanted creature can't attack": a restriction of its own (Retro-Mutation's survives "loses all abilities")
        if cls == 'CantAttackAttachedEffect' and args == ['AttachmentType.AURA']:
            return {'class': cls}
        if cls == 'CantBlockAttachedEffect' and args and args[0] in attachment and all(plain(a) for a in args[1:]):
            return gains('GainAbilityAttachedEffect', {'class': 'CantBlockAbility'})
        if cls == 'CantActivateAbilitiesAttachedEffect' and not args:
            return gains('GainAbilityAttachedEffect', {'class': 'CantActivateAbilitiesAbility'})
        if cls == 'CantBeBlockedByCreaturesAttachedEffect' and len(args) == 3 and args[0] == 'Duration.WhileOnBattlefield' \
                and args[2] in attachment:
            return gains('GainAbilityAttachedEffect', {'class': 'CantBeBlockedByAbility', 'filter': self.filter(args[1])})
        if cls == 'CantBlockAttackActivateAttachedEffect' and len(args) <= 1 and all(text(a) for a in args):
            return {'class': cls}
        if cls == 'CantBeBlockedByMoreThanOneSourceEffect' and args in ([], ['1']):
            return {'class': cls}
        if cls == 'CantBlockCreaturesSourceEffect' and len(args) == 1:
            return {'class': cls, 'filter': self.filter(args[0])}
        if cls == 'CantAttackIfDefenderControlsPermanent' and len(args) == 1:
            return {'class': cls, 'filter': self.filter(args[0])}
        # "target creature can't be blocked by <filter> this turn"
        if cls == 'CantBeBlockedTargetEffect' and len(args) == 2 and args[1] == 'Duration.EndOfTurn':
            return gains('GainAbilityTargetEffect', {'class': 'CantBeBlockedByAbility', 'filter': self.filter(args[0])},
                         'EndOfTurn')
        # every permanent of a filter, looked at each time (not locked in as it resolves)
        if cls in ('CantBlockAllEffect', 'CantBeBlockedAllEffect') and len(args) in (2, 3) \
                and args[1] in ('Duration.EndOfTurn', 'Duration.WhileOnBattlefield') and all(text(a) for a in args[2:]):
            return {'class': cls, 'filter': self.filter(args[0]), 'duration': DURATIONS[args[1]]}
        # a spell's "prevent all combat damage that would be dealt this turn; <condition>: instead …" (Winds of Qal
        # Sisma's ferocious, locked in as it resolves): one prevention or the other
        if cls == 'ConditionalReplacementEffect' and len(args) == 3 \
                and all(a.strip().startswith('new PreventAllDamageByAllPermanentsEffect(') for a in (args[0], args[2])):
            return {'class': 'ConditionalOneShotEffect', 'effect': self.effect(args[0]), 'otherwise': self.effect(args[2]),
                    'condition': self.condition(locked_in(args[1]))}
        # a spell's "if this spell was kicked, that creature blocks this turn if able" (Timely Interference): the
        # requirement, granted until end of turn when the condition holds as it resolves
        if cls == 'ConditionalRequirementEffect' and len(args) in (2, 3) \
                and canonical(args[0]) == 'new BlocksIfAbleTargetEffect(Duration.EndOfTurn)' \
                and (len(args) == 2 or re.fullmatch(r'"[^"]*"', args[2].strip())):
            return {'class': 'ConditionalOneShotEffect', 'effect': self.effect(args[0]),
                    'condition': self.condition(locked_in(args[1]))}
        # "as long as …, <a replacement handler's effect>" (Vampire Socialite's "enters with an additional counter"):
        # the handler's replacement applies while the condition holds
        if cls == 'ConditionalReplacementEffect' and len(args) == 2:
            inner = self.effect(args[0])
            if inner.get('class') != 'CardStatic':
                raise Unsupported('conditional replacement ' + inner.get('class', ''))
            return {'class': 'ConditionalContinuousEffect', 'effect': inner, 'condition': self.condition(args[1])}
        # (effect, condition[, text]), or a spell's (duration, effect, condition, otherwise)
        if cls == 'ConditionalRestrictionEffect' and len(args) in (2, 3) and (len(args) == 2 or text(args[2])):
            inner = self.effect(args[0])
            if inner.get('class') in ('CantBlockAllEffect', 'CantBeBlockedAllEffect') and inner['duration'] == 'EndOfTurn':
                return {'class': 'ConditionalOneShotEffect', 'effect': inner, 'condition': self.condition(args[1])}
            return {'class': 'ConditionalContinuousEffect', 'effect': inner, 'condition': self.condition(args[1])}
        if cls == 'ConditionalRestrictionEffect' and len(args) == 4 and args[0] == 'Duration.EndOfTurn' and args[3] == 'null':
            c = args[2]
            if (l := re.fullmatch(r'new LockedInCondition\((.*)\)', c, re.S)):
                c = l.group(1)
            return {'class': 'ConditionalOneShotEffect', 'effect': self.effect(args[1]), 'condition': self.condition(c)}
        # plain forms of other effects, with a text override or a default
        if cls == 'PutOnLibraryTargetEffect' and len(args) == 2 and args[0] in ('true', 'false') and text(args[1]):
            return {'class': cls, 'top': args[0] == 'true'}
        # "creatures you control get +1/+1 until end of turn; with the city's blessing, +2/+2 instead" (a spell's,
        # checked as it resolves: the blessing stays once had)
        if cls == 'ConditionalContinuousEffect' and len(args) == 4 and text(args[3]) \
                and args[2] == 'CitysBlessingCondition.instance' \
                and all(re.fullmatch(r'new BoostControlledEffect\(\d+,\d+,Duration\.EndOfTurn\)', a) for a in args[:2]):
            return {'class': 'ConditionalOneShotEffect', 'effect': self.effect(args[0]), 'otherwise': self.effect(args[1]),
                    'condition': self.condition(args[2])}
        if cls == 'TapTargetEffect' and len(args) == 1 and text(args[0]):
            return {'class': cls}
        if cls == 'GainLifeEffect' and len(args) == 2 and text(args[1]):
            return {'class': cls, 'amount': self.amount(args[0])}
        if cls == 'DamageAllEffect' and len(args) == 3 and text(args[1]):
            return {'class': cls, 'amount': self.amount(args[0]), 'filter': self.filter(args[2])}
        if cls == 'DamagePlayersEffect' and len(args) == 1:
            return {'class': cls, 'amount': self.amount(args[0]), 'controller': 'any'}
        if cls == 'GainLifeTargetEffect' and len(args) == 1:
            return {'class': cls, 'amount': self.amount(args[0])}
        if cls == 'LoseLifeAllPlayersEffect' and len(args) in (1, 2) and all(text(a) for a in args[1:]):
            return {'class': cls, 'amount': self.amount(args[0])}
        if cls == 'LoseLifeDefendingPlayerEffect' and len(args) == 2 and args[1] == 'true':
            return {'class': cls, 'amount': self.amount(args[0])}
        # the attacker not the source: the defending player is the trigger's player pointer (Leeching Sliver's)
        if cls == 'LoseLifeDefendingPlayerEffect' and len(args) == 2 and args[1] == 'false' \
                and re.fullmatch(r'\d+', args[0]):
            return {'class': 'LoseLifeTargetEffect', 'amount': int(args[0])}
        if cls == 'CantGainLifeAllEffect' and args == ['Duration.WhileOnBattlefield', 'TargetController.OPPONENT']:
            return {'class': 'CantGainLifeOpponentsEffect'}
        if cls == 'RemoveCounterSourceEffect' and len(args) == 1:
            return {'class': cls, 'counter': self.value('counter', args[0])}
        # "remove those counters": every counter of the kind (`removeAllCounters`)
        if cls == 'RemoveAllCountersSourceEffect' and len(args) == 1 and args[0].strip() in COUNTERS:
            return {'class': 'RemoveCounterSourceEffect',
                    'counter': {'name': COUNTERS[args[0].strip()], 'amount': 2147483647}}
        if cls == 'CantBeBlockedByMoreThanOneAllEffect' and len(args) == 1:
            return {'class': cls, 'filter': self.filter(args[0])}
        # Challenger Troll's `setMaxBlockedBy(1)` for each creature you control with power 4 or greater
        if cls == 'ChallengerTrollEffect' and not args and getattr(self, 'card_name', '') == 'Challenger Troll':
            return {'class': 'CantBeBlockedByMoreThanOneAllEffect',
                    'filter': [CREATURE, YOU, {'p': 'power', 'cmp': 'OR_GREATER', 'n': 4}]}
        # (n, effect), or (outcome, n[, orMore], effects…)
        if cls == 'IfAbilityHasResolvedXTimesEffect' and len(args) >= 2:
            rest = args[1:] if args[0].startswith('Outcome.') else args
            if rest and re.fullmatch(r'\d+', rest[0]):
                n, rest = int(rest[0]), rest[1:]
                or_more = bool(rest) and rest[0] == 'true'
                if rest and rest[0] in ('true', 'false'):
                    rest = rest[1:]
                if rest:
                    return {'class': cls, 'n': n, 'or_more': or_more, 'effects': [self.effect(a) for a in rest]}
        if cls == 'MustBeBlockedByAtLeastOneTargetEffect' and args in ([], ['Duration.EndOfTurn']):
            return gains('GainAbilityTargetEffect', {'class': 'MustBeBlockedIfAbleAbility'}, 'EndOfTurn')
        # "{this} must be blocked each combat this turn if able"
        if cls == 'MustBeBlockedByAtLeastOneSourceEffect' and [a.strip() for a in args] == ['Duration.EndOfTurn']:
            return gains('GainAbilitySourceEffect', {'class': 'MustBeBlockedIfAbleAbility'}, 'EndOfTurn')
        if cls == 'PutSourceCountersOnTargetEffect' and (not args or len(args) == 1 and args[0] in COUNTERS):
            return {'class': cls, **({'counter': COUNTERS[args[0]]} if args else {})}
        # "… gains your choice of A or B until end of turn": Java's choices are the abilities' rules
        if cls == 'GainsChoiceOfAbilitiesEffect':
            rest = args
            affects = 'Target'
            if rest and (m := re.fullmatch(r'GainsChoiceOfAbilitiesEffect\.TargetType\.(\w+)', rest[0])):
                affects, rest = m.group(1), rest[1:]
                if len(rest) > 2 and plain(rest[0]) and rest[1] in ('true', 'false'):
                    rest = rest[2:]
            names = {'FlyingAbility': 'flying', 'DeathtouchAbility': 'deathtouch', 'LifelinkAbility': 'lifelink',
                     'FirstStrikeAbility': 'first strike', 'DoubleStrikeAbility': 'double strike',
                     'TrampleAbility': 'trample', 'VigilanceAbility': 'vigilance', 'MenaceAbility': 'menace',
                     'HasteAbility': 'haste', 'ReachAbility': 'reach', 'HexproofAbility': 'hexproof',
                     'IndestructibleAbility': 'indestructible'}
            ks = [re.fullmatch(r'(\w+)\.getInstance\(\)|new (MenaceAbility)\((?:true|false)?\)', a) for a in rest]
            if len(rest) >= 2 and affects in ('Target', 'Both') and all(k and (k.group(1) or k.group(2)) in names for k in ks):
                ks = [k.group(1) or k.group(2) for k in ks]
                return {'class': cls, 'abilities': [{'class': k} for k in ks], 'names': [names[k] for k in ks],
                        'source': affects == 'Both', 'target': True}
        if cls == 'UntapSourceDuringEachOtherPlayersUntapStepEffect' and not args:
            return {'class': cls}
        if cls == 'UntapAllDuringEachOtherPlayersUntapStepEffect' and len(args) == 1:
            return {'class': cls, 'filter': self.filter(args[0])}
        if cls == 'DoubleCounterOnEachPermanentEffect' and len(args) == 2 and args[0] in COUNTERS:
            return {'class': cls, 'name': COUNTERS[args[0]], 'filter': self.filter(args[1])}
        if cls == 'DoubleCountersTargetEffect' and len(args) == 1 and args[0] in COUNTERS:
            return {'class': cls, 'name': COUNTERS[args[0]]}
        if cls == 'BoostEquippedEffect' and len(args) == 3 and args[2] in ('Duration.EndOfTurn', 'Duration.WhileOnBattlefield'):
            out = {'power': self.amount(args[0]), 'toughness': self.amount(args[1])}
            return dict(out, **{'class': 'BoostEquippedUntilEndOfTurnEffect' if args[2] == 'Duration.EndOfTurn' else 'BoostEnchantedEffect'})
        # "enchanted creature gets +X/+Y until end of turn": the creature it's attached to as it resolves
        if cls == 'BoostEnchantedEffect' and len(args) == 3 and args[2] == 'Duration.EndOfTurn':
            return {'class': 'BoostEquippedUntilEndOfTurnEffect', 'power': self.amount(args[0]),
                    'toughness': self.amount(args[1])}
        # "enchanted (equipped) creature gains … until end of turn", the same way
        if cls == 'GainAbilityAttachedEffect' and len(args) in (3, 4) and args[1] in attachment \
                and args[2] == 'Duration.EndOfTurn' and (len(args) == 3 or text(args[3])):
            return {'class': 'GainAbilityAttachedUntilEndOfTurnEffect', 'ability': self.ability(args[0])}
        if cls in ('LoseAbilityTargetEffect', 'LoseAbilitySourceEffect') and len(args) == 2 and args[1] == 'Duration.EndOfTurn':
            return {'class': cls, 'ability': self.ability(args[0])}
        if cls == 'LoseAbilitySourceEffect' and len(args) == 1:
            return {'class': cls, 'ability': self.ability(args[0]), 'duration': 'WhileOnBattlefield'}
        if cls == 'LoseAbilitySourceEffect' and len(args) == 2 and args[1] in ('Duration.WhileOnBattlefield', 'Duration.Custom'):
            return {'class': cls, 'ability': self.ability(args[0]), 'duration': 'WhileOnBattlefield'}
        # "… loses flying until your next turn" (Mu Yanling, Sky Dancer; Fear of Falling)
        if cls == 'LoseAbilityTargetEffect' and len(args) == 2 and args[1] == 'Duration.UntilYourNextTurn':
            return {'class': cls, 'ability': self.ability(args[0]), 'until_your_next_turn': True}
        if cls == 'LoseAbilityAttachedEffect' and len(args) == 2 and args[1] in attachment:
            return {'class': cls, 'ability': self.ability(args[0])}
        # "it can't be regenerated this turn" (Rage of Purphoros, CantBeRegeneratedTargetEffect)
        if cls == 'CantRegenerateTargetEffect' and len(args) == 2 and args[0] == 'Duration.EndOfTurn' \
                and re.fullmatch(r'"[^"]*"', args[1]):
            return {'class': cls}
        if cls == 'CantBeRegeneratedTargetEffect' and len(args) == 1 and args[0].strip() == 'Duration.EndOfTurn':
            return {'class': 'CantRegenerateTargetEffect'}
        if cls == 'DamageEachOtherEffect' and not args:
            return {'class': 'DamageEachOtherEffect'}
        if cls == 'CounterTargetWithReplacementEffect' and len(args) == 1 \
                and (m := re.fullmatch(r'PutCards\.(HAND|EXILED|TOP_ANY|BOTTOM_ANY|TOP_OR_BOTTOM)', args[0].strip())):
            return {'class': 'CounterTargetWithReplacementEffect', 'put_it': m.group(1)}
        if cls == 'CantAttackBlockAllEffect' and len(args) == 2 and args[0].strip() in DURATIONS:
            return {'class': 'CantAttackBlockAllEffect', 'duration': DURATIONS[args[0].strip()],
                    'filter': self.filter(args[1])}
        if cls == 'PreventDamageByColorEffect' and len(args) == 2 \
                and (m := re.fullmatch(r'ObjectColor\.(WHITE|BLUE|BLACK|RED|GREEN)', args[0].strip())) \
                and re.fullmatch(r'\d+', args[1].strip()):
            cmap = {'WHITE': 'W', 'BLUE': 'U', 'BLACK': 'B', 'RED': 'R', 'GREEN': 'G'}
            return {'class': 'PreventDamageByColorEffect', 'color': cmap[m.group(1)], 'amount': int(args[1].strip())}
        if cls == 'PreventNextDamageFromChosenSourceToTargetEffect' and len(args) in (1, 2, 3) \
                and args[0].strip() == 'Duration.EndOfTurn':
            out = {'class': 'PreventNextDamageFromChosenSourceToTargetEffect'}
            if len(args) >= 2:
                f_expr = args[1].strip()
                if f_expr != 'new FilterSource()':
                    out['filter'] = self.filter(f_expr)
            if len(args) == 3:
                out['only_combat'] = args[2].strip() == 'true'
            return out
        if cls == 'AddManaOfAnyTypeProducedEffect' and not args:
            return {'class': cls}
        if cls == 'AddManaToManaPoolTargetControllerEffect' and len(args) in (2, 3):
            m_expr = args[0].strip()
            colored, colorless = [0, 0, 0, 0, 0], 0
            if (mm := re.fullmatch(r'Mana\.(White|Blue|Black|Red|Green|Colorless)Mana\((\d+)\)', m_expr)):
                idx = {'White': 0, 'Blue': 1, 'Black': 2, 'Red': 3, 'Green': 4, 'Colorless': 5}[mm.group(1)]
                n = int(mm.group(2))
                if idx < 5:
                    colored[idx] = n
                else:
                    colorless = n
                return {'class': 'AddManaToManaPoolTargetControllerEffect', 'colored': colored,
                        'colorless': colorless, 'until_end_of_turn': len(args) == 3 and args[2].strip() == 'true'}
            if (mm := re.fullmatch(r'new Mana\(ColoredManaSymbol\.([WUBRG])\)', m_expr)):
                colored['WUBRG'.index(mm.group(1))] = 1
                return {'class': 'AddManaToManaPoolTargetControllerEffect', 'colored': colored,
                        'colorless': 0, 'until_end_of_turn': len(args) == 3 and args[2].strip() == 'true'}
        if cls == 'GainProtectionFromColorTargetEffect' and args == ['Duration.EndOfTurn']:
            return {'class': cls}
        if cls == 'AddCardTypeTargetEffect' and len(args) >= 2 and args[0] in ('Duration.EndOfTurn', 'Duration.EndOfGame') \
                and all(re.fullmatch(r'CardType\.[A-Z]+', a) for a in args[1:]):
            return {'class': cls, 'types': [a[9:] for a in args[1:]], 'duration': DURATIONS[args[0]]}
        if cls == 'AddCardSubtypeAttachedEffect' and len(args) == 2 and re.fullmatch(r'SubType\.\w+', args[0]) \
                and args[1] in attachment:
            return {'class': cls, 'subtype': subtype_names()[args[0][8:]]}
        # prevention
        flag = ('true', 'false')
        if cls == 'PreventAllDamageByAllPermanentsEffect' and len(args) in (1, 2, 3) and 'Duration.EndOfTurn' in args[:2]:
            rest = args[args.index('Duration.EndOfTurn') + 1:]
            if all(a in flag for a in rest) and args.index('Duration.EndOfTurn') <= 1:
                out = {'class': cls, 'combat_only': rest == ['true']}
                if args[0] != 'Duration.EndOfTurn':
                    out['filter'] = self.filter(args[0])
                return out
        if cls in ('PreventAllDamageToAllEffect', 'PreventAllNonCombatDamageToAllEffect') and len(args) in (2, 3) \
                and args[0] in ('Duration.EndOfTurn', 'Duration.WhileOnBattlefield') and all(a in flag for a in args[2:]):
            out = {'class': 'PreventAllDamageToAllEffect', 'filter': self.filter(args[1]), 'duration': DURATIONS[args[0]]}
            if cls == 'PreventAllNonCombatDamageToAllEffect':
                out.update(noncombat_only=True, and_to_you=args[2:] == ['true'])
            else:
                out['combat_only'] = args[2:] == ['true']
            return out
        if cls in ('PreventCombatDamageToSourceEffect', 'PreventCombatDamageBySourceEffect') and len(args) == 1 \
                and args[0] in ('Duration.EndOfTurn', 'Duration.WhileOnBattlefield'):
            out = {'class': 'PreventCombatDamageToSourceEffect', 'duration': DURATIONS[args[0]]}
            if cls == 'PreventCombatDamageBySourceEffect':
                out['by'] = True
            return out
        if cls == 'PreventDamageToTargetEffect' and args and args[0] == 'Duration.EndOfTurn' and len(args) <= 3:
            rest = args[1:]
            out = {'class': cls}
            if rest and re.fullmatch(r'\d+', rest[0]):
                out['amount'] = int(rest[0])
                rest = rest[1:]
            elif rest and rest[0] == 'Integer.MAX_VALUE':
                rest = rest[1:]
            if len(rest) <= 1 and all(a in flag for a in rest):
                out['combat_only'] = rest == ['true']
                return out
        if cls == 'PreventDamageToTargetEffect' and len(args) == 4 and args[0].strip() == 'Duration.EndOfTurn' \
                and args[1].strip() in flag and args[2].strip() in flag:
            return {'class': cls, 'combat_only': args[1].strip() == 'true',
                    'dynamic_amount': self.amount(args[3].strip())}
        # layer 7b: base power and toughness
        pt = r'-?\d+'
        # worked out as they're read (`SetBasePtEffect`): one characteristic alone, or a number that isn't fixed
        durs = {'Duration.EndOfTurn': 'EndOfTurn', 'Duration.EndOfGame': 'WhileOnBattlefield',
                'Duration.WhileOnBattlefield': 'WhileOnBattlefield'}
        if cls == 'SetBasePowerSourceEffect' and len(args) == 2 and args[1].strip() in durs:
            return {'class': 'SetBasePtEffect', 'power': self.amount(args[0]), 'duration': durs[args[1].strip()]}
        if cls == 'SetBasePowerToughnessSourceEffect' and len(args) == 2 and args[1].strip() in durs \
                and not re.fullmatch(pt, args[0].strip()):
            a = self.amount(args[0])
            return {'class': 'SetBasePtEffect', 'power': a, 'toughness': a, 'duration': durs[args[1].strip()]}
        if cls == 'SetBasePowerToughnessTargetEffect' and len(args) == 3 and args[2].strip() in durs \
                and 'null' in (args[0].strip(), args[1].strip()) and args[0].strip() != args[1].strip():
            out = {'class': 'SetBasePtEffect', 'target': True, 'duration': durs[args[2].strip()]}
            if args[0].strip() != 'null':
                out['power'] = self.amount(args[0])
            if args[1].strip() != 'null':
                out['toughness'] = self.amount(args[1])
            return out
        # (`Duration.Custom` with nothing that ends it lasts as `EndOfGame` does: while the target stays, The Bears of
        # Littjara)
        if cls == 'SetBasePowerToughnessTargetEffect' and len(args) == 3 \
                and args[2] in ('Duration.EndOfTurn', 'Duration.EndOfGame', 'Duration.Custom'):
            return {'class': cls, 'power': self.amount(args[0]), 'toughness': self.amount(args[1]),
                    **({'permanent': True} if args[2] in ('Duration.EndOfGame', 'Duration.Custom') else {})}
        if cls == 'SetBasePowerToughnessTargetEffect' and len(args) == 3 \
                and args[2] == 'Duration.UntilYourNextTurn':
            return {'class': 'SetBasePtEffect', 'target': True,
                    'power': self.amount(args[0]), 'toughness': self.amount(args[1]),
                    'duration': 'UntilYourNextTurn'}
        if cls == 'SetBasePowerToughnessSourceEffect' and len(args) == 3 and re.fullmatch(pt, args[0]) \
                and re.fullmatch(pt, args[1]) and args[2] in ('Duration.EndOfTurn', 'Duration.WhileOnBattlefield'):
            return {'class': 'SetBasePowerToughness7bSourceEffect', 'power': int(args[0]), 'toughness': int(args[1]),
                    'duration': DURATIONS[args[2]]}
        if cls == 'SetBasePowerToughnessAttachedEffect' and len(args) == 3 and re.fullmatch(pt, args[0]) \
                and re.fullmatch(pt, args[1]) and args[2] in attachment:
            return {'class': cls, 'power': int(args[0]), 'toughness': int(args[1])}
        if cls == 'SetBasePowerToughnessAllEffect' and len(args) in (3, 4) \
                and args[2] in ('Duration.EndOfTurn', 'Duration.WhileOnBattlefield'):
            return {'class': cls, 'power': self.amount(args[0]), 'toughness': self.amount(args[1]),
                    'duration': DURATIONS[args[2]], 'filter': self.filter(args[3]) if len(args) == 4 else [CREATURE]}
        return None

    def zones_effect(self, expr):
        """Library, graveyard and exile effects (wave 2's zones-library bucket), with their builder setters; None
        when the expression isn't one of them"""
        x = canonical(self.strip_setters(expr))
        # `ReturnToBattlefieldUnderYourControlTargetEffect` / `ReturnToBattlefieldUnderOwnerControlTargetEffect`
        # with `.withTransformed(true)` (Dec 17 upstream DFC rework)
        m = re.fullmatch(r'(new ReturnToBattlefieldUnder(?:Your|Owner)ControlTargetEffect\([^)]*\))\.withTransformed\(true\)',
                         canonical(self.strip_setters(expr)), re.S)
        if m:
            e = self.effect(m.group(1))
            if e.get('class') == 'ReturnFromGraveyardToBattlefieldTargetEffect':
                e['transformed'] = True
                return e
        # `ExileReturnBattlefieldNextEndStepTargetEffect()` and its setters (`withTextThatCard` is only text; the return
        # already takes only cards still in exile, so `returnExiledOnly` changes nothing)
        m = re.fullmatch(r'new ExileReturnBattlefieldNextEndStepTargetEffect\(\)((?:\.\w+\((?:[^()]|\([^()]*\))*\))*)', x)
        if m:
            calls = re.findall(r'\.(\w+)\(((?:[^()]|\([^()]*\))*)\)', m.group(1))
            allowed = {'withTextThatCard', 'withTapped', 'underYourControl', 'returnExiledOnly', 'withCounter'}
            if {k for k, _ in calls} - allowed:
                raise Unsupported('effect ' + x)
            sets = dict(calls)
            out = {'class': 'ExileReturnBattlefieldNextEndStepTargetEffect',
                   'your_control': sets.get('underYourControl') == 'true',
                   'tapped': sets.get('withTapped') == 'true'}
            if 'withCounter' in sets:
                out['counters'] = self.value('counter', sets['withCounter'].strip())
            return out
        m = re.fullmatch(r'new (\w+)\((.*)\)', x, re.S)
        if not m or not balanced(x):
            return None
        cls, args = m.group(1), [a.strip() for a in split_args(m.group(2))] if m.group(2).strip() else []
        if cls == 'ReturnSourceFromGraveyardToHandEffect' and not args:
            return {'class': 'ReturnToHandSourceEffect', 'battlefield_only': False}
        # "put this card on top/bottom of your library" (Gate Colossus, Cromat, Fencer Clique, etc.)
        if cls == 'PutOnLibrarySourceEffect' and args and args[0] in ('true', 'false') and len(args) <= 2:
            return {'class': 'PutOnLibrarySourceEffect', 'top': args[0] == 'true'}
        # `returnFromNextZone`: the source in the zone it went to (a leaves trigger's source is that object already)
        if cls == 'ReturnToHandSourceEffect' and len(args) == 2 and args[0] in ('true', 'false') and args[1] == 'true':
            return {'class': 'ReturnToHandSourceEffect', 'battlefield_only': args[0] == 'true'}
        # "you may cast target card from your graveyard this turn" (cast only, paying its costs)
        if cls == 'PlayFromNotOwnHandZoneTargetEffect' \
                and args == ['Zone.GRAVEYARD', 'TargetController.YOU', 'Duration.EndOfTurn', 'false', 'true']:
            return {'class': 'MayCastTargetFromGraveyardThisTurnEffect'}
        # cast the target card now: free (`WITHOUT_PAYING_MANA_COST`), and/or exiled instead of going to your
        # graveyard this turn (`thenExile`)
        adjustments = {'CastManaAdjustment.NONE': (False, False), 'CastManaAdjustment.WITHOUT_PAYING_MANA_COST': (False, True),
                       'CastManaAdjustment.AS_THOUGH_ANY_MANA_TYPE': (True, False),
                       'CastManaAdjustment.AS_THOUGH_ANY_MANA_COLOR': (True, False)}
        # "you may cast it this turn. If that spell would be put into your graveyard, exile it instead" (Jace,
        # Telepath Unbound: `makeCardPlayable`, cast only)
        if cls == 'MayCastTargetCardEffect' and args == ['Duration.EndOfTurn', 'true']:
            return {'class': 'MayCastTargetFromGraveyardThisTurnEffect', 'then_exile': True}
        if cls == 'MayCastTargetCardEffect' and args and (
                (args[0] in adjustments and args[1:] in ([], ['true'], ['false'])) or args in (['true'], ['false'])):
            any_mana, free = adjustments.get(args[0], (False, False))
            e = {'class': cls, 'any_mana': any_mana}
            if free:
                e['free'] = True
            if args[-1] == 'true':
                e['then_exile'] = True
            return e
        if cls == 'PutCardFromHandOntoBattlefieldEffect' and len(args) <= 4:
            filt = self.filter(args[0]) if args else [{'p': 'permanent_card'}]
            flags = [self.value('bool', a) for a in args[1:]]
            if flags[:1] == [True]:
                raise Unsupported('effect ' + x)
            return {'class': cls, 'filter': filt, 'tapped': flags[1:2] == [True], 'attacking': flags[2:3] == [True]}
        if cls == 'MillCardsEachPlayerEffect' and len(args) == 2:
            who = {'TargetController.OPPONENT': 'opponent', 'TargetController.ANY': 'any',
                   'TargetController.EACH_PLAYER': 'any'}.get(args[1])
            if who is None:
                raise Unsupported('effect ' + x)
            return {'class': cls, 'amount': self.amount(args[0]), 'who': who}
        if cls == 'DrawCardAllEffect' and len(args) in (1, 2):
            who = {'TargetController.OPPONENT': 'opponent', 'TargetController.ANY': 'any'}.get(args[1] if len(args) == 2 else 'TargetController.ANY')
            if who is None:
                raise Unsupported('effect ' + x)
            return {'class': cls, 'amount': self.amount(args[0]), 'who': who}
        if cls == 'MillHalfLibraryTargetEffect' and len(args) == 1:
            return {'class': cls, 'round_up': self.value('bool', args[0])}
        if cls == 'PutOnTopOrBottomLibraryTargetEffect' and len(args) in (1, 2):
            if len(args) == 2 and not re.fullmatch(r'\d+', args[0]):
                raise Unsupported('effect ' + x)
            self.value('bool', args[-1])
            return {'class': cls, 'n': int(args[0]) if len(args) == 2 else 1}
        if cls == 'SearchLibraryPutOnLibraryEffect' and len(args) == 2 and args[1] in ('true', 'false'):
            filt, lo, hi = self.library_target(args[0])
            return {'class': cls, 'filter': filt, 'min': lo, 'max': hi}
        # `ExileThenReturnTargetEffect(yourControl, textThatCard[, putCards])`: the second is only text
        if cls == 'ExileThenReturnTargetEffect' and len(args) in (2, 3) and args[0] in ('true', 'false') \
                and args[1] in ('true', 'false'):
            put = args[2] if len(args) == 3 else 'PutCards.BATTLEFIELD'
            if put not in ('PutCards.BATTLEFIELD', 'PutCards.BATTLEFIELD_TAPPED', 'PutCards.BATTLEFIELD_TAPPED_ATTACKING'):
                raise Unsupported('effect ' + x)
            if args[0] == 'false' and put == 'PutCards.BATTLEFIELD':
                return {'class': cls}
            e = {'class': 'ExileThenReturnUnderTargetEffect', 'your_control': args[0] == 'true',
                 'tapped': put != 'PutCards.BATTLEFIELD'}
            if put == 'PutCards.BATTLEFIELD_TAPPED_ATTACKING':
                e['attacking'] = True
            return e
        # "exile {this}, then return it to the battlefield (front face up)": `ExileAndReturnSourceEffect(BATTLEFIELD,
        # IT, true)` (a Dominant's Saga back face, Jill, Shiva's Dominant)
        if cls == 'ExileSourceAndReturnFaceUpEffect' and not args:
            return {'class': 'ExileAndReturnSourceEffect', 'your_control': True, 'tapped': False, 'transformed': False}
        # `ExileAndReturnSourceEffect(putCards[, pronoun[, yourControl]])`
        if cls == 'ExileAndReturnSourceEffect' and 1 <= len(args) <= 3 \
                and args[0] in ('PutCards.BATTLEFIELD', 'PutCards.BATTLEFIELD_TAPPED', 'PutCards.BATTLEFIELD_TRANSFORMED') \
                and (len(args) < 2 or args[1].startswith('Pronoun.')) and (len(args) < 3 or args[2] in ('true', 'false')):
            return {'class': cls, 'your_control': len(args) == 3 and args[2] == 'true',
                    'tapped': args[0] == 'PutCards.BATTLEFIELD_TAPPED',
                    'transformed': args[0] == 'PutCards.BATTLEFIELD_TRANSFORMED'}
        if cls == 'ShuffleIntoLibraryTargetEffect' and len(args) <= 1:
            return {'class': cls, 'optional': bool(args) and self.value('bool', args[0])}
        if cls == 'ExileAllEffect' and len(args) == 1:
            return {'class': cls, 'filter': self.filter(args[0])}
        if cls == 'ExileAttachedEffect' and not args:
            return {'class': cls}
        if cls == 'ExileCardYouChooseTargetOpponentEffect' and len(args) == 1:
            return {'class': cls, 'filter': self.filter(args[0])}
        # `ExileFromZoneTargetEffect(Zone.HAND, [filter, [amount,]] false)`
        if cls == 'ExileFromZoneTargetEffect' and 2 <= len(args) <= 4 and args[0] == 'Zone.HAND' and args[-1] == 'false':
            mid = args[1:-1]
            if len(mid) == 2 and not re.fullmatch(r'\d+', mid[1]):
                raise Unsupported('effect ' + x)
            return {'class': 'ExileFromHandTargetEffect', 'filter': self.filter(mid[0]) if mid else [],
                    'amount': int(mid[1]) if len(mid) == 2 else 1}
        # `ExileFromZoneTargetEffect(Zone.GRAVEYARD, [filter, [amount,]] bool)`
        if cls == 'ExileFromZoneTargetEffect' and 2 <= len(args) <= 4 and args[0] == 'Zone.GRAVEYARD' \
                and args[-1] in ('false', 'true'):
            mid = args[1:-1]
            if len(mid) == 2 and not re.fullmatch(r'\d+', mid[1]):
                raise Unsupported('effect ' + x)
            return {'class': 'ExileFromGraveTargetEffect', 'filter': self.filter(mid[0]) if mid else [],
                    'amount': int(mid[1]) if len(mid) == 2 else 1, 'with_source': args[-1] == 'true'}
        # `RevealLibraryPutIntoHandEffect(amount, filter, zone[, anyOrder])`
        if cls == 'RevealLibraryPutIntoHandEffect' and len(args) in (3, 4) and args[2] in ('Zone.LIBRARY', 'Zone.GRAVEYARD') \
                and (len(args) == 3 or args[3] in ('true', 'false')):
            return {'class': cls, 'amount': self.amount(args[0]), 'filter': self.filter(args[1]),
                    'graveyard': args[2] == 'Zone.GRAVEYARD', 'any_order': len(args) == 3 or args[3] == 'true'}
        if cls in ('ShuffleIntoLibrarySourceEffect', 'ShuffleYourGraveyardIntoLibraryEffect') and not args:
            return {'class': cls}
        if cls == 'CreateTokenAllEffect' and len(args) in (2, 3):
            who = {'TargetController.OPPONENT': 'opponent', 'TargetController.ANY': 'any',
                   'TargetController.EACH_PLAYER': 'any'}.get(args[-1])
            if who is None:
                raise Unsupported('effect ' + x)
            e = self.effect('new CreateTokenEffect(' + ','.join(args[:-1]) + ')')
            return {'class': cls, 'who': who, 'effect': e}
        if cls == 'ExileCardsFromTopOfLibraryTargetEffect' and len(args) == 1:
            return {'class': cls, 'amount': self.amount(args[0])}
        # (to the shared exile, face up)
        if cls == 'ExileCardsFromTopOfLibraryControllerEffect' and (len(args) == 1 or args[1:] in (['false'], ['false', 'false'])):
            return {'class': cls, 'amount': self.amount(args[0])}
        # (into the source's exile zone, face down or not: "the cards exiled with {this}")
        if cls == 'ExileCardsFromTopOfLibraryControllerEffect' and len(args) in (2, 3, 4) and args[1] == 'true' \
                and all(a in ('true', 'false') for a in args[2:]):
            out = {'class': cls, 'amount': self.amount(args[0]), 'unique': True}
            if len(args) > 2 and args[2] == 'true':
                out['face_down'] = True
            return out
        if cls == 'MayExileCardFromHandPlottedEffect' and len(args) == 1:
            return {'class': cls, 'filter': self.filter(args[0])}
        if cls == 'ExileFaceDownTopNLibraryYouMayPlayAsLongAsExiledTargetEffect' and len(args) in (2, 3) \
                and args[0] in ('true', 'false') \
                and args[1] in ('CastManaAdjustment.NONE', 'CastManaAdjustment.AS_THOUGH_ANY_MANA_TYPE',
                                'CastManaAdjustment.AS_THOUGH_ANY_MANA_COLOR'):
            return {'class': 'ExileFaceDownTopNYouMayPlayEffect', 'amount': self.amount(args[2]) if len(args) == 3 else 1,
                    'cast_only': args[0] == 'true', 'any_mana': args[1] != 'CastManaAdjustment.NONE'}
        # (the intervening "if you do" and the card's name only change the text)
        if cls == 'ExileTopCardPlayUntilExileAnotherEffect' and (not args or args in (['true'], ['false'])
                                                                 or (len(args) == 1 and args[0].startswith('"'))):
            return {'class': cls}
        # "return the exiled card(s) to …"
        if cls == 'ReturnFromExileForSourceEffect' and len(args) == 1 \
                and args[0] in ('Zone.HAND', 'Zone.BATTLEFIELD', 'Zone.GRAVEYARD'):
            return {'class': cls, 'zone': args[0][5:].lower()}
        # a text for the target (rule texts come from the facts)
        if cls == 'ExileTargetIfDiesEffect' and len(args) == 1 and re.fullmatch(r'"[^"]*"', args[0]):
            return {'class': cls}
        if cls == 'ReturnFromGraveyardToBattlefieldTargetEffect' and len(args) == 2 and args[1] == 'false':
            return {'class': cls, 'tapped': self.value('bool', args[0])}
        # "… tapped and attacking" (Alesha)
        if cls == 'ReturnFromGraveyardToBattlefieldTargetEffect' and len(args) == 2 and args[1] == 'true':
            return {'class': cls, 'tapped': self.value('bool', args[0]), 'attacking': True}
        # `DiscardEachPlayerEffect(amount, false, who)`
        if cls == 'DiscardEachPlayerEffect' and len(args) == 3 and args[1] == 'false' and args[2] in TARGET_CONTROLLERS:
            return {'class': cls, 'amount': self.amount(args[0]), 'who': TARGET_CONTROLLERS[args[2]]}
        return None

    def library_target(self, expr):
        """`new TargetCardInLibrary([[min,] max,] [filter])` -> filter, min, max"""
        obj = self.new_expr(expr)
        if isinstance(obj, dict) and 'library_target' in obj:
            return obj['library_target']
        # cards that each have different names (Tiamat): the filter keeps out a name already chosen
        if not isinstance(obj, dict) and obj[0] == 'TargetCardWithDifferentNameInLibrary' and len(obj[1]) == 3:
            filt, lo, hi = self.library_target('new TargetCardInLibrary(' + ','.join(obj[1]) + ')')
            return filt + [{'p': 'different_name'}], lo, hi
        if isinstance(obj, dict) or obj[0] != 'TargetCardInLibrary':
            if not isinstance(obj, dict) and (ht := card_handlers.target(self, obj[0], obj[1])) is not None:
                return ht.get('filter', []), ht.get('min', 1), ht.get('max', 1)
            raise Unsupported('library target ' + expr)
        cls, args = obj
        # "any number of": (0, Integer.MAX_VALUE), the engine's 99 (The World Tree's Gods)
        args = ['99' if a.strip() == 'Integer.MAX_VALUE' else a.strip() for a in args]
        ints = [int(a) for a in args if re.fullmatch(r'\d+', a)]
        rest = [a for a in args if not re.fullmatch(r'\d+', a)]
        if len(rest) > 1 or len(ints) > 2:
            raise Unsupported('library target ' + expr)
        filt = self.filter(rest[0]) if rest else []
        lo, hi = (ints * 2)[:2] if len(ints) == 1 else (ints or [1, 1])
        return filt, lo, hi

    def search_library(self, cls, args):
        """The `SearchLibraryPutIn…Effect`s as one `SearchLibraryEffect`"""
        out = {'class': 'SearchLibraryEffect'}
        if cls == 'SearchLibraryPutInGraveyardEffect' and len(args) == 1:
            out.update(filter=[], min=1, max=1, to='GRAVEYARD')
            return out
        if cls == 'SearchLibraryPutInPlayTargetControllerEffect':
            if len(args) == 1:
                args = ['new TargetCardInLibrary(StaticFilters.FILTER_CARD_BASIC_LAND)'] + args
            if len(args) not in (2, 4) or args[1] not in ('true', 'false'):
                raise Unsupported('effect ' + cls)
            out['filter'], out['min'], out['max'] = self.library_target(args[0])
            out.update(to='BATTLEFIELD_TAPPED' if args[1] == 'true' else 'BATTLEFIELD', target_controller=True)
            return out
        if not args or any(a not in ('true', 'false') for a in args[1:]):
            raise Unsupported('effect ' + cls)
        out['filter'], out['min'], out['max'] = self.library_target(args[0])
        flags = [a == 'true' for a in args[1:]]
        if cls == 'SearchLibraryPutInPlayEffect':
            # (target, tapped, textThatCard, optional)
            out['to'] = 'BATTLEFIELD_TAPPED' if flags[:1] == [True] else 'BATTLEFIELD'
            out['optional'] = len(flags) == 3 and flags[2]
        elif cls == 'SearchLibraryPutInHandEffect' and len(flags) in (1, 2):
            out['to'] = 'HAND'
        elif (h := card_handlers.effect(self, cls, args)) is not None:
            # one written by hand in Rust (`SearchLibraryPutInPlayTargetPlayerEffect`)
            return h
        else:
            raise Unsupported('effect ' + cls)
        return out

    def look_library(self, args):
        """`LookLibraryAndPickControllerEffect`'s overloads: (n, pick, picked, looked[, upTo]) takes any cards;
        (n, pick, filter, picked, looked[, optional]) asks first when optional (the default) and is "up to" for more
        than one"""
        args = [a.strip() for a in args]
        out = {'class': 'LookLibraryAndPickControllerEffect'}
        if re.fullmatch(r'\d+', args[0]):
            out['look'] = int(args[0])
        elif args[0] in COUNTS:
            out['look_count'] = COUNTS[args[0]]
        elif args[0] == 'DomainValue.REGULAR':
            # "look at the top X cards, where X is the number of basic land types among lands you control"
            out['look_count'] = 'domain'
        elif args[0] in ('SavedDamageValue.MANY', 'SavedDamageValue.MUCH', 'GetXValue.instance'):
            # (the X a trigger saw, or the X paid: Heroes' Podium's "look at the top X cards")
            out['look_count'] = 'x'
        else:
            # any other `DynamicValue` (Nessian Game Warden's Forests you control)
            v = self.amount(args[0])
            if not isinstance(v, dict):
                raise Unsupported('argument ' + args[0])
            out['look_amount'] = v
        if args[1] == 'Integer.MAX_VALUE' and 'look' in out:
            args[1] = str(out['look'])
        elif args[1] == 'Integer.MAX_VALUE':
            args[1] = '99'
        if not re.fullmatch(r'\d+', args[1]):
            raise Unsupported('argument ' + args[1])
        out['pick'] = int(args[1])
        rest = args[2:]
        puts = [a for a in rest if a.startswith('PutCards.')]
        if len(puts) != 2 or any(p[len('PutCards.'):] not in PUT_CARDS for p in puts):
            raise Unsupported('LookLibraryAndPickControllerEffect(' + ','.join(args) + ')')
        out['picked'], out['looked'] = (p[len('PutCards.'):] for p in puts)
        if rest[0].startswith('PutCards.'):
            # any cards; "up to" when asked
            out['up_to'] = len(rest) == 3 and rest[2] == 'true'
            if len(rest) not in (2, 3):
                raise Unsupported('LookLibraryAndPickControllerEffect(' + ','.join(args) + ')')
        else:
            out['filter'] = self.filter(rest[0])
            out['optional'] = not (len(rest) == 4 and rest[3] == 'false')
            out['up_to'] = out['pick'] > 1
        return out

    def target(self, expr):
        obj = self.new_expr(expr)
        if isinstance(obj, dict):
            return obj
        cls, args = obj
        # a target class the card declares, written in Rust (`Handler::target`, card_handlers.py)
        if (h := card_handlers.target(self, cls, args)) is not None:
            return h
        if cls in PLAYER_TARGETS and not args:
            return {'class': cls}
        # "any number of target players/opponents" / "up to one target player/opponent": `TargetPlayer/TargetOpponent(min, max, false)`
        if cls in ('TargetPlayer', 'TargetOpponent') and len(args) in (2, 3) and re.fullmatch(r'\d+', args[0].strip()) \
                and (re.fullmatch(r'\d+', args[1].strip()) or args[1].strip() == 'Integer.MAX_VALUE') \
                and (len(args) == 2 or args[2].strip() == 'false'):
            lo, hi = int(args[0]), 99 if args[1].strip() == 'Integer.MAX_VALUE' else int(args[1])
            return {'class': cls} if (lo, hi) == (1, 1) else {'class': cls, 'min': lo, 'max': hi}
        # "two target players": `TargetPlayer(2)` (Gleaming Splendor)
        if cls == 'TargetPlayer' and len(args) == 1 and re.fullmatch(r'\d+', args[0].strip()):
            n = int(args[0])
            return {'class': cls} if n == 1 else {'class': cls, 'min': n, 'max': n}
        if cls == 'TargetPlayerOrPlaneswalker' and len(args) == 1 and re.fullmatch(r'\d+', args[0].strip()):
            n = int(args[0])
            return {'class': cls} if n == 1 else {'class': cls, 'min': n, 'max': n}
        if cls == 'TargetAnyTarget' and len(args) == 1 and re.fullmatch(r'\d+', args[0].strip()):
            n = int(args[0])
            return {'class': cls} if n == 1 else {'class': cls, 'min': n, 'max': n}
        if cls == 'TargetAnyTarget' and len(args) in (2, 3) and re.fullmatch(r'\d+', args[0].strip()) \
                and (re.fullmatch(r'\d+', args[1].strip()) or args[1].strip() == 'Integer.MAX_VALUE') \
                and (len(args) == 2 or args[2].strip() == 'false'):
            lo, hi = int(args[0]), 99 if args[1].strip() == 'Integer.MAX_VALUE' else int(args[1])
            return {'class': cls} if (lo, hi) == (1, 1) else {'class': cls, 'min': lo, 'max': hi}
        # `TargetOpponentsChoicePermanent(min, max, filter, false)` (Arena, Diaochan, Echo Chamber, Evangelize, Preacher)
        if cls == 'TargetOpponentsChoicePermanent' and len(args) == 4 \
                and re.fullmatch(r'\d+', args[0].strip()) and re.fullmatch(r'\d+', args[1].strip()) \
                and args[3].strip() == 'false':
            out = {'class': cls, 'filter': self.filter(args[2])}
            lo, hi = int(args[0].strip()), int(args[1].strip())
            if (lo, hi) != (1, 1):
                out['min'], out['max'] = lo, hi
            return out
        # `TargetPlayer(filter)` or `TargetPlayer(1, 1, false, filter)` with a filter that only names the players
        if cls == 'TargetPlayer' and (
                (len(args) == 1 and re.fullmatch(r'[a-z]\w*', args[0].strip()))
                or (len(args) == 4 and [a.strip() for a in args[:3]] == ['1', '1', 'false']
                    and re.fullmatch(r'[a-z]\w*', args[3].strip()))):
            fname = args[-1].strip()
            src = getattr(self, 'source', None) or ''
            if re.search(r'FilterPlayer\s+' + fname + r'\s*=\s*new FilterPlayer\("[^"]*"\);', src) \
                    and not re.search(r'\b' + fname + r'\.add\(', src):
                return {'class': cls}
        # `TargetOpponent(false)`: `notTarget` false, the default
        if cls == 'TargetOpponent' and [a.strip() for a in args] == ['false']:
            return {'class': cls}
        # Consign to Memory: "triggered ability or colorless spell"
        if cls == 'TargetStackObject' and len(args) == 1 and 'ConsignToMemoryPredicate' in str(self.filters.get(args[0].strip())):
            return {'class': 'TargetTriggeredAbilityOrColorlessSpell'}
        # a spell or ability on the stack (`TargetStackObject()` is any)
        # (`TargetActivatedOrTriggeredAbility(filter)` is a `TargetStackObject` of that filter alone: a plain
        # `FilterStackObject` "you control" lets Java choose a spell too, Lithoform Engine's)
        if cls == 'TargetActivatedOrTriggeredAbility' and len(args) == 1:
            return {'class': 'TargetStackObject', 'filter': self.filter(args[0])}
        if cls == 'TargetActivatedAbility' and len(args) <= 1:
            act = [{'p': 'stack_object', 'kind': 'activated'}]
            return {'class': 'TargetStackObject', 'filter': act + (self.filter(args[0]) if args else [])}
        if cls == 'TargetStackObject' and len(args) <= 1:
            return {'class': cls, 'filter': self.filter(args[0]) if args else []}
        # X divided among any number of creatures (one point each at least)
        # a fixed amount over 3 needs no target at all (`amount > 3 ? 0 : 1`: Fight with Fire's 10 damage)
        # (a `DynamicValue` amount needs none either: `super(amount, 0, …)`, Undercity Upheaval's X with no creature)
        def fewest(amount):
            return 1 if isinstance(amount, int) and amount <= 3 else 0
        if cls == 'TargetAnyTargetAmount' and len(args) == 1:
            amount = self.amount(args[0])
            return {'class': 'TargetAnyTarget', 'min': fewest(amount), 'max': 99, 'distribute': amount}
        # (amount, min, max): a fixed amount divided among `min` to `max` targets (Sundering Stroke's 7 among one to
        # three)
        if cls == 'TargetAnyTargetAmount' and len(args) == 3 and all(re.fullmatch(r'\d+', a.strip()) for a in args):
            return {'class': 'TargetAnyTarget', 'min': int(args[1]), 'max': int(args[2]), 'distribute': int(args[0])}
        if cls == 'TargetCreaturePermanentAmount' and len(args) == 1:
            amount = self.amount(args[0])
            return {'class': 'TargetPermanent', 'filter': [dict(CREATURE)], 'min': fewest(amount), 'max': 99,
                    'distribute': amount}
        if cls == 'TargetCreaturePermanentAmount' and len(args) == 2:
            amount = self.amount(args[0])
            return {'class': 'TargetPermanent', 'filter': [dict(CREATURE)] + self.filter(args[1]),
                    'min': fewest(amount), 'max': 99, 'distribute': amount}
        # (amount, min, max, filter): a fixed amount among `min` to `max` creatures of the filter (The Earth Crystal)
        if cls == 'TargetCreaturePermanentAmount' and len(args) == 4 and all(re.fullmatch(r'\d+', a.strip()) for a in args[:3]):
            return {'class': 'TargetPermanent', 'filter': self.filter(args[3]),
                    'min': int(args[1]), 'max': int(args[2]), 'distribute': int(args[0])}
        # (amount, min[, max], filter): a fixed amount among `min` to `max` (the amount) permanents of the filter
        # (Revival of the Ancestors)
        if cls == 'TargetPermanentAmount' and len(args) in (3, 4) and all(re.fullmatch(r'\d+', a.strip()) for a in args[:-1]):
            return {'class': 'TargetPermanent', 'filter': self.filter(args[-1]),
                    'min': int(args[1]), 'max': int(args[2]) if len(args) == 4 else int(args[0]),
                    'distribute': int(args[0])}
        # (amount, min, max): a fixed amount among `min` to `max` creatures (Vivien, Arkbow Ranger)
        if cls == 'TargetCreaturePermanentAmount' and len(args) == 3 and all(re.fullmatch(r'\d+', a.strip()) for a in args):
            return {'class': 'TargetPermanent', 'filter': [dict(CREATURE)],
                    'min': int(args[1]), 'max': int(args[2]), 'distribute': int(args[0])}
        # a fixed amount divided among any number of creatures and/or planeswalkers (Chandra, Flameshaper)
        if cls == 'TargetCreatureOrPlaneswalkerAmount' and len(args) == 1:
            amount = self.amount(args[0])
            return {'class': 'TargetPermanent', 'filter': [{'p': 'or', 'xs': [CREATURE, type_pred('PLANESWALKER')]}],
                    'min': fewest(amount), 'max': 99, 'distribute': amount}
        # X divided among creatures and/or planeswalkers of the filter (Dragonlord Atarka)
        if cls == 'TargetCreatureOrPlaneswalkerAmount' and len(args) == 2:
            amount = self.amount(args[0])
            return {'class': 'TargetPermanent', 'filter': self.filter(args[1]), 'min': fewest(amount),
                    'max': amount if isinstance(amount, int) else 99, 'distribute': amount}
        if cls == 'TargetPermanentOrSuspendedCard' and len(args) == 0:
            return {'class': 'TargetPermanentOrSuspendedCard', 'perm_filter': [], 'card_filter': []}
        if cls == 'TargetPermanentOrSuspendedCard' and len(args) == 2 and args[1].strip() in ('true', 'false'):
            raw = self.filters.get(args[0].strip())
            if isinstance(raw, PermanentOrSuspendedFilter):
                return {'class': 'TargetPermanentOrSuspendedCard', 'perm_filter': raw.permanent,
                        'card_filter': raw.card}
            f = self.filter(args[0])
            return {'class': 'TargetPermanentOrSuspendedCard', 'perm_filter': f, 'card_filter': []}
        if cls == 'TargetPermanentOrSuspendedCard' and len(args) == 1:
            return {'class': 'TargetPermanentOrSuspendedCard', 'perm_filter': self.filter(args[0]), 'card_filter': []}
        if cls == 'TargetCreatureOrPlayer':
            a = [x.strip() for x in args if x.strip()]
            if not a:
                return {'class': 'TargetAnyTarget'}
            if len(a) == 2 and all(re.fullmatch(r'\d+', x) for x in a):
                return {'class': 'TargetAnyTarget', 'min': int(a[0]), 'max': int(a[1])}
        if cls == 'TargetPermanentOrPlayer' and len(args) == 4 and self.filters.get(args[2].strip()) == ANY_TARGET_NOT_FIRST \
                and re.fullmatch(r'\d+', args[0].strip()) and re.fullmatch(r'\d+', args[1].strip()) and args[3].strip() == 'false':
            return {'class': 'TargetAnyTarget', 'min': int(args[0]), 'max': int(args[1]), 'not_first': True}
        if cls == 'TargetPermanentOrPlayer' and len(args) == 1 and self.filters.get(args[0].strip()) is ANY_TARGET_PLAIN:
            return {'class': 'TargetAnyTarget'}
        if cls == 'TargetPermanentOrPlayer' and len(args) == 1 and self.filters.get(args[0].strip()) == ANY_TARGET_NOT_FIRST:
            return {'class': 'TargetAnyTarget', 'not_first': True}
        # `TargetPermanentOrPlayer()`: any permanent or player (`FilterPermanentOrPlayer()`, Skyship Plunderer)
        if cls == 'TargetPermanentOrPlayer' and not [a for a in args if a.strip()]:
            return {'class': cls, 'filter': []}
        # a permanent of a filter or a player: `(filter)` or `(1, 1, filter, false)`
        if cls == 'TargetPermanentOrPlayer' and (len(args) == 1 or len(args) == 4 and [a.strip() for a in args[:2] + args[3:]] == ['1', '1', 'false']) \
                and isinstance(f := self.filters.get(args[-1 if len(args) == 1 else 2].strip()), PermanentOrPlayerFilter):
            out = {'class': cls, 'filter': [dict(p) for p in f.permanent]}
            if f.opponents:
                out['opponents'] = True
            return out
        # `TargetPermanentOrPlayer()`: any permanent or any player (Maulfist Revolutionary)
        if cls == 'TargetPermanentOrPlayer' and not [a for a in args if a.strip()]:
            return {'class': cls, 'filter': []}
        if cls == 'TargetPermanentOrPlayer' and len(args) == 1 and self.filters.get(args[0].strip()) == ANY_OTHER_TARGET:
            return {'class': 'TargetAnyTarget', 'another': True}
        if cls == 'TargetSpellOrPermanent' and [a.strip() for a in args[:2] + args[3:]] == ['1', '1', 'false'] \
                and self.filters.get(args[2].strip()) is SPELL_OR_CREATURE:
            return {'class': cls, 'filter': [dict(CREATURE)]}
        # `TargetSpellOrPermanent()`, `(filter)`, `(min, max)`, `(min, max, filter, false)`
        if cls == 'TargetSpellOrPermanent':
            a = [x.strip() for x in args]
            if a and a[-1] == 'false' and len(a) == 4:
                a = a[:-1]
            counts = [int(x) for x in a if re.fullmatch(r'\d+', x)]
            rest = [x for x in a if not re.fullmatch(r'\d+', x)]
            if len(counts) not in (0, 2) or len(rest) > 1 or (counts and a[:2] != [str(c) for c in counts]):
                raise Unsupported('target ' + expr)
            out = {'class': cls, 'filter': []}
            if rest:
                f = self.filters.get(rest[0])
                if not isinstance(f, SpellOrPermanentFilter):
                    raise Unsupported('target ' + expr)
                out['filter'] = f.permanent
                if f.spell:
                    out['spell_filter'] = f.spell
            if counts and counts != [1, 1]:
                out['min'], out['max'] = counts
            return out
        if cls == 'TargetAnyTarget' and len(args) == 2 and all(re.fullmatch(r'\d+', a.strip()) for a in args):
            return {'class': cls, 'min': int(args[0]), 'max': int(args[1])}
        # "up to N target cards from target player's graveyard" (Gaea's Blessing): cards that player owns, the
        # ability's first target (`TargetCardInTargetPlayersGraveyard(n)`; its predicate is a handler)
        # (any number: `Integer.MAX_VALUE`, Loaming Shaman; the player another target than the first: Rite of
        # Renewal's `(4, 1)`, which the handler's predicate doesn't read)
        if cls == 'TargetCardInTargetPlayersGraveyard' and len(args) in (1, 2) \
                and re.fullmatch(r'\d+|Integer\.MAX_VALUE', args[0].strip()) \
                and (len(args) == 1 or re.fullmatch(r'\d+', args[1].strip())):
            return {'class': 'TargetCardInGraveyard', 'min': 0,
                    'max': 99 if args[0].strip() == 'Integer.MAX_VALUE' else int(args[0]),
                    'filter': [{'p': 'card', 'handler': 'TargetCardInTargetPlayersGraveyard'}]}
        # "up to three other target creatures from the battlefield and/or creature cards from graveyards" (Angel of
        # Serenity): graveyard cards of the first filter, then permanents of the second (no spells: the default spell
        # filter, mana value less than -1, matches none)
        if cls == 'TargetCardInGraveyardBattlefieldOrStack' and len(args) == 4 \
                and all(re.fullmatch(r'\d+', a.strip()) for a in args[:2]):
            return {'class': 'TargetCardInGraveyard', 'min': int(args[0]), 'max': int(args[1]),
                    'filter': self.filter(args[2]), 'permanents': self.filter(args[3])}
        # "target instant or sorcery card from your graveyard or exiled card with flashback you own" (Sorceress's
        # Schemes): your graveyard's cards of the first filter, then exiled cards of the second
        if cls == 'TargetCardInYourGraveyardOrExile' and len(args) == 2:
            return {'class': 'TargetCardInGraveyard', 'filter': [{'p': 'owner', 'who': 'you'}] + self.filter(args[0]),
                    'exiled': [{'p': 'owner', 'who': 'you'}] + self.filter(args[1])}
        if cls not in TARGET_CLASSES:
            raise Unsupported('target ' + expr)
        kind, preds = TARGET_CLASSES[cls]
        out = {'class': kind, 'filter': [dict(p) for p in preds]}
        # "any number of": (0, Integer.MAX_VALUE), the engine's 99
        if len(args) >= 2 and re.fullmatch(r'\d+', args[0].strip()) and args[1].strip() == 'Integer.MAX_VALUE':
            args = [args[0], '99'] + args[2:]
        ints = [int(a) for a in args if re.fullmatch(r'\d+', a.strip())]
        rest = [a for a in args if not re.fullmatch(r'\d+', a.strip())]
        if rest and rest[-1].strip() == 'false':
            rest = rest[:-1]
        # `allFromOneOpponent`: the cards all from one opponent's graveyard (Deadeye Tracker)
        one_opponent = cls == 'TargetCardInOpponentsGraveyard' and len(rest) == 2 and rest[-1].strip() == 'true'
        if one_opponent:
            rest = rest[:-1]
        if len(rest) > 1:
            raise Unsupported('target ' + expr)
        if rest:
            # a card in your (an opponent's) graveyard stays one, whatever the filter
            keep = preds if cls in ('TargetCardInYourGraveyard', 'TargetCardInOpponentsGraveyard') else []
            out['filter'] = [dict(p) for p in keep] + self.filter(rest[0])
        if kind == 'TargetSpell':
            # "up to one target spell": `TargetSpell(0, 1, filter)`
            if len(ints) == 2 and ints[0] <= ints[1] and len(args) == 3:
                out['min'], out['max'] = ints
            elif ints:
                raise Unsupported('target ' + expr)
        elif len(ints) == 1:
            out['min'] = out['max'] = ints[0]
        elif len(ints) == 2:
            out['min'], out['max'] = ints
        elif ints:
            raise Unsupported('target ' + expr)
        if cls == 'TargetCardInASingleGraveyard' or one_opponent:
            out['single'] = True
        return out

    def ability(self, expr):
        if (m := re.fullmatch(r'(.*)\.withTargetPointerSet\((true|false)\)', expr.strip(), re.S)):
            a = self.ability(m.group(1))
            a['set_target_pointer'] = m.group(2) == 'true'
            return a
        if re.fullmatch(r'PartnerVariantType\.\w+\.makeAbility\(\)', expr.strip()):
            return {'class': 'PartnerAbility', 'java': 'PartnerVariantAbility'}
        # a card's own activated ability class that is only a sorcery-speed one (Undercity Necrolisk's, there for its
        # rule text's order)
        if (m := re.fullmatch(r'new (\w+)\((.*)\)', expr.strip(), re.S)) and balanced(expr.strip()) \
                and re.search(r'class ' + m.group(1) + r' extends ActivatedAbilityImpl \{\s*' + m.group(1)
                              + r'\(Zone zone, Effect effect, Cost cost\) \{\s*super\(zone, effect, cost\);\s*'
                              r'timing = TimingRule\.SORCERY;\s*\}', getattr(self, 'source', None) or ''):
            a = self.ability('new ActivateAsSorceryActivatedAbility(' + m.group(2) + ')')
            a['java'] = m.group(1)
            return a
        # LieutenantAbility chained with `.addLieutenantEffect(effect, text)` (Thunderfoot Baloth)
        lt_expr = self.strip_setters(expr.strip())
        if re.fullmatch(r'new LieutenantAbility\(.*\)\.addLieutenantEffect\(.*\)', lt_expr, re.S):
            m_add = re.search(r'\.addLieutenantEffect\(', lt_expr)
            if m_add and balanced(lt_expr[:m_add.start()]):
                a = self.ability(lt_expr[:m_add.start()])
                rest = lt_expr[m_add.end():-1]
                r_args = split_args(rest)
                if len(r_args) in (1, 2):
                    a['effects'].append({
                        'class': 'ConditionalContinuousEffect',
                        'effect': self.effect(r_args[0].strip()),
                        'condition': {'c': 'control_commander'},
                    })
                    return a
        # hideaway N: an enters trigger exiling one of the top N in the source's exile zone (`HideawayAbility`)
        if (m := re.fullmatch(r'new HideawayAbility\(this,\s*(\d+)\)', expr.strip())):
            a = self.ability('new EntersBattlefieldTriggeredAbility(new HideawayExileEffect(%s))' % m.group(1))
            a['java'] = 'HideawayAbility'
            return a
        # Max speed — …: the ability while its controller's speed is 4 (`MaxSpeedAbility`): a triggered one with that as
        # its trigger condition, a static one's effects conditional on it, an activated or mana one gained while it is
        m = re.fullmatch(r'new MaxSpeedAbility\((.*)\)', canonical(self.strip_setters(expr)), re.S)
        if m and balanced(canonical(self.strip_setters(expr))):
            gate = {'c': 'max_speed'}
            inner = self.strip_setters(m.group(1).strip())
            v = self.vars.get(inner)
            if isinstance(v, dict) and v.get('class', '').endswith('Effect') \
                    or (n := re.match(r'new (\w+)', inner)) and not n.group(1).endswith('Ability'):
                a = self.ability('new SimpleStaticAbility(' + inner + ')')
            else:
                a = dict(self.ability(inner))
            if a.get('class') == 'TriggeredAbility':
                if a.get('trigger_condition'):
                    a['trigger_condition'] = {'c': 'and', 'xs': [a['trigger_condition'], gate]}
                else:
                    a['trigger_condition'] = gate
                a['java'] = 'MaxSpeedAbility'
                a['max_speed'] = True
                return a
            if a.get('class') == 'SimpleStaticAbility' and a.get('effects') and not a.get('cost') \
                    and a.get('zone', 'BATTLEFIELD') == 'BATTLEFIELD':
                effects = []
                for e in a['effects']:
                    if e.get('class') in ('SpellsCostReductionControllerEffect',) and not e.get('condition'):
                        effects.append(dict(e, condition=gate))
                    else:
                        effects.append({'class': 'ConditionalContinuousEffect', 'effect': e, 'condition': gate})
                return {'class': 'SimpleStaticAbility', 'java': 'MaxSpeedAbility', 'effects': effects}
            # from the graveyard (`Duration.WhileInGraveyard`): only while the speed is 4
            if a.get('class') == 'GraveyardActivatedAbility':
                a['condition'] = {'c': 'and', 'xs': [a['condition'], gate]} if a.get('condition') else gate
                a['java'] = 'MaxSpeedAbility'
                a['max_speed'] = True
                return a
            if a.get('class') in ('SimpleActivatedAbility', 'ActivateAsSorceryActivatedAbility', 'DynamicManaAbility',
                                  'SimpleManaAbility', 'ColoredManaAbility', 'ColorlessManaAbility'):
                a.pop('java', None)
                return {'class': 'SimpleStaticAbility', 'java': 'MaxSpeedAbility', 'max_speed_grant': True,
                        'effects': [{'class': 'ConditionalContinuousEffect', 'condition': gate,
                                     'effect': {'class': 'GainAbilitySourceEffect', 'ability': a,
                                                'duration': 'WhileOnBattlefield'}}]}
            raise Unsupported('max speed ability ' + a.get('class', ''))
        # STATION N+: while it has N or more charge counters, the level's abilities (and, `withPT`, it's an
        # artifact creature with that power and toughness; `StationLevelAbility`); one static of conditional effects
        m = re.fullmatch(r'new StationLevelAbility\((\d+)\)((?:\..*)?)', canonical(expr.strip()), re.S)
        if m:
            gate = {'c': 'source_counter', 'name': 'charge', 'n': int(m.group(1))}
            rest, keywords, effects, pt = re.sub(r'\.addHint\([\w.]+\)$', '', m.group(2)), [], [], None  # (a hint is only shown)
            while rest:
                c = re.match(r'\.(withLevelAbility|withPT)\(', rest)
                if not c:
                    raise Unsupported('station level ' + rest)
                depth, quoted, end = 0, False, None
                for i, ch in enumerate(rest[c.end() - 1:], c.end() - 1):
                    if ch == '"':
                        quoted = not quoted
                    elif not quoted and ch == '(':
                        depth += 1
                    elif not quoted and ch == ')':
                        depth -= 1
                        if depth == 0:
                            end = i
                            break
                inner, rest = rest[c.end():end], rest[end + 1:]
                if c.group(1) == 'withPT':
                    p, t = split_args(inner)
                    pt = (int(p.strip()), int(t.strip()))
                    continue
                a = self.ability(inner)
                # a triggered level ability alone (Dawnsire): the trigger, only while it has the counters
                if a.get('class') == 'TriggeredAbility' and not a.get('trigger_condition') and not rest \
                        and not keywords and not effects and pt is None:
                    a = dict(a, trigger_condition=gate, java='StationLevelAbility', station=True)
                    return a
                if a.get('class') == 'SimpleStaticAbility' and a.get('effects') and not a.get('cost') \
                        and all(e.get('class') in ANCHOR_STATICS for e in a['effects']):
                    effects += a['effects']
                elif a.get('class') in KEYWORDS and len(a) == 1:
                    keywords.append(a)
                elif a.get('class') in ('SimpleActivatedAbility', 'ActivateAsSorceryActivatedAbility',
                                        'DynamicManaAbility') and not rest and not keywords and not effects \
                        and pt is None:
                    # an activated level ability alone (Evendo, Waking Haven; Susur Secundi): gained while it has
                    # the counters, its rule the level's text after "STATION N+<br>" (`in_java_order`)
                    a.pop('java', None)
                    return {'class': 'SimpleStaticAbility', 'java': 'StationLevelAbility', 'station_grant': True,
                            'effects': [{'class': 'ConditionalContinuousEffect', 'condition': gate,
                                         'effect': {'class': 'GainAbilitySourceEffect', 'ability': a,
                                                    'duration': 'WhileOnBattlefield'}}]}
                elif a.get('class') in ('SimpleActivatedAbility', 'ActivateAsSorceryActivatedAbility',
                                        'DynamicManaAbility', 'TriggeredAbility', 'SimpleStaticAbility'):
                    a.pop('java', None)
                    effects.append({'class': 'GainAbilitySourceEffect', 'ability': a,
                                    'duration': 'WhileOnBattlefield'})
                else:
                    raise Unsupported('station level ability ' + inner)
            out = []
            if pt:
                out.append({'class': 'BecomesCreatureSourceEffect', 'retain': True, 'duration': 'WhileOnBattlefield',
                            'token': {'name': '', 'types': ['CREATURE'], 'subtypes': [], 'colors': [],
                                      'power': pt[0], 'toughness': pt[1], 'abilities': keywords}})
            else:
                effects = [{'class': 'GainAbilitySourceEffect', 'ability': k, 'duration': 'WhileOnBattlefield'}
                           for k in keywords] + effects
            out += effects
            res = {'class': 'SimpleStaticAbility', 'java': 'StationLevelAbility',
                   'effects': [{'class': 'ConditionalContinuousEffect', 'effect': e, 'condition': gate} for e in out]}
            if any(e.get('class') == 'GainAbilitySourceEffect'
                   and e.get('ability', {}).get('class') not in KEYWORDS for e in out):
                res['station_grant'] = True
            return res
        # an anchor word ("&bull Khans &mdash; …", `GainAnchorWordAbilitySourceEffect`): the ability while that mode
        # was chosen as it entered; a triggered one with the choice as an intervening "if" (it never changes), a
        # static one's effects conditional on it
        m = re.fullmatch(r'new SimpleStaticAbility\(new GainAnchorWordAbilitySourceEffect\((.*)\)\)',
                         canonical(self.strip_setters(expr)), re.S)
        if m and len(a := split_args(m.group(1))) == 2 and re.fullmatch(r'ModeChoice\.\w+', a[1].strip()):
            cond = {'c': 'mode_chosen', 'mode': mode_choice(a[1])}
            inner = a[0].strip()
            v = self.vars.get(inner)
            if isinstance(v, dict) and v.get('class', '').endswith('Effect') \
                    or (n := re.match(r'new (\w+)', inner)) and not n.group(1).endswith('Ability') \
                    or re.fullmatch(r'\w+\.\w+\(\)', inner):
                got = self.ability('new SimpleStaticAbility(' + inner + ')')
            else:
                got = dict(self.ability(inner))
            if got.get('class') == 'TriggeredAbility':
                got['condition'] = {'c': 'and', 'xs': [got['condition'], cond]} if got.get('condition') else cond
            elif got.get('class') == 'SimpleStaticAbility' and got.get('effects') and all(
                    e.get('class') in ANCHOR_STATICS for e in got['effects']):
                got['effects'] = [{'class': 'ConditionalContinuousEffect', 'effect': e, 'condition': cond}
                                  for e in got['effects']]
            else:
                raise Unsupported('anchor word ability ' + got.get('class', ''))
            got['java'] = 'SimpleStaticAbility'
            got['anchor'] = True
            return got
        # kicker with a sacrifice ("Kicker—Sacrifice an artifact or creature"): no mana, the cost paid with the
        # spell's other additional costs
        m = re.fullmatch(r'new KickerAbility\((new (?:SacrificeTargetCost|ReturnToHandChosenControlledPermanentCost)\(.*\))\)',
                         canonical(self.strip_setters(expr)), re.S)
        if m and balanced(m.group(1)):
            c = self.cost(m.group(1))
            if c.get('class') in ('SacrificeTargetCost', 'ReturnToHandChosenControlledPermanentCost'):
                return {'class': 'KickerAbility', 'java': 'KickerAbility', 'cost': '', 'costs': [c]}
        # protection from one or more colors
        m = re.fullmatch(r'ProtectionAbility\.from\((ObjectColor\.(?:WHITE|BLUE|BLACK|RED|GREEN)(?:,ObjectColor\.\w+)*)\)', canonical(expr.strip()))
        if m and all(c.split('.')[1] in COLORS for c in m.group(1).split(',')):
            cs = [{'p': 'color', 'c': COLORS[c.split('.')[1]]} for c in m.group(1).split(',')]
            return {'class': 'ProtectionAbility', 'filter': cs if len(cs) == 1 else [{'p': 'or', 'xs': cs}]}
        # "once during each of your turns, you may cast a <filter> spell from your graveyard": a static (its rule
        # text from the facts)
        m = re.fullmatch(r'new CastFromGraveyardOnceDuringEachOfYourTurnAbility\(([^,()]+)\)', canonical(self.strip_setters(expr)))
        if m:
            return {'class': 'SimpleStaticAbility', 'java': 'CastFromGraveyardOnceDuringEachOfYourTurnAbility',
                    'effects': [{'class': 'CastFromGraveyardOnceEffect', 'filter': self.filter(m.group(1))}]}
        # "this or another" whose filter the source must match too (Basri's Lieutenant)
        m = re.fullmatch(r'(new DiesThisOrAnotherTriggeredAbility\(.*\))\.setApplyFilterOnSource\(true\)',
                         canonical(self.strip_setters(expr)), re.S)
        if m and balanced(m.group(1)):
            a = self.ability(m.group(1))
            if a.get('on', {}).get('this_unfiltered'):
                a['on']['this_unfiltered'] = False
                return a
        # a legendary instant or sorcery: a static working in every zone, its check effect a handler
        if re.fullmatch(r'new LegendarySpellAbility\((?:true|false)?\)', canonical(self.strip_setters(expr))):
            a = self.ability('new SimpleStaticAbility(Zone.ALL,new LegendarySpellAbilityCheckEffect())')
            a['java'] = 'LegendarySpellAbility'
            return a
        # an evasion static is a static
        m = re.fullmatch(r'new SimpleEvasionAbility\((.*)\)', expr.strip(), re.S)
        if m:
            a = self.ability('new SimpleStaticAbility(' + m.group(1) + ')')
            a['java'] = 'SimpleEvasionAbility'
            return a
        # enters with an effect if …: the overload with "optional" second
        m = re.fullmatch(r'new EntersBattlefieldAbility\((.*)\)', expr.strip(), re.S)
        if m and len(a := split_args(m.group(1))) == 5 and a[1].strip() == 'false':
            return self.ability('new EntersBattlefieldAbility(' + ','.join([a[0]] + a[2:]) + ')')
        # "Sacrifice this: …" usable from anywhere (`Zone.ALL`, Whisperwood Elemental): only on the battlefield, where
        # it can be sacrificed
        m = re.fullmatch(r'new SimpleActivatedAbility\(Zone\.ALL,(.*)\)', canonical(expr.strip()), re.S)
        if m and len(a := split_args(m.group(1))) == 2 and a[1].strip() == 'new SacrificeSourceCost()':
            return self.ability('new SimpleActivatedAbility(' + m.group(1) + ')')
        # the overload with its zone first: the battlefield's is the two-argument one
        m = re.fullmatch(r'new ActivateAsSorceryActivatedAbility\(Zone\.BATTLEFIELD,(.*)\)', expr.strip(), re.S)
        if m and len(split_args(m.group(1))) == 2:
            return self.ability('new ActivateAsSorceryActivatedAbility(' + m.group(1) + ')')
        # `….withInterveningIf(condition)`: the "if" of a triggered ability
        m = re.fullmatch(r'(.*\))\s*\.withInterveningIf\((\w+(?:\.[A-Z_a-z]\w*)?|new \w+Condition\([^()]*\))\)', self.strip_setters(expr), re.S)
        if m:
            a = self.ability(m.group(1))
            # Old-Growth Troll "if it was a creature": the Aura it returns as doesn't die
            if m.group(2) == 'OldGrowthTrollCondition.instance' and a.get('on') == {'e': 'dies'}:
                a['on'] = {'e': 'dies_if_creature'}
                return a
            a['condition'] = self.value('condition', m.group(2))
            return a
        # exhaust's `….setCondition(condition)`: "activate only if" (Bitter Work's "during your turn")
        m = re.fullmatch(r'(new ExhaustAbility\(.*\))\s*\.setCondition\((\w+(?:\.[A-Z_a-z]\w*)?)\)', self.strip_setters(expr), re.S)
        if m:
            a = self.ability(m.group(1))
            if a.get('class') != 'ExhaustAbility' or a.get('condition'):
                raise Unsupported('ExhaustAbility condition ' + m.group(2))
            a['condition'] = self.value('condition', m.group(2))
            return a
        # `new SimpleActivatedAbility(…).setCondition(condition)`: "activate only if", as
        # `ActivateIfConditionActivatedAbility` (Seven of Nine's "{6}{U}: … if you control seven or more …")
        m = re.fullmatch(r'(new SimpleActivatedAbility\(.*\))\s*\.setCondition\((\w+(?:\.[A-Z_a-z]\w*)?)\)', self.strip_setters(expr), re.S)
        if m:
            a = self.ability(m.group(1))
            if a.get('class') != 'SimpleActivatedAbility' or a.get('modes') or a.get('min_x') or a.get('cant_be_copied') \
                    or set(a) - {'class', 'java', 'effects', 'cost', 'targets', 'rule'}:
                raise Unsupported('SimpleActivatedAbility condition ' + m.group(2))
            a['java'] = a.get('java', 'SimpleActivatedAbility')
            a['class'] = 'LimitedTimesPerTurnActivatedAbility'
            a['limit'] = 4294967295
            a['condition'] = self.value('condition', m.group(2))
            return a
        # `….withTriggerCondition(condition)`: checked only as it triggers
        m = re.fullmatch(r'(.*\))\s*\.withTriggerCondition\((\w+(?:\.[A-Z_a-z]\w*)?|new \w+Condition\([^()]*\))\)', self.strip_setters(expr), re.S)
        if m:
            a = self.ability(m.group(1))
            a['trigger_condition'] = self.value('condition', m.group(2))
            return a
        # `….setTriggersLimitEachTurn(1)`
        m = re.fullmatch(r'(.*\))\s*\.setTriggersLimitEachTurn\((\d+)\)', self.strip_setters(expr), re.S)
        # "whenever one or more … you control enter … only once each turn": the first to enter each turn triggers it,
        # alone or in a batch
        if m and m.group(2) == '1' \
                and (o := re.fullmatch(r'new EntersBattlefieldOneOrMoreTriggeredAbility\((.*)\)', m.group(1).strip(), re.S)):
            args = split_args(o.group(1))
            if len(args) == 3 and args[2].strip() == 'TargetController.YOU':
                a = triggered({'class': 'EntersBattlefieldAllTriggeredAbility',
                               'java': 'EntersBattlefieldOneOrMoreTriggeredAbility',
                               'effects': [self.effect(args[0])], 'filter': self.filter(args[1]) + [YOU],
                               'optional': False, 'set_target_pointer': False})
                a['limit_per_turn'] = 1
                a['on']['batch'] = True
                return a
        if m:
            a = self.ability(m.group(1))
            if a.get('class') != 'TriggeredAbility':
                raise Unsupported('a trigger limit on ' + a.get('class', '?'))
            a['limit_per_turn'] = int(m.group(2))
            return a
        # `….setDoOnlyOnceEachTurn(true)`: a "may" trigger that, once its controller said yes, doesn't trigger again
        # that turn (Java makes it optional, unless a `DoIfCostPaid` asks)
        m = re.fullmatch(r'(.*\))\s*\.setDoOnlyOnceEachTurn\(true\)', self.strip_setters(expr), re.S)
        if m:
            a = self.ability(m.group(1))
            if a.get('class') != 'TriggeredAbility':
                raise Unsupported('do only once each turn on ' + a.get('class', '?'))
            # an optional `DoIfCostPaid` asks instead, and paying it is what counts as done (Irreverent Gremlin)
            paid = [e for e in a.get('effects', []) if e.get('class') == 'DoIfCostPaid']
            if paid and (len(paid) != len(a.get('effects', [])) or a.get('optional')
                         or not all(e.get('optional', True) for e in paid)):
                raise Unsupported('do only once each turn on ' + a.get('class', '?'))
            if not paid:
                a['optional'] = True
            a['once_each_turn'] = True
            return a
        # `….setTiming(TimingRule.SORCERY)` on an ability from the graveyard
        m = re.fullmatch(r'(.*\))\s*\.setTiming\(TimingRule\.SORCERY\)', self.strip_setters(expr), re.S)
        if m and balanced(m.group(1)):
            a = self.ability(m.group(1))
            if a.get('class') == 'SimpleActivatedAbility':
                a['class'] = 'ActivateAsSorceryActivatedAbility'
                return a
            if a.get('class') not in ('GraveyardActivatedAbility', 'LimitedTimesPerTurnActivatedAbility'):
                raise Unsupported('sorcery timing on ' + a.get('class', '?'))
            a['sorcery'] = True
            return a
        obj = self.new_expr(expr)
        if isinstance(obj, dict):
            return obj
        cls, args = obj
        if cls in KEYWORDS and not args:
            return {'class': cls}
        if cls == 'AlternativeCostSourceAbility':
            if len(args) == 1:
                try:
                    costs, condition = [self.cost(args[0])], None
                except Unsupported:
                    costs, condition = [], self.condition(args[0])
            elif len(args) in (2, 3) and (len(args) == 2 or args[2].strip() == 'null'
                                           or args[2].strip().startswith('"')):
                costs = [] if args[0].strip() == 'null' else [self.cost(args[0])]
                condition = None if args[1].strip() == 'null' else self.condition(args[1])
            else:
                raise Unsupported('ability ' + cls)
            return {'class': cls, 'java': cls, 'costs': costs, 'condition': condition}
        # companion: a special action from outside the game (the sideboard's companion), which games without one
        # never offer (`CompanionAbility.canActivate`); its condition is only checked as the deck is built
        if cls == 'CompanionAbility' and len(args) == 1:
            return {'class': cls}
        # hexproof from a color, monocolored or multicolored, each color
        if (m := re.fullmatch(r'HexproofFrom(White|Blue|Black|Red|Green|Monocolored|Multicolored|EachColor|Planeswalkers|Instants)Ability', cls)) \
                and not args:
            return {'class': 'HexproofFromAbility', 'java': cls, 'from': {'EachColor': 'each_color'}.get(m.group(1), m.group(1).lower())}
        # `new CantBeBlockedSourceAbility("{this} can't be blocked")`: its text only (rule texts come from the facts)
        if cls == 'CantBeBlockedSourceAbility' and len(args) == 1 and re.fullmatch(r'"[^"]*"', args[0].strip()):
            return {'class': cls}
        # `SimpleActivatedAbility(Zone.BATTLEFIELD, effect, cost)`: the same as without the zone (Glaring Spotlight)
        if cls == 'ActivateOnlyByOpponentActivatedAbility' and len(args) == 3 and args[0].strip() == 'Zone.BATTLEFIELD':
            out = self.ability('new SimpleActivatedAbility(' + args[1] + ', ' + args[2] + ')')
            out['java'] = cls
            out['may_activate'] = 'OPPONENT'
            return out
        if cls == 'SimpleActivatedAbility' and len(args) == 3 and args[0].strip() == 'Zone.BATTLEFIELD':
            return self.ability('new SimpleActivatedAbility(' + args[1] + ', ' + args[2] + ')')
        # "{cost}: …" from your graveyard, at any time
        if cls == 'SimpleActivatedAbility' and len(args) == 3 and args[0].strip() == 'Zone.GRAVEYARD':
            return {'class': 'GraveyardActivatedAbility', 'java': cls, 'effects': [self.effect(args[1])],
                    'cost': [self.cost(args[2])]}
        # "{cost}, Discard this card: …" from your hand: a channel ability (its discard cost is added after; a hand
        # ability without one is left out, `hand_abilities_discard`)
        if cls == 'SimpleActivatedAbility' and len(args) == 3 and args[0].strip() == 'Zone.HAND':
            return {'class': 'ChannelAbility', 'java': cls, 'effects': [self.effect(args[1])],
                    'cost': [self.cost(args[2])], 'hand_activated': True}
        # "{cost}: … Activate only as a sorcery", from your graveyard
        if cls == 'ActivateAsSorceryActivatedAbility' and len(args) == 3 and args[0].strip() == 'Zone.GRAVEYARD':
            return {'class': 'GraveyardActivatedAbility', 'java': cls, 'effects': [self.effect(args[1])],
                    'cost': [self.cost(args[2])], 'sorcery': True}
        # unearth: as a sorcery, from your graveyard
        if cls == 'UnearthAbility' and len(args) == 1:
            return {'class': 'GraveyardActivatedAbility', 'java': cls, 'effects': [{'class': 'UnearthEffect'}],
                    'cost': [self.cost(args[0])], 'sorcery': True}
        # "{cost}: … Activate only if …", from your graveyard
        if cls == 'ActivateIfConditionActivatedAbility' and len(args) == 4 and args[0].strip() == 'Zone.GRAVEYARD':
            return {'class': 'GraveyardActivatedAbility', 'java': cls, 'effects': [self.effect(args[1])],
                    'cost': [self.cost(args[2])], 'condition': self.condition(args[3])}
        if cls == 'ActivateIfConditionActivatedAbility' and len(args) == 4 and args[0].strip() == 'Zone.HAND':
            return {'class': 'ChannelAbility', 'java': cls, 'effects': [self.effect(args[1])],
                    'cost': [self.cost(args[2])], 'condition': self.condition(args[3])}
        if cls == 'ActivateIfConditionActivatedAbility' and len(args) == 4 and args[0].strip() == 'Zone.ALL' \
                and (cm := re.fullmatch(r'(\w+)\.instance', args[3].strip())) and getattr(self, 'source', None):
            eb = re.search(r'enum\s+' + re.escape(cm.group(1)) + r'\s+implements\s+Condition\s*\{([\s\S]*?)\n\}', self.source)
            if eb and 'zones.contains(game.getState().getZone(source.getSourceId()))' in re.sub(r'\s+', '', eb.group(1)):
                zm = re.search(r'Arrays\.asList\(([^)]+)\)', eb.group(1))
                if zm:
                    zs = [z.strip().split('.')[-1] for z in zm.group(1).split(',') if z.strip().startswith('Zone.')]
                    if zs and all(z in ('BATTLEFIELD', 'GRAVEYARD', 'EXILED') for z in zs):
                        return {'class': 'GraveyardActivatedAbility', 'java': cls, 'effects': [self.effect(args[1])],
                                'cost': [self.cost(args[2])], 'zones': zs}
        # "{cost}: … Activate only if …" (a Case's solved ability): any number of times, while the condition holds
        if cls == 'ActivateIfConditionActivatedAbility' and len(args) == 4 and args[0].strip() == 'Zone.BATTLEFIELD':
            return {'class': 'LimitedTimesPerTurnActivatedAbility', 'java': cls, 'effects': [self.effect(args[1])],
                    'cost': [self.cost(args[2])], 'limit': 4294967295, 'condition': self.condition(args[3])}
        if cls == 'ActivateIfConditionActivatedAbility' and len(args) == 3:
            return {'class': 'LimitedTimesPerTurnActivatedAbility', 'java': cls, 'effects': [self.effect(args[0])],
                    'cost': [self.cost(args[1])], 'limit': 4294967295, 'condition': self.condition(args[2])}
        # Mobilize N: whenever this attacks, N 1/1 red Warriors tapped and attacking, sacrificed at the next end step
        # (or a `DynamicValue` many, worked out as it attacks: Avenger of the Fallen)
        if cls == 'MobilizeAbility' and len(args) == 1 and (args[0].strip().isdigit() or re.fullmatch(r'\w+', args[0].strip())):
            a = self.ability('new AttacksTriggeredAbility(new CreateTokenEffect(new RedWarriorToken(),'
                             + args[0].strip() + ',true,true),false)')
            a['java'] = cls
            a['effects'][0]['sacrifice_at_next_end_step'] = True
            return a
        if cls == 'NinjutsuAbility' and len(args) == 1 and re.fullmatch(r'"\{[^"]*\}"', args[0].strip()):
            return {'class': cls, 'java': cls, 'effects': [{'class': 'NinjutsuEffect'}],
                    'cost': [{'class': 'ManaCost', 'cost': args[0].strip()[1:-1]},
                             {'class': 'ReturnAttackerToHandTargetCost'}]}
        # `new DelveAbility(false)`: the flag only keeps the exiled cards linked to the source
        # affinity for a land type: the spell costs {1} less for each one you control
        if cls == 'SunburstAbility' and [a.strip() for a in args] == ['this']:
            return {'class': 'SunburstAbility', 'java': cls}
        if cls == 'AffinityForArtifactsAbility' and not args:
            return {'class': 'SimpleStaticAbility', 'java': cls, 'effects': [{
                'class': 'SpellCostReductionForEachSourceEffect', 'per': 1,
                'amount': {'v': 'permanents', 'filter': [{'p': 'type', 't': 'ARTIFACT'}, {'p': 'controller', 'who': 'you'}]}}]}
        if cls == 'AffinityAbility' and len(args) == 1 and (n := re.fullmatch(r'AffinityType\.(FORESTS|ISLANDS|SWAMPS|MOUNTAINS|PLAINS)', args[0].strip())):
            land = {'FORESTS': 'Forest', 'ISLANDS': 'Island', 'SWAMPS': 'Swamp', 'MOUNTAINS': 'Mountain', 'PLAINS': 'Plains'}[n.group(1)]
            return {'class': 'SimpleStaticAbility', 'java': cls, 'effects': [{
                'class': 'SpellCostReductionForEachSourceEffect', 'per': 1,
                'amount': {'v': 'permanents', 'filter': [{'p': 'subtype', 's': land}, {'p': 'controller', 'who': 'you'}]}}]}
        if cls == 'SimpleActivatedAbility' and len(args) == 2 and getattr(self, 'min_x', 0) \
                and args[1].strip() in self.vars and self.vars[args[1].strip()].get('class') == 'ManaCost':
            return {'class': cls, 'java': cls, 'effects': [self.effect(args[0])], 'cost': [self.cost(args[1])],
                    'min_x': self.min_x}
        # equip: as a sorcery, attach this to target creature you control
        if cls == 'EquipAbility' and len(args) in (1, 2, 3, 4):
            # (n[, hint]) or (outcome, cost[, target][, hint]); the target is a creature you control (702.6c)
            a = [x.strip() for x in args]
            if a[-1] in ('true', 'false') and len(a) > 1:
                a = a[:-1]
            target = [CREATURE, YOU]
            if len(a) == 1 and re.fullmatch(r'\d+', a[0]):
                cost = {'class': 'ManaCost', 'cost': '{' + a[0] + '}'}
            elif len(a) in (2, 3) and a[0].startswith('Outcome.'):
                cost = self.cost(a[1])
                if len(a) == 3 and a[2] != 'new TargetControlledCreaturePermanent()':
                    n = re.fullmatch(r'new TargetPermanent\((\w+)\)', a[2])
                    f = self.filter(n.group(1)) if n else None
                    # (or a creature type alone: "equip Citizen", a `FilterControlledPermanent(SubType.CITIZEN)` Java
                    # takes as it is: Ceremonial Groundbreaker)
                    if not f or (CREATURE not in f and not any(p.get('p') == 'subtype' for p in f)):
                        raise Unsupported('equip ' + ','.join(args))
                    target = [dict(p) for p in f] + ([YOU] if YOU not in f else [])
            else:
                raise Unsupported('equip ' + ','.join(args))
            return {'class': cls, 'java': cls, 'effects': [{'class': 'EquipEffect'}], 'cost': [cost],
                    'targets': [{'class': 'TargetPermanent', 'filter': target}]}
        # `BandsWithOtherAbility` (0-arg, SubType, SuperType, or card name)
        if cls == 'BandsWithOtherAbility' and len(args) == 0:
            return {'class': cls, 'java': cls, 'rule': 'all "bands with other" abilities'}
        if cls == 'BandsWithOtherAbility' and len(args) == 1:
            a0 = args[0].strip()
            if a0.startswith('SubType.'):
                st = subtype_names()[a0[8:]]
                return {'class': cls, 'java': cls, 'subtype': st, 'rule': f'bands with other {st}s'}
            if a0.startswith('SuperType.'):
                sup = a0[10:].lower()
                return {'class': cls, 'java': cls, 'supertype': a0[10:], 'rule': f'bands with other {sup} creatures'}
            if re.fullmatch(r'"[^"]*"', a0):
                nm = a0[1:-1]
                return {'class': cls, 'java': cls, 'name': nm, 'rule': f'bands with other creatures named {nm}'}
        # Mox Amber: "Add one mana of any color among legendary creatures and planeswalkers you control"
        if cls == 'AnyColorPermanentTypesManaAbility' and len(args) == 2 and args[0].strip() == 'TargetController.YOU':
            return {'class': cls, 'java': cls, 'filter': self.filter(args[1])}
        # Exotic Orchard, Fellwar Stone, Naga Vitalist: "Add one mana of any color (type) that a land you control (an
        # opponent controls) could produce"
        if cls == 'AnyColorLandsProduceManaAbility' and len(args) in (1, 2, 3) \
                and args[0].strip() in ('TargetController.YOU', 'TargetController.OPPONENT') \
                and (len(args) == 1 or args[1].strip() in ('true', 'false')):
            return {'class': cls, 'java': cls, 'opponent': args[0].strip() == 'TargetController.OPPONENT',
                    'any_type': len(args) >= 2 and args[1].strip() == 'false',
                    **({'filter': self.filter(args[2])} if len(args) == 3 else {})}
        # Command Tower, Arcane Signet: no commander in a duel, so it makes nothing (the engine's)
        if cls == 'AddEachControlledColorManaAbility' and not args:
            return {'class': cls, 'java': cls}
        if cls == 'CommanderColorIdentityManaAbility' and not args:
            return {'class': cls, 'java': cls}
        if cls == 'BushidoAbility' and len(args) == 1:
            amt = self.amount(args[0])
            return {'class': 'TriggeredAbility', 'java': cls, 'on': {'e': 'blocks_or_becomes_blocked'},
                    'effects': [{'class': 'BoostSourceEffect', 'power': amt, 'toughness': amt, 'duration': 'EndOfTurn'}]}
        if cls == 'PartnerWithAbility' and len(args) in (1, 2, 3) and re.fullmatch(r'"([^"]+)"', args[0].strip()):
            partner = args[0].strip()[1:-1]
            return {'class': 'TriggeredAbility', 'java': cls, 'on': {'e': 'enters'},
                    'targets': [{'class': 'TargetPlayer'}],
                    'effects': [{'class': 'PartnerWithSearchEffect', 'name': partner}]}
        if cls == 'LivingWeaponAbility' and not args:
            return {'class': 'TriggeredAbility', 'java': cls, 'on': {'e': 'enters'},
                    'effects': [{'class': 'CreateTokenEffect', 'token': token('PhyrexianGermToken'),
                                 'amount': 1, 'attach_source': False}]}
        if cls == 'SoulshiftAbility' and len(args) == 1 and re.fullmatch(r'\d+', args[0].strip()):
            return {'class': 'TriggeredAbility', 'java': cls, 'on': {'e': 'dies'},
                    'effects': [{'class': 'ReturnToHandTargetEffect'}],
                    'targets': [{'class': 'TargetCardInGraveyard',
                                 'filter': [{'p': 'owner', 'who': 'you'},
                                            {'p': 'subtype', 's': 'Spirit'},
                                            {'p': 'mv', 'cmp': 'OR_LESS', 'n': int(args[0].strip())}]}]}
        if cls == 'MyriadAbility' and len(args) <= 1 and (not args or args[0].strip() in ('true', 'false')):
            hint = not args or args[0].strip() == 'true'
            rule = ("myriad <i>(Whenever this creature attacks, for each opponent other than the defending player, "
                    "put a token that's a copy of this creature onto the battlefield tapped and attacking "
                    "that player or a planeswalker they control. Exile those tokens at the end of combat.)</i>"
                    if hint else "myriad")
            return {'class': 'TriggeredAbility', 'java': cls, 'on': {'e': 'attacks'},
                    'effects': [{'class': 'MyriadEffect'}], 'rule': rule}
        # cumulative upkeep: an age counter, then pay the cost once for each age counter or sacrifice it
        if cls == 'CumulativeUpkeepAbility' and len(args) == 1:
            a = canonical(args[0].strip())
            if (m := re.fullmatch(r'new ManaCostsImpl<>\("(\{[^"]*\})"\)', a)):
                cc = {'class': 'ManaCost', 'cost': m.group(1)}
            elif (m := re.fullmatch(r'new GenericManaCost\((\d+)\)', a)):
                cc = {'class': 'ManaCost', 'cost': '{%s}' % m.group(1)}
            elif (m := re.fullmatch(r'new PayLifeCost\((\d+)\)', a)):
                cc = {'class': 'PayLifeCost', 'amount': int(m.group(1))}
            else:
                cc = self.cost(args[0].strip())
            return {'class': 'TriggeredAbility', 'java': cls, 'on': {'e': 'step_begins', 'step': 'upkeep', 'who': 'you'},
                    'effects': [{'class': 'AddCountersSourceEffect', 'counter': {'name': 'age', 'amount': 1}},
                                {'class': 'CumulativeUpkeepEffect', 'cost': cc}]}
        # "when you control no Islands, sacrifice this": a state trigger on the number of permanents you control
        if cls == 'ControlsPermanentsControllerTriggeredAbility' and len(args) in (2, 4):
            if len(args) == 2:
                cmp_, n = 'MORE_THAN', 0
            elif (m := re.fullmatch(r'ComparisonType\.(\w+)', args[1].strip())) and m.group(1) in COMPARISONS \
                    and re.fullmatch(r'\d+', args[2].strip()):
                cmp_, n = m.group(1), int(args[2].strip())
            else:
                raise Unsupported('ability ' + cls)
            return {'class': 'TriggeredAbility', 'java': cls, 'optional': False,
                    'on': {'e': 'controls_permanents', 'filter': self.filter(args[0].strip()), 'cmp': cmp_, 'n': n},
                    'effects': self.expand_effects(args[-1])}
        if cls == 'EchoAbility' and len(args) == 1:
            a = args[0].strip()
            if re.fullmatch(r'"[^"]*"', a):
                ec = {'class': 'ManaCost', 'cost': a[1:-1]}
            else:
                ec = self.cost(a)
            return {'class': 'TriggeredAbility', 'java': cls, 'on': {'e': 'echo_upkeep'},
                    'effects': [{'class': 'EchoEffect', 'cost': ec}]}
        if cls == 'CastOnlyDuringPhaseStepSourceAbility' and len(args) in (1, 2, 3, 4):
            a = [x.strip() for x in args]
            phase, step, cond = None, None, None
            if len(a) == 1:
                if (m := re.fullmatch(r'TurnPhase\.(\w+)', a[0])):
                    phase = m.group(1)
                elif (m := re.fullmatch(r'PhaseStep\.(\w+)', a[0])):
                    step = m.group(1)
                else:
                    raise Unsupported('ability ' + cls)
            elif len(a) == 2:
                if (m := re.fullmatch(r'TurnPhase\.(\w+)', a[0])):
                    phase = m.group(1)
                elif (m := re.fullmatch(r'PhaseStep\.(\w+)', a[0])):
                    step = m.group(1)
                else:
                    raise Unsupported('ability ' + cls)
                if a[1] != 'null':
                    cond = self.condition(a[1])
            else:
                if a[0] != 'null':
                    m = re.fullmatch(r'TurnPhase\.(\w+)', a[0])
                    if not m:
                        raise Unsupported('ability ' + cls)
                    phase = m.group(1)
                if a[1] != 'null':
                    m = re.fullmatch(r'PhaseStep\.(\w+)', a[1])
                    if not m:
                        raise Unsupported('ability ' + cls)
                    step = m.group(1)
                if a[2] != 'null':
                    cond = self.condition(a[2])
            out = {'class': cls, 'java': cls}
            if phase:
                out['phase'] = phase
            if step:
                out['step'] = step
            if cond is not None:
                out['condition'] = cond
            return out
        if cls == 'NykthosShrineToNyxManaAbility' and not args:
            return {'class': cls, 'java': cls, 'cost': [{'class': 'ManaCost', 'cost': '{2}'}]}
        # "as this enters, choose a color" (only as it enters: the engine's choice rewrites its mana abilities)
        # (a card with a handler of its own for it keeps that: Heraldic Banner)
        if cls == 'AsEntersBattlefieldAbility' and len(args) == 1 \
                and (cm := re.fullmatch(r'new ChooseColorEffect\(Outcome\.\w+(?:,"(White|Blue|Black|Red|Green)")?\)', canonical(args[0].strip()))) \
                and not card_handlers.find(getattr(self, 'source', None), 'ChooseColorEffect', 'effect', own_only=True):
            eff = {'class': 'ChooseColorEffect'}
            if cm.group(1):
                eff['except'] = cm.group(1)
            return {'class': 'AsEntersBattlefieldAbility', 'java': cls, 'effects': [eff]}
        if cls == 'EntersBattlefieldAbility' and len(args) == 4 and args[1].strip() == 'null' and args[3].strip() == 'null' \
                and (cm := re.fullmatch(r'new ChooseColorEffect\(Outcome\.\w+(?:,"(White|Blue|Black|Red|Green)")?\)', canonical(args[0].strip()))) \
                and not card_handlers.find(getattr(self, 'source', None), 'ChooseColorEffect', 'effect', own_only=True):
            eff = {'class': 'ChooseColorEffect'}
            if cm.group(1):
                eff['except'] = cm.group(1)
            return {'class': 'AsEntersBattlefieldAbility', 'java': cls, 'effects': [eff]}
        if cls == 'EntersBattlefieldTappedAsItEntersChooseColorAbility' and not args:
            return {'class': 'AsEntersBattlefieldAbility', 'java': cls, 'effects': [{'class': 'EntersTappedChooseColorEffect'}]}
        # "choose a color other than red" (the Thriving lands)
        if cls == 'EntersBattlefieldTappedAsItEntersChooseColorAbility' and len(args) == 1 \
                and (m := re.fullmatch(r'"(White|Blue|Black|Red|Green)"', args[0].strip())):
            return {'class': 'AsEntersBattlefieldAbility', 'java': cls,
                    'effects': [{'class': 'EntersTappedChooseColorEffect', 'except': m.group(1)}]}
        if cls == 'SimpleManaAbility' and len(args) == 3 and args[0].strip() == 'Zone.BATTLEFIELD' \
                and args[2].strip() == 'new TapSourceCost()':
            if args[1].strip() == 'new AddManaChosenColorEffect()':
                return {'class': 'ChosenColorManaAbility', 'java': cls, 'amount': 1}
            if (n := re.fullmatch(r'new AddConditionalManaChosenColorEffect\((\d+),new SunkenCitadelManaBuilder\(\)\)', canonical(args[1]))):
                return {'class': 'ChosenColorManaAbility', 'java': cls, 'amount': int(n.group(1)), 'land_abilities': True}
        if cls in ('ChooseABackgroundAbility', 'DoctorsCompanionAbility', 'CanBeYourCommanderAbility') and not args:
            return {'class': 'PartnerAbility', 'java': cls}
        if cls == 'KickerWithAnyNumberModesAbility' and len(args) == 1:
            a = self.ability('new KickerAbility(' + args[0].strip() + ')')
            if a.get('class') == 'KickerAbility':
                a['java'] = cls
                a['any_number_modes'] = True
                return a
        if cls == 'RulebreakerAbility' or cls == 'CommanderChooseColorAbility':
            return {'class': cls, 'java': cls}
        if cls == 'LicidAbility' and len(args) == 2:
            c1, c2 = self.cost(args[0]), self.cost(args[1])
            if c1.get('class') == 'ManaCost' and c2.get('class') == 'ManaCost':
                return {'class': 'SimpleActivatedAbility', 'java': cls,
                        'cost': [c1, {'class': 'TapSourceCost'}],
                        'effects': [{'class': 'LicidEffect', 'end_cost': c2['cost']}],
                        'targets': [{'class': 'TargetPermanent', 'filter': [dict(CREATURE)]}]}
        if cls == 'WaterbendAbility' and len(args) in (1, 2) and re.fullmatch(r'\d+', args[0].strip()):
            return {'class': 'WaterbendAbility', 'java': cls, 'amount': int(args[0].strip())}
        if cls == 'AttachableToRestrictedAbility' and len(args) == 1:
            t = self.target(args[0])
            if t.get('class') == 'TargetPermanent':
                return {'class': 'AttachableToRestrictedAbility', 'java': cls, 'filter': t['filter']}
        if cls in ('IslandwalkAbility', 'PlainswalkAbility', 'SwampwalkAbility', 'MountainwalkAbility', 'ForestwalkAbility') \
                and args in (['true'], ['false']):
            return {'class': cls}
        if cls == 'LandwalkAbility' and len(args) in (1, 2):
            flt = self.filter(args[0])
            return {'class': 'LandwalkAbility', 'filter': flt}
        if cls == 'ProvokeAbility' and len(args) in (0, 1):
            rule = args[0].strip()[1:-1] if len(args) == 1 and text(args[0].strip()) else \
                'Provoke <i>(Whenever this attacks, you may have target creature defending player controls untap and block it if able.)</i>'
            return {
                'class': 'TriggeredAbility',
                'java': 'ProvokeAbility',
                'on': {'e': 'attacks'},
                'optional': True,
                'targets': [{'class': 'TargetPermanent', 'filter': [{'p': 'type', 't': 'CREATURE'}, {'p': 'controller', 'who': 'opponent'}]}],
                'effects': [{'class': 'UntapTargetEffect'}, {'class': 'MustBlockSourceTargetEffect'}],
                'rule': rule,
            }
        if cls == 'BountyAbility' and len(args) in (1, 2, 3):
            eff = self.effect(args[0])
            opt = len(args) >= 2 and args[1].strip() == 'true'
            return {
                'class': 'TriggeredAbility',
                'java': 'BountyAbility',
                'on': {'e': 'dies_all', 'filter': [{'p': 'type', 't': 'CREATURE'}, {'p': 'controller', 'who': 'opponent'}, {'p': 'counter', 'name': 'bounty', 'n': 1}], 'include_self': True},
                'optional': opt,
                'effects': [eff],
                'rule': '<i>Bounty</i> &mdash; Whenever a creature an opponent controls with a bounty counter on it dies, do its effect.',
            }
        if cls == 'KinshipAbility' and len(args) == 1:
            eff = self.effect(args[0])
            return {
                'class': 'TriggeredAbility',
                'java': 'KinshipAbility',
                'on': {'e': 'step_begins', 'step': 'upkeep', 'who': 'you'},
                'optional': True,
                'effects': [{'class': 'KinshipEffect', 'effects': [eff]}],
                'rule': '<i>Kinship</i> &mdash; At the beginning of your upkeep, you may look at the top card of your library. If it shares a creature type with {this}, you may reveal it.',
            }
        if cls == 'ForecastAbility' and len(args) == 2:
            eff = self.effect(args[0])
            c = self.cost(args[1])
            ctext = c.get('cost', '') if isinstance(c, dict) else ''
            return {
                'class': 'ForecastAbility',
                'cost': [c],
                'effects': [eff],
                'targets': [],
                'rule': 'Forecast &mdash; ' + ctext + ' <i>(Activate only during your upkeep and only once each turn.)</i>',
            }
        if cls == 'LevelUpAbility' and len(args) == 1:
            mc = self.cost(args[0])
            if mc.get('class') != 'ManaCost':
                raise Unsupported('LevelUpAbility cost ' + args[0])
            return {'class': 'ActivateAsSorceryActivatedAbility', 'java': cls,
                    'cost': [mc],
                    'effects': [{'class': 'AddCountersSourceEffect', 'counter': {'name': 'level', 'amount': 1}}],
                    'rule': f"Level up {mc['cost']} <i>({mc['cost']}: Put a level counter on this. Level up only as a sorcery.)</i>"}
        if cls == 'ProtectionAbility' and len(args) == 1:
            raw_f = args[0].strip()
            perm_only = (raw_f.startswith('StaticFilters.FILTER_PERMANENT')
                         or bool(re.search(r'Filter\w*Permanent', raw_f))
                         or bool(re.fullmatch(r'\w+', raw_f) and re.search(
                             r'Filter\w*Permanent\s+' + re.escape(raw_f) + r'\b',
                             getattr(self, 'source', None) or '')))
            out_ab = {'class': cls, 'filter': self.filter(args[0])}
            if perm_only:
                out_ab['permanent_only'] = True
            return out_ab
        # "protection from each of your opponents": its `canTarget` (which `hasProtectionFrom` asks) refuses objects
        # an opponent of its controller controls
        if cls == 'ProtectionFromEachOpponentAbility' and not args:
            return {'class': 'ProtectionAbility', 'filter': [OPPONENT]}
        if cls == 'ProtectionFromEverythingAbility' and not args:
            return {'class': 'ProtectionAbility', 'filter': []}
        if cls == 'DelveAbility' and args in ([], ['false'], ['true']):
            return {'class': cls}
        # `new EnchantAbility(auraTarget)`: what it can enchant is the spell's target
        if cls == 'EnchantAbility' and len(args) == 1:
            return {'class': cls}
        # `new MenaceAbility(false)`: the flag only changes the reminder text
        if cls == 'MenaceAbility' and args in (['false'], ['true']):
            return {'class': cls}
        if cls == 'ChangelingAbility' and args in ([], ['true']):
            return {'class': cls}
        if cls == 'SimpleStaticAbility' and args == ['Zone.HAND', 'new DiscardOntoBattlefieldEffect()']:
            args = args[1:]
        if cls == 'SimpleStaticAbility' and len(args) == 2 and (args[0] in ('Zone.ALL', 'Zone.BATTLEFIELD', 'Zone.COMMAND') or (args[0] == 'Zone.STACK' and ('CantBeCounteredSourceEffect' in args[1] or 'CantBeCopiedSourceEffect' in args[1] or 'CascadeAbility' in args[1] or args[1].strip() == 'new BanefireCantCounterEffect()' or(self.vars.get(args[1].strip()) or {}).get('class') == 'CantBeCounteredSourceEffect' or ((self.vars.get(args[1].strip()) or {}).get('effect') or {}).get('class') == 'CantBeCounteredSourceEffect'))):
            args = args[1:]
        # "you may cast this from exile / your graveyard" (`Zone.EXILED`, `Zone.GRAVEYARD`): an as-though handler of
        # the card's own, which checks the zone itself (`.in_any_zone()`)
        elif cls == 'SimpleStaticAbility' and len(args) == 2 and args[0] in ('Zone.EXILED', 'Zone.GRAVEYARD') \
                and (g := re.fullmatch(r'new (\w+)\(\)', args[1].strip())) \
                and (h := card_handlers.find(getattr(self, 'source', None), g.group(1), 'effect', own_only=True)) \
                and card_handlers.handlers()[h]['kind'] == 'as_though':
            args = args[1:]
        elif cls == 'SimpleStaticAbility' and len(args) == 2 and args[0].strip() == 'Zone.GRAVEYARD':
            eff = self.effect(args[1])
            inner = eff.get('effect') if eff.get('class') == 'ConditionalContinuousEffect' else eff
            if isinstance(inner, dict) and inner.get('class') in ('GainAbilityControlledEffect', 'GainAbilityAllEffect'):
                return {'class': 'SimpleStaticAbility', 'java': cls, 'effects': [eff], 'graveyard': True}
        # "… as long as …. Otherwise, …" (`ConditionalContinuousEffect(effect, otherwise, condition, text)`): each
        # effect under its side of the condition
        if cls == 'SimpleStaticAbility' and len(args) == 1 \
                and (g := re.fullmatch(r'new ConditionalContinuousEffect\((.*)\)', self.strip_setters(args[0].strip()), re.S)):
            parts = split_args(g.group(1))
            if len(parts) == 4 and parts[1].strip() != 'null' and re.fullmatch(r'"(?:[^"\\]|\\.)*"(?:\+"(?:[^"\\]|\\.)*")*', parts[3].strip()):
                c = self.condition(parts[2])
                return {'class': 'SimpleStaticAbility', 'java': cls, 'effects': [
                    {'class': 'ConditionalContinuousEffect', 'effect': self.effect(parts[0]), 'condition': c},
                    {'class': 'ConditionalContinuousEffect', 'effect': self.effect(parts[1]), 'condition': {'c': 'not', 'x': c}}]}
        # a Class: its levels, gained as a sorcery one after another, and the abilities each level adds
        # casualty N: as you cast it, you may sacrifice a creature with power N or greater; when you do, copy it
        if cls == 'CasualtyAbility' and len(args) == 1 and args[0].strip().isdigit():
            return {'class': cls, 'java': cls, 'n': int(args[0].strip())}
        # teamwork N: as you cast it, you may tap creatures with total power N or more (kept as the kicked flag)
        if cls == 'TeamworkAbility' and len(args) == 1 and args[0].strip().isdigit():
            return {'class': cls, 'java': cls, 'n': int(args[0].strip())}
        # collect evidence N: as you cast it, you may exile cards with total mana value N or more from your graveyard
        if cls == 'CollectEvidenceAbility' and len(args) == 1 and args[0].strip().isdigit():
            return {'class': cls, 'java': cls, 'n': int(args[0].strip())}
        # foretell: during your turn, pay {2} and exile it face down; cast it on a later turn for the foretell cost
        if cls == 'ForetellAbility' and len(args) == 2 and args[0].strip() == 'this' \
                and re.fullmatch(r'"(\{[^"]*\})"', args[1].strip()):
            return {'class': cls, 'java': cls, 'cost': args[1].strip()[1:-1]}
        if cls == 'BargainAbility' and not args:
            return {'class': cls, 'java': cls}
        # plot: as a sorcery, pay the cost and exile it from your hand; cast it free as a sorcery on a later turn
        if cls == 'PlotAbility' and len(args) == 1 and re.fullmatch(r'"(\{[^"]*\})+"', args[0].strip()):
            return {'class': cls, 'java': cls, 'cost': args[0].strip()[1:-1]}
        # the Defilers: "as an additional cost to cast <color> permanent spells, you may pay 2 life …", a static
        # whose `MayPay2LifeEffect` has a cost handler (`CostKind::MayPayLife`)
        if cls == 'MayPay2LifeForColorAbility' and len(args) == 1 \
                and re.fullmatch(r'ObjectColor\.(WHITE|BLUE|BLACK|RED|GREEN)', args[0].strip()):
            return {'class': 'SimpleStaticAbility', 'java': cls,
                    'effects': [self.effect('new MayPay2LifeEffect(' + args[0].strip() + ')')]}
        if cls == 'AttacksEachCombatStaticAbility' and not args:
            return {'class': 'SimpleStaticAbility', 'java': cls, 'effects': [{'class': 'AttacksIfAbleSourceEffect'}]}
        if cls == 'LieutenantAbility' and len(args) in (1, 2):
            return {
                'class': 'SimpleStaticAbility',
                'java': cls,
                'effects': [
                    {
                        'class': 'ConditionalContinuousEffect',
                        'effect': {'class': 'BoostSourceEffect', 'power': 2, 'toughness': 2,
                                   'duration': 'WhileOnBattlefield'},
                        'condition': {'c': 'control_commander'},
                    },
                    {
                        'class': 'ConditionalContinuousEffect',
                        'effect': self.effect(args[0].strip()),
                        'condition': {'c': 'control_commander'},
                    },
                ],
            }
        if cls == 'UndauntedAbility' and not args:
            return {'class': 'SimpleStaticAbility', 'java': cls, 'effects': [{
                'class': 'SpellCostReductionForEachSourceEffect',
                'per': 1,
                'amount': self.amount('OpponentsCount.instance'),
            }]}
        if cls == 'RippleAbility' and len(args) == 1 and re.fullmatch(r'\d+', args[0].strip()):
            return {'class': 'RippleAbility', 'java': cls, 'n': int(args[0].strip())}
        if cls == 'EntersBattlefieldFromGraveyardTriggeredAbility' and 1 <= len(args) <= 2:
            tc = args[1].strip() if len(args) == 2 else 'TargetController.ANY'
            if tc in ('TargetController.ANY', 'TargetController.YOU'):
                return {
                    'class': 'TriggeredAbility',
                    'java': cls,
                    'on': {'e': 'enters_from_graveyard', 'only_yours': tc == 'TargetController.YOU'},
                    'effects': [self.effect(args[0].strip())],
                    'optional': False,
                }
        if cls == 'HauntAbility' and len(args) == 2 and args[0].strip() == 'this':
            src_txt = getattr(self, 'source', '') or ''
            is_creature = bool(re.search(r'super\(ownerId,\s*setInfo,\s*new CardType\[\]\{[^}]*CardType\.CREATURE', src_txt))
            return {
                'class': 'HauntAbility',
                'java': 'HauntAbility',
                'creature': is_creature,
                'effects': [self.effect(args[1].strip())],
                'targets': [],
                'modes': [],
                'rule': '',
            }
        if cls == 'UntilYourNextTurnDelayedTriggeredAbility' and len(args) == 1:
            inner = self.ability(args[0].strip())
            if inner.get('class') == 'TriggeredAbility':
                return {'class': 'UntilYourNextTurnDelayed', 'ability': inner}
        if cls == 'EnchantedPlayerAttackedTriggeredAbility' and len(args) == 1:
            return {'class': 'TriggeredAbility', 'java': cls, 'optional': False,
                    'on': {'e': 'enchanted_player_attacked'}, 'effects': [self.effect(args[0].strip())]}
        if cls == 'CommanderStormAbility' and len(args) == 1 and args[0].strip() in ('true', 'false'):
            return {'class': 'TriggeredAbility', 'java': cls, 'optional': False,
                    'on': {'e': 'cast_this'}, 'effects': [{'class': 'CommanderStormEffect'}]}
        if cls == 'GravestormAbility' and not args:
            return {'class': 'TriggeredAbility', 'java': cls, 'optional': False,
                    'on': {'e': 'cast_this'}, 'effects': [{'class': 'GravestormEffect'}]}
        if cls == 'PlayCardTriggeredAbility' and len(args) in (3, 4) and args[1].strip() == 'Zone.BATTLEFIELD':
            tc_map = dict(TARGET_CONTROLLERS, **{'TargetController.NOT_YOU': 'not_you'})
            who = tc_map.get(args[0].strip())
            opt = len(args) == 4 and args[3].strip() == 'true'
            if who:
                return triggered({'class': 'TriggeredAbility', 'java': cls,
                                  'on': {'e': 'play_card', 'who': who},
                                  'effects': [self.effect(args[2].strip())],
                                  'optional': opt, 'set_target_pointer': False})
        if cls == 'SanctuaryTriggeredAbility' and len(args) == 5 \
                and (cm1 := re.fullmatch(r'ObjectColor\.(\w+)', args[2].strip())) and cm1.group(1) in COLORS \
                and (cm2 := re.fullmatch(r'ObjectColor\.(\w+)', args[3].strip())) and cm2.group(1) in COLORS:
            c1, c2 = COLORS[cm1.group(1)], COLORS[cm2.group(1)]
            return {
                'class': 'TriggeredAbility',
                'java': cls,
                'optional': False,
                'on': {'e': 'step_begins', 'step': 'upkeep', 'who': 'you'},
                'condition': {
                    'c': 'permanents',
                    'filter': [{'p': 'or', 'xs': [{'p': 'color', 'c': c1}, {'p': 'color', 'c': c2}]}, YOU],
                    'cmp': 'MORE_THAN',
                    'n': 0,
                },
                'effects': [{
                    'class': 'ConditionalOneShotEffect',
                    'effect': self.effect(args[1].strip()),
                    'otherwise': self.effect(args[0].strip()),
                    'condition': {
                        'c': 'and',
                        'xs': [
                            {'c': 'permanents', 'filter': [{'p': 'color', 'c': c1}, YOU], 'cmp': 'MORE_THAN', 'n': 0},
                            {'c': 'permanents', 'filter': [{'p': 'color', 'c': c2}, YOU], 'cmp': 'MORE_THAN', 'n': 0},
                        ],
                    },
                }],
            }
        if cls == 'AttacksOpponentWithMostLifeTriggeredAbility' and len(args) == 2 \
                and args[1].strip() in ('true', 'false'):
            return {'class': 'TriggeredAbility', 'java': cls, 'optional': args[1].strip() == 'true',
                    'on': {'e': 'attacks_opponent_with_most_life'}, 'effects': [self.effect(args[0].strip())]}
        if cls == 'AttackedByCreatureTriggeredAbility' and 1 <= len(args) <= 5:
            if args[0].strip() == 'Zone.BATTLEFIELD':
                rest = args[1:]
            else:
                rest = args
            if 1 <= len(rest) <= 4:
                eff = self.effect(rest[0].strip())
                opt = rest[1].strip() == 'true' if len(rest) >= 2 else False
                tp = rest[2].strip() if len(rest) >= 3 else 'SetTargetPointer.NONE'
                filt = self.filter(rest[3].strip()) if len(rest) >= 4 else [CREATURE]
                if tp in ('SetTargetPointer.NONE', 'SetTargetPointer.PERMANENT', 'SetTargetPointer.PLAYER') \
                        and (len(rest) < 2 or rest[1].strip() in ('true', 'false')):
                    return {
                        'class': 'TriggeredAbility',
                        'java': cls,
                        'optional': opt,
                        'on': {'e': 'attacked_by_creature', 'filter': filt,
                               'attacker_controller': tp == 'SetTargetPointer.PLAYER'},
                        'effects': [eff],
                        'set_target_pointer': tp == 'SetTargetPointer.PERMANENT',
                        'set_target_pointer_player': tp == 'SetTargetPointer.PLAYER',
                    }
        if cls == 'YoureDealtDamageTriggeredAbility' and len(args) in (2, 3):
            rest = args[1:] if len(args) == 3 and args[0].strip() == 'Zone.BATTLEFIELD' else args
            if len(rest) == 2 and rest[1].strip() in ('true', 'false'):
                return {'class': 'TriggeredAbility', 'java': cls, 'optional': rest[1].strip() == 'true',
                        'on': {'e': 'you_dealt_damage'}, 'effects': [self.effect(rest[0].strip())]}
        if cls == 'EntersBattlefieldAnyReturnSourceFromGraveyardAttachedToItTriggeredAbility' and len(args) == 1:
            return {
                'class': 'TriggeredAbility',
                'java': cls,
                'optional': True,
                'on': {'e': 'enters_all', 'filter': self.filter(args[0].strip()), 'graveyard': True},
                'effects': [{'class': 'ReturnSourceAttachedToItEffect'}],
                'set_target_pointer': True,
            }
        # flashback for mana and another cost (Twinned Vision: "{1}{U/R}{U/R}, discard a card"): to Java a
        # `CompositeCost` isn't mana, so the spell has no mana cost, it's castable whatever mana there is, and the
        # mana is paid with the other costs, first
        if cls == 'FlashbackAbility' and len(args) == 2 and args[0].strip() == 'this' \
                and canonical(args[1]).startswith('new CompositeCost('):
            c = self.cost(args[1])
            if c['costs'][0]['class'] == 'ManaCost' and all(x['class'] != 'ManaCost' for x in c['costs'][1:]):
                return {'class': cls, 'java': cls, 'cost': '', 'costs': c['costs']}
        # flashback for a cost that isn't mana (Lava Dart: sacrifice a Mountain)
        if cls == 'FlashbackAbility' and len(args) == 2 and args[0].strip() == 'this' \
                and re.fullmatch(r'new (Sacrifice|Discard|Exile|PayLife|Tap)\w*Cost\(.*\)', args[1].strip(), re.S):
            return {'class': cls, 'java': cls, 'cost': '', 'costs': [self.cost(args[1])]}
        # Beam me up: flashback for a mana cost that also returns a creature you control to its owner's hand
        # (`BeamMeUpAbility`, a `CastFromGraveyardAbility` like flashback, exiled the same way)
        if cls == 'BeamMeUpAbility' and len(args) == 2 and args[0].strip() == 'this' \
                and re.fullmatch(r'"(\{[^"]*\})+"', args[1].strip()):
            back = {'class': 'ReturnToHandChosenControlledPermanentCost', 'filter': [type_pred('CREATURE')], 'amount': 1}
            return {'class': 'FlashbackAbility', 'java': cls, 'cost': args[1].strip()[1:-1], 'costs': [back]}
        # "whenever you complete a dungeon" (`DUNGEON_COMPLETED`), from the battlefield or (Dungeon Crawler) the graveyard
        if cls == 'CompletedDungeonTriggeredAbility' and 1 <= len(args) <= 3:
            graveyard = len(args) == 3 and args[0].strip() == 'Zone.GRAVEYARD'
            if len(args) == 3 and not graveyard and args[0].strip() != 'Zone.BATTLEFIELD':
                raise Unsupported('ability CompletedDungeonTriggeredAbility from ' + args[0])
            rest = args[1:] if len(args) == 3 else args
            optional = len(rest) == 2 and rest[1].strip() == 'true'
            if len(rest) == 2 and rest[1].strip() not in ('true', 'false'):
                raise Unsupported('ability CompletedDungeonTriggeredAbility ' + rest[1])
            return {'class': 'TriggeredAbility', 'java': cls, 'on': {'e': 'completed_dungeon', 'graveyard': graveyard},
                    'effects': [self.effect(rest[0])], 'optional': optional}
        if cls == 'LeylineAbility' and not args:
            return {'class': cls, 'java': cls}
        if cls == 'ClassReminderAbility' and not args:
            return {'class': cls, 'java': cls}
        if cls == 'ClassLevelAbility' and len(args) == 2 and args[0].strip().isdigit() \
                and re.fullmatch(r'"(\{[^"]*\})+"', args[1].strip()):
            n = int(args[0].strip())
            return {'class': cls, 'java': cls, 'level': n, 'effects': [{'class': 'SetClassLevelEffect', 'level': n}],
                    'cost': [{'class': 'ManaCost', 'cost': args[1].strip()[1:-1]}]}
        # the werewolves: "at the beginning of each upkeep, if no spells were cast last turn, transform {this}" (and
        # the back's "if a player cast two or more spells last turn")
        if cls in ('WerewolfFrontTriggeredAbility', 'WerewolfBackTriggeredAbility') and not args:
            return {'class': 'TriggeredAbility', 'java': cls, 'on': {'e': 'step_begins', 'step': 'upkeep', 'who': 'any'},
                    'effects': [{'class': 'TransformSourceEffect'}], 'optional': False,
                    'condition': {'c': 'no_spells_last_turn' if 'Front' in cls else 'two_spells_last_turn'}}
        if cls == 'BecomesClassLevelTriggeredAbility' and len(args) == 2 and args[1].strip().isdigit():
            return {'class': 'TriggeredAbility', 'java': cls, 'on': {'e': 'class_level', 'n': int(args[1].strip())},
                    'effects': [self.effect(args[0])], 'optional': False}
        # Serra Ascendant: +5/+5 and flying while you have 30 or more life
        if cls == 'SimpleStaticAbility' and args == ['new SerraAscendantEffect()']:
            thirty = {'c': 'life_compare', 'who': 'you', 'cmp': 'OR_GREATER', 'n': 30}
            return {'class': 'SimpleStaticAbility', 'java': cls, 'effects': [
                {'class': 'ConditionalContinuousEffect', 'condition': thirty,
                 'effect': {'class': 'BoostSourceEffect', 'power': 5, 'toughness': 5, 'duration': 'WhileOnBattlefield'}},
                {'class': 'ConditionalContinuousEffect', 'condition': thirty,
                 'effect': {'class': 'GainAbilitySourceEffect', 'ability': {'class': 'FlyingAbility'},
                            'duration': 'WhileOnBattlefield'}}]}
        # Scion of Draco: each creature you control of a color has that color's keyword
        if cls == 'SimpleStaticAbility' and args == ['new ScionOfDracoEffect()']:
            return {'class': 'SimpleStaticAbility', 'java': cls, 'effects': [
                {'class': 'GainAbilityControlledEffect', 'ability': {'class': k}, 'duration': 'WhileOnBattlefield',
                 'filter': [{'p': 'type', 't': 'CREATURE'}, {'p': 'color', 'c': c}], 'exclude_source': False}
                for c, k in (('W', 'VigilanceAbility'), ('U', 'HexproofAbility'), ('B', 'LifelinkAbility'),
                             ('R', 'FirstStrikeAbility'), ('G', 'TrampleAbility'))]}
        if cls == 'SimpleStaticAbility' and len(args) == 1 \
                and (g := re.fullmatch(r'new GainClassAbilitySourceEffect\((.*)\)', args[0].strip(), re.S)):
            inner, level = split_args(g.group(1))
            gate = {'c': 'class_level', 'n': int(level.strip())}
            # a static effect the level adds: the effect under that condition
            if re.fullmatch(r'new \w+Effect\(.*\)', inner.strip(), re.S):
                e = self.effect(inner)
                # a boost the level adds: the boost while the class is at that level
                if e.get('class') in ('BoostControlledEffect', 'LookAtTopCardOfLibraryAnyTimeEffect'):
                    return {'class': 'SimpleStaticAbility', 'java': cls,
                            'effects': [{'class': 'ConditionalContinuousEffect', 'effect': e, 'condition': gate}]}
                # a static handler the level adds (Fighter Class's equip cost reduction): read while the class is
                # at that level
                if e.get('class') == 'CardStatic':
                    return {'class': 'SimpleStaticAbility', 'java': cls,
                            'effects': [{'class': 'ConditionalContinuousEffect', 'effect': e, 'condition': gate}]}
                if e.get('class') == 'PlayFromTopOfLibraryEffect':
                    return {'class': 'SimpleStaticAbility', 'java': cls,
                            'effects': [{'class': 'ConditionalAsThoughEffect', 'effect': e, 'condition': gate}]}
                if e.get('class') not in ('SpellsCostReductionControllerEffect', 'ArtistsTalentEffect') or e.get('condition'):
                    raise Unsupported('class level effect ' + inner)
                e['condition'] = gate
                return {'class': 'SimpleStaticAbility', 'java': cls, 'effects': [e]}
            a = self.ability(inner)
            if a.get('class') != 'TriggeredAbility' or a.get('trigger_condition'):
                raise Unsupported('class level ability ' + inner)
            a['trigger_condition'] = gate
            a['java'] = cls
            return a
        # a granted `CompoundAbility(a, b, ...)` (inline or local var) and `EntersBattlefieldEffect` in a `SimpleStaticAbility`
        if cls == 'SimpleStaticAbility' and len(args) == 1:
            stripped = self.strip_setters(canonical(args[0].strip()))
            if (eb := re.fullmatch(r'new EntersBattlefieldEffect\((.*)\)', stripped, re.S)) \
                    and balanced('x(' + eb.group(1) + ')'):
                eb_args = split_args(eb.group(1))
                if eb_args:
                    inner_eff = eb_args[0].strip()
                    if len(eb_args) in (1, 2) and re.fullmatch(r'new TapSourceEffect\((?:true|false)?\)',
                                                                self.strip_setters(inner_eff)):
                        return {'class': 'EntersBattlefieldTappedAbility', 'java': cls}
                    if len(eb_args) == 3 and eb_args[2].strip() == 'true':
                        e = self.vars.get(inner_eff)
                        if not isinstance(e, dict) and re.match(r'new CopyPermanentEffect\(', inner_eff):
                            e = self.effect(inner_eff)
                        if isinstance(e, dict) and e.get('class') == 'CopyPermanentEffect':
                            return {'class': 'EntersBattlefieldAbility', 'java': cls, 'effects': [e]}
            expanded = self.expand_effects(args[0])
            if len(expanded) > 1 or (expanded and 'CompoundAbility' in args[0]):
                return {'class': 'SimpleStaticAbility', 'java': cls, 'effects': expanded}
        if cls == 'EntersBattlefieldAbility' and args == ['new MockingbirdEffect()', 'true']:
            return {'class': cls, 'effects': [{'class': 'MockingbirdEffect'}]}
        # "you may have this enter with ..." (`EntersBattlefieldAbility(effect, true[, condition, text, text])`)
        if cls == 'EntersBattlefieldAbility' and len(args) in (2, 5) and args[1].strip() in ('true', 'false'):
            opt = args[1].strip() == 'true'
            e = self.vars.get(args[0].strip())
            if not isinstance(e, dict):
                e = self.effect(args[0])
            if isinstance(e, dict):
                out = {'class': cls, 'effects': [e]}
                if opt and e.get('class') not in ('CopyPermanentEffect', 'MockingbirdEffect'):
                    out['optional'] = True
                if len(args) == 5 and args[2].strip() != 'null':
                    out['condition'] = self.condition(args[2])
                return out
        if cls == 'EntersBattlefieldAbility' and len(args) == 2 and re.fullmatch(r'"[^"]*"(?:\s*\+\s*"[^"]*")*', args[1].strip()):
            return {'class': cls, 'effects': [self.effect(args[0])]}
        # (its text a string constant of the card's: Shambling Ghoul)
        if cls == 'EntersBattlefieldAbility' and len(args) == 2 and re.fullmatch(r'\w+', args[1].strip()) \
                and re.search(r'static final String ' + args[1].strip() + r'\s*=\s*"[^"]*";', self.source or ''):
            return {'class': cls, 'effects': [self.effect(args[0])]}
        if cls == 'EntersBattlefieldTappedUnlessAbility' and len(args) in (1, 2):
            return {'class': 'EntersBattlefieldAbility', 'java': cls, 'effects': [
                {'class': 'ConditionalOneShotEffect', 'otherwise': {'class': 'TapSourceEffect'},
                 'condition': self.condition(args[0])}]}
        if cls in STEP_TRIGGERS and len(args) == 4 and args[0].strip() in ('Zone.BATTLEFIELD', 'Zone.COMMAND'):
            cmd = args[0].strip() == 'Zone.COMMAND'
            args = args[1:]
            if cmd:
                a = self.ability('new ' + cls + '(' + ','.join(args) + ')')
                a['on']['command'] = True
                return a
        # (zone, controller, effect, optional, condition): an emblem's (Garruk, Unleashed)
        if cls in STEP_TRIGGERS and len(args) == 5 and args[0].strip() == 'Zone.COMMAND' \
                and args[1].strip().startswith('TargetController.'):
            args = args[1:]
            a = self.ability('new ' + cls + '(' + ','.join(args) + ')')
            a['on']['command'] = True
            return a
        # a step trigger of a card in its owner's graveyard (Arclight Phoenix)
        if cls == 'LandfallAbility' and len(args) in (2, 3) and args[0].strip() == 'Zone.GRAVEYARD':
            a = self.ability('new LandfallAbility(' + ','.join(args[1:]) + ')')
            a['on']['graveyard'] = True
            return a
        # (Zone.BATTLEFIELD, effect, optional) is the two-argument form
        if cls == 'LandfallAbility' and len(args) == 3 and args[0].strip() == 'Zone.BATTLEFIELD':
            return self.ability('new LandfallAbility(' + ','.join(args[1:]) + ')')
        # (…, SetTargetPointer.PERMANENT): its effects look at the land that entered (Guul Draz Overseer)
        if cls == 'LandfallAbility' and len(args) == 4 and args[0].strip() == 'Zone.BATTLEFIELD' \
                and args[3].strip() == 'SetTargetPointer.PERMANENT':
            a = self.ability('new LandfallAbility(' + ','.join(args[1:3]) + ')')
            a['set_target_pointer'] = True
            return a
        # "when you gain life for the first time each turn, return this from your graveyard" (`when` only words it,
        # and the rule is read from the card's text)
        if cls == 'GainLifeFirstTimeTriggeredAbility' and len(args) == 4 \
                and args[0].strip() in ('Zone.BATTLEFIELD', 'Zone.GRAVEYARD') \
                and all(a.strip() in ('true', 'false') for a in args[2:]):
            a = self.ability('new ' + cls + '(' + args[1] + ')')
            a['optional'] = args[2].strip() == 'true'
            if args[0].strip() == 'Zone.GRAVEYARD':
                a['on']['graveyard'] = True
            return a
        # (Zone.GRAVEYARD, controller, effect, optional, condition): an end step one with an intervening "if"
        # (Silversmote Ghoul)
        if cls in STEP_TRIGGERS and args[0].strip() == 'Zone.GRAVEYARD' \
                and (len(args) == 4 or len(args) == 5 and cls == 'BeginningOfEndStepTriggeredAbility'):
            a = self.ability('new ' + cls + '(' + ','.join(args[1:]) + ')')
            a['on']['graveyard'] = True
            return a
        if cls == 'PlayLandOrCastSpellTriggeredAbility' and len(args) in (1, 3):
            from_exile = len(args) == 3 and args[1].strip() == 'true'
            optional = len(args) == 3 and args[2].strip() == 'true'
            phrase = 'Whenever you play a land from exile or cast a spell from exile, ' if from_exile else 'Whenever you play a land or cast a spell, '
            return {'class': 'TriggeredAbility',
                    'java': cls,
                    'on': {'e': 'or', 'ts': [{'e': 'land_played', 'who': 'you', 'from_exile': from_exile}, {'e': 'spell_cast', 'filter': [], 'who': 'you', 'from_exile': from_exile}]},
                    'effects': [self.effect(args[0])],
                    'optional': optional,
                    'rule': phrase}
        if cls == 'BecomesCrewedTriggeredAbility' and len(args) == 1:
            return {'class': 'TriggeredAbility', 'java': cls,
                    'on': {'e': 'becomes_crewed'},
                    'effects': [self.effect(args[0])], 'optional': False}
        if cls == 'AttachedTriggeredAbility' and len(args) in (1, 2):
            who = TARGET_CONTROLLERS.get(args[1].strip(), 'you') if len(args) == 2 else 'you'
            return {'class': 'TriggeredAbility', 'java': cls,
                    'on': {'e': 'attached', 'who': who},
                    'effects': [self.effect(args[0])], 'optional': False}
        if cls == 'DiscoveredTriggeredAbility' and len(args) == 1:
            return {'class': 'TriggeredAbility', 'java': cls,
                    'on': {'e': 'discovered', 'who': 'you'},
                    'effects': [self.effect(args[0])], 'optional': False}
        if cls == 'LifePaidTriggeredAbility' and len(args) == 1:
            return {'class': 'TriggeredAbility', 'java': cls,
                    'on': {'e': 'life_paid', 'who': 'you'},
                    'effects': [self.effect(args[0])], 'optional': False}
        if cls == 'PutIntoGraveFromBattlefieldSourceTriggeredAbility' and len(args) == 3 \
                and args[1].strip() in ('true', 'false') and args[2].strip() in ('true', 'false'):
            return {'class': 'TriggeredAbility', 'java': cls,
                    'on': {'e': 'dies_owner' if args[2].strip() == 'true' else 'dies'},
                    'effects': [self.effect(args[0])], 'optional': args[1].strip() == 'true'}
        if cls == 'OneOrMoreDiceRolledTriggeredAbility' and len(args) in (1, 2):
            return {'class': 'TriggeredAbility',
                    'java': cls,
                    'on': {'e': 'one_or_more_dice_rolled', 'who': 'you'},
                    'effects': [self.effect(args[0])],
                    'optional': len(args) == 2 and args[1].strip() == 'true',
                    'rule': 'Whenever you roll one or more dice, '}
        if cls == 'EntersBattlefieldAllTriggeredAbility' and len(args) == 4 and args[0].strip() in ('Zone.BATTLEFIELD', 'Zone.COMMAND') \
                and args[3].strip() in ('true', 'false'):
            args = args[1:]
        # (Zone.GRAVEYARD, effect, filter, optional): it triggers from its owner's graveyard (Prized Amalgam)
        if cls == 'EntersBattlefieldAllTriggeredAbility' and len(args) == 4 and args[0].strip() == 'Zone.GRAVEYARD' \
                and args[3].strip() in ('true', 'false'):
            self.trigger_zone = 'Zone.GRAVEYARD'
            try:
                a = self.ability('new ' + cls + '(' + ','.join(args[1:]) + ')')
            finally:
                self.trigger_zone = None
            a['on']['graveyard'] = True
            return a
        if cls == 'EntersBattlefieldAllTriggeredAbility' and len(args) == 5 and args[0].strip() == 'Zone.BATTLEFIELD' \
                and args[4].strip() in ('SetTargetPointer.PERMANENT', 'SetTargetPointer.PLAYER', 'SetTargetPointer.NONE') \
                and args[3].strip() in ('true', 'false'):
            return triggered({'class': cls, 'effects': [self.effect(args[1])], 'filter': self.filter(args[2]),
                              'optional': args[3].strip() == 'true',
                              'set_target_pointer': args[4].strip() == 'SetTargetPointer.PERMANENT',
                              'set_target_pointer_player': args[4].strip() == 'SetTargetPointer.PLAYER'})
        if cls in STEP_TRIGGERS and args and not args[0].strip().startswith('TargetController.'):
            args = ['TargetController.YOU'] + args
        # `AtStepTriggeredAbility.checkTrigger`: EACH_PLAYER is ANY (Fevered Visions)
        if cls in STEP_TRIGGERS and args and args[0].strip() == 'TargetController.EACH_PLAYER':
            args = ['TargetController.ANY'] + args[1:]
        if cls == 'SpellCastControllerTriggeredAbility' and len(args) == 2:
            args = [args[0], 'StaticFilters.FILTER_SPELL_A', args[1]]
        # opus: a cast trigger for instants and sorceries, its extra effect if five or more mana was spent on the spell
        # (main, extra, text, doInstead): with doInstead, the extra effect instead of the main one
        if cls == 'OpusAbility' and len(args) == 4 and args[3].strip() in ('true', 'false'):
            if args[3].strip() == 'false':
                a = self.ability('new SpellCastControllerTriggeredAbility(' + args[0]
                                 + ', StaticFilters.FILTER_SPELL_AN_INSTANT_OR_SORCERY, false)')
                a['effects'].append({'class': 'ConditionalOneShotEffect', 'effect': self.effect(args[1]),
                                     'condition': {'c': 'opus'}})
            else:
                a = self.ability('new SpellCastControllerTriggeredAbility(' + args[1]
                                 + ', StaticFilters.FILTER_SPELL_AN_INSTANT_OR_SORCERY, false)')
                a['effects'] = [{'class': 'ConditionalOneShotEffect', 'effect': a['effects'][0],
                                 'otherwise': self.effect(args[0]), 'condition': {'c': 'opus'}}]
            a['java'] = cls
            return a
        if cls == 'CantAttackOrBlockAloneAbility' and not args:
            return {'class': 'SimpleStaticAbility', 'java': cls,
                    'effects': [{'class': 'CantAttackAloneSourceEffect'}, {'class': 'CantBlockAloneSourceEffect'}]}
        # Devourer of Destiny: revealed from the opening hand, its first-upkeep trigger (the host asks it)
        if cls == 'ChancellorAbility' and len(args) == 2 and args[0].strip() == 'new DevourerOfDestinyTriggeredAbility()':
            return {'class': 'ChancellorAbility', 'java': cls}
        if cls == 'ChancellorAbility' and len(args) in (1, 2):
            c_map = {
                'new ChancellorOfTheAnnexEffect()': ('annex', None),
                'new ChancellorOfTheDrossDelayedTriggeredAbility()': (
                    'dross', {'class': 'DrainOpponentsEffect', 'amount': 3}),
                'new ChancellorOfTheForgeDelayedTriggeredAbility()': (
                    'forge', {'class': 'CreateTokenEffect', 'token': token('PhyrexianGoblinHasteToken'), 'amount': 1}),
                'new ChancellorOfTheSpiresDelayedTriggeredAbility()': (
                    'spires', {'class': 'MillCardsEachPlayerEffect', 'amount': 7, 'who': 'opponent'}),
                'new ChancellorOfTheTangleDelayedTriggeredAbility()': (
                    'tangle', {'class': 'BasicManaEffect', 'colored': [0, 0, 0, 0, 1]}),
                'new ProvidenceDelayedTriggeredAbility()': (
                    'providence', {'class': 'SetControllerLifeEffect', 'amount': 26}),
                'new SphinxOfForesightDelayedTriggeredAbility()': (
                    'sphinx', {'class': 'ScryEffect', 'amount': 3}),
            }
            if args[0].strip() in c_map:
                kind, eff = c_map[args[0].strip()]
                out_c = {'class': 'ChancellorRevealAbility', 'java': cls, 'kind': kind}
                if eff is not None:
                    out_c['effect'] = eff
                return out_c
        # Gemstone Caverns: "{T}: Add {C}. If this has a luck counter on it, instead add one mana of any color."
        if cls == 'ConditionalManaAbility' and len(args) == 3 and 'SourceHasCounterCondition(CounterType.LUCK)' in args[1] \
                and args[2].strip() == 'new TapSourceCost()':
            return {'class': 'ColorlessManaAbility', 'java': cls, 'any_color_with': 'luck'}
        # Ugin's Labyrinth: "{T}: Add {C}. If a card is exiled with this, add {C}{C} instead."
        if cls == 'SimpleManaAbility' and len(args) == 3 and 'UginsLabyrinthCondition.instance' in args[1] \
                and args[2].strip() == 'new TapSourceCost()':
            return {'class': 'ColorlessManaAbility', 'java': cls, 'two_if_exiled': True}
        # Eldrazi Temple: "{T}: Add {C}{C}. Spend this mana only to cast colorless Eldrazi spells …"
        if cls == 'ConditionalColorlessManaAbility' and [a.strip() for a in args] == \
                ['new TapSourceCost()', '2', 'new EldraziTempleManaBuilder()']:
            return {'class': 'ConditionalManaAbility', 'java': cls, 'colorless': True, 'amount': 2, 'filter_abilities': True,
                    'filter': [{'p': 'colorless'}, {'p': 'subtype', 's': 'Eldrazi'}]}
        # adapt N: "{cost}: if this has no +1/+1 counters, put N on it"
        if cls == 'AdaptAbility' and len(args) == 2 and re.fullmatch(r'\d+', args[0].strip()) \
                and re.fullmatch(r'"[^"]*"', args[1].strip()):
            return {'class': 'SimpleActivatedAbility', 'java': cls,
                    'effects': [{'class': 'AdaptEffect', 'amount': int(args[0])}],
                    'cost': [{'class': 'ManaCost', 'cost': args[1].strip()[1:-1]}]}
        # "whenever a +1/+1 counter is put on this, you may draw a card" (once for each counter)
        if cls == 'FathomMageTriggeredAbility' and not args:
            return {'class': 'TriggeredAbility', 'java': cls, 'on': {'e': 'counter_added_source', 'counter': '+1/+1'},
                    'effects': [{'class': 'DrawCardSourceControllerEffect', 'amount': 1}], 'optional': True}
        # Bloodcrazed Hoplite: "whenever a +1/+1 counter is put on this, remove a +1/+1 counter from target creature
        # an opponent controls" (once for each counter; the target is the card's `addTarget`)
        if cls == 'BloodcrazedHopliteTriggeredAbility' and not args:
            return {'class': 'TriggeredAbility', 'java': cls, 'on': {'e': 'counter_added_source', 'counter': '+1/+1'},
                    'effects': [self.effect('new RemoveCounterTargetEffect(CounterType.P1P1.createInstance())')]}
        # Midnight Clock: "When the twelfth hour counter is put on this, shuffle your hand and graveyard into your
        # library, then draw seven cards. Exile this." (`COUNTER_ADDED`, from any zone: `Zone.ALL`)
        if cls == 'MidnightClockTriggeredAbility' and not args:
            return {'class': 'TriggeredAbility', 'java': cls,
                    'on': {'e': 'counter_added_source', 'counter': 'hour', 'threshold': 12},
                    'effects': [self.effect('new ShuffleHandGraveyardIntoLibraryEffect()'),
                                self.effect('new DrawCardSourceControllerEffect(7).concatBy(", then")'),
                                self.effect('new ExileSourceEffect()')]}
        # Zhur-Taa Druid: "whenever you tap {this} for mana, it deals 1 damage to each opponent." (`TAPPED_FOR_MANA`,
        # not a mana ability; `withRuleTextReplacement` makes the effect's "{this}" "it")
        if cls == 'ZhurTaaDruidAbility' and not args:
            return {'class': 'TriggeredAbility', 'java': cls, 'on': {'e': 'tapped_for_mana'}, 'optional': False,
                    'effects': [self.effect('new DamagePlayersEffect(1,TargetController.OPPONENT)')],
                    'rule': 'Whenever you tap {this} for mana, it deals 1 damage to each opponent.'}
        # U.S.S. Enterprise-D: "whenever one or more charge counters are put on {this} for the first time each turn"
        # (`COUNTERS_ADDED` on this, `ChargeCountersAddedFirstTimeWatcher`: the first such event this turn)
        if cls == 'USSEnterpriseDGalaxyClassTriggeredAbility' and not args:
            return {'class': 'TriggeredAbility', 'java': cls, 'optional': False,
                    'on': {'e': 'counters_added_all', 'filter': [{'p': 'not', 'x': {'p': 'another'}}],
                           'counter': 'charge', 'who': 'any', 'first_time': True},
                    'effects': [self.effect('new ExileTopXMayPlayUntilEffect(1,Duration.EndOfTurn)')],
                    'rule': 'Whenever one or more charge counters are put on {this} for the first time each turn, '
                            'exile the top card of your library. You may play that card this turn.'}
        # Hooded Blightfang: "whenever a creature you control with deathtouch deals damage to a planeswalker, destroy
        # that planeswalker." (`DAMAGED_PERMANENT`, the source of the card's `filter`, a target pointer at the
        # planeswalker)
        if cls == 'HoodedBlightfangTriggeredAbility' and not args:
            return {'class': 'TriggeredAbility', 'java': cls,
                    'on': {'e': 'damaged_permanent', 'of': 'source_to', 'source_filter': self.filter('filter'),
                           'filter': self.filter('StaticFilters.FILTER_PERMANENT_PLANESWALKER')},
                    'optional': False, 'set_target_pointer': True,
                    'effects': [self.effect('new DestroyTargetEffect()')],
                    'rule': 'Whenever a creature you control with deathtouch deals damage to a planeswalker, '
                            'destroy that planeswalker.'}
        # Zagras, Thief of Heartbeats: "whenever a creature you control deals combat damage to a planeswalker, destroy
        # that planeswalker." Java's `checkTrigger` asks that the damage's source is a planeswalker (not the damaged
        # permanent), and destroys whatever permanent it damaged: a creature you control that's also a planeswalker
        if cls == 'ZagrasThiefOfHeartbeatsTriggeredAbility' and not args:
            return {'class': 'TriggeredAbility', 'java': cls,
                    'on': {'e': 'damaged_permanent', 'of': 'source_to', 'combat': True,
                           'source_filter': [{'p': 'type', 't': 'CREATURE'}, {'p': 'type', 't': 'PLANESWALKER'},
                                             {'p': 'controller', 'who': 'you'}]},
                    'optional': False, 'set_target_pointer': True,
                    'effects': [self.effect('new DestroyTargetEffect()')],
                    'rule': 'Whenever a creature you control deals combat damage to a planeswalker, '
                            'destroy that planeswalker.'}
        if cls == 'NeyithOfTheDireHuntTriggeredAbility' and not args:
            return {'class': 'TriggeredAbility', 'java': cls, 'on': {'e': 'fight_or_becomes_blocked'},
                    'effects': [{'class': 'DrawCardSourceControllerEffect', 'amount': 1}], 'optional': False}
        # a Plan's "when the Nth plan counter is put on {this}, sacrifice it. When you do, …" (`COUNTER_ADDED`, the
        # counter that makes it N: Midnight Clock's form; its effect `DoWhenCostPaid(reflexive, SacrificeSourceCost,
        # "Sacrifice {this}?", false)`)
        if cls == 'PlanCounterThresholdTriggeredAbility' and len(args) == 2 and re.fullmatch(r'\d+', args[0].strip()):
            return {'class': 'TriggeredAbility', 'java': cls,
                    'on': {'e': 'counter_added_source', 'counter': 'plan', 'threshold': int(args[0])},
                    'effects': [self.effect('new DoWhenCostPaid(' + args[1].strip() + ', new SacrificeSourceCost()'
                                            '.setText("sacrifice it"), "Sacrifice {this}?", false)')]}
        # "whenever one or more +1/+1 counters are put on this"
        if cls == 'OneOrMoreCountersAddedTriggeredAbility' and len(args) in (1, 2):
            return {'class': 'TriggeredAbility', 'java': cls, 'on': {'e': 'counters_added_source', 'counter': '+1/+1'},
                    'effects': [self.effect(args[0])], 'optional': len(args) == 2 and args[1].strip() == 'true'}
        # the predefined token abilities
        if cls == 'FoodAbility' and not args:
            return {'class': 'SimpleActivatedAbility', 'java': cls, 'effects': [{'class': 'GainLifeEffect', 'amount': 3}],
                    'cost': [{'class': 'ManaCost', 'cost': '{2}'}, {'class': 'TapSourceCost'},
                             {'class': 'SacrificeSourceCost'}],
                    'rule': '{2}, {T}, Sacrifice {this}: You gain 3 life.'}
        if cls == 'ClueAbility' and args in (['true'], ['false']):
            who = '{this}' if args == ['true'] else 'this artifact'
            return {'class': 'SimpleActivatedAbility', 'java': cls,
                    'effects': [{'class': 'DrawCardSourceControllerEffect', 'amount': 1}],
                    'cost': [{'class': 'ManaCost', 'cost': '{2}'}, {'class': 'SacrificeSourceCost'}],
                    'rule': f'{{2}}, Sacrifice {who}: Draw a card.'}
        if cls == 'TreasureAbility' and args in (['true'], ['false']):
            return {'class': 'AnyColorManaAbility', 'java': cls, 'cost': [{'class': 'SacrificeSourceCost'}]}
        # crew N: tap creatures with total power N: this becomes an artifact creature until end of turn
        if cls == 'CrewAbility' and len(args) == 1 and re.fullmatch(r'\d+', args[0].strip()):
            return {'class': 'SimpleActivatedAbility', 'java': cls,
                    'effects': [{'class': 'AddCardTypeSourceEffect', 'types': ['ARTIFACT', 'CREATURE'],
                                 'duration': 'EndOfTurn'}],
                    'cost': [{'class': 'CrewCost', 'value': int(args[0])}]}
        # "you may cast this spell as though it had flash if …" (`Zone.ALL`): flash always, and the cast undone off
        # its main phase while the condition doesn't hold (`CantFlashUnlessConditionEffect`, a handler that gets the
        # condition in its effect)
        if cls == 'CastAsThoughItHadFlashIfConditionAbility' and len(args) == 2:
            cond = self.condition(args[0])
            return {'class': 'SimpleStaticAbility', 'java': cls, 'effects': [
                {'class': 'CardStatic', 'handler': 'CastAsThoughItHadFlashIfConditionAbility'},
                {'class': 'CardStatic', 'handler': 'CantFlashUnlessConditionEffect', 'effects': [
                    {'class': 'ConditionalAsThoughEffect', 'effect': {'class': 'CastAsThoughItHadFlashSourceEffect'},
                     'condition': cond}]}]}
        # "cast this spell only if …" (`Zone.ALL`): a cast rule of the card's own while the condition doesn't hold
        # (`CastOnlyIfConditionIsTrueEffect`, a handler that gets the condition in its effect)
        if cls == 'CastOnlyIfConditionIsTrueAbility' and (len(args) == 1 or (len(args) == 2 and re.fullmatch(r'"[^"]*"', args[1].strip()))):
            return {'class': 'SimpleStaticAbility', 'java': cls, 'effects': [
                {'class': 'CardStatic', 'handler': 'CastOnlyIfConditionIsTrueEffect', 'effects': [
                    {'class': 'ConditionalOneShotEffect', 'condition': self.condition(args[0])}]}]}
        if cls == 'AnyColorManaAbility' and not args:
            return {'class': cls, 'java': cls}
        # "{1}, {T}: Add one mana of any color" (its {T} added after), "Tap an untapped legendary creature you control:
        # Add one mana of any color" (Relic of Legends): the cost alone, no tapping
        if cls == 'AnyColorManaAbility' and (
                len(args) == 1 and args[0].strip() != 'new TapSourceCost()'
                or len(args) == 3 and args[2].strip() == 'false') \
                and re.fullmatch(
                    r'new (GenericManaCost|ManaCostsImpl<>|TapTargetCost|SacrificeSourceCost|'
                    r'ColoredManaCost|RemoveCountersSourceCost|SacrificeTargetCost)\(.*\)',
                    args[0].strip(), re.S):
            return {'class': cls, 'java': cls, 'cost': [self.cost(args[0])], 'no_tap': True}
        if cls == 'AnyColorManaAbility' and [a.strip() for a in args] == ['new TapSourceCost()']:
            return {'class': cls, 'java': cls}
        # "{T}: Add {G} for each …"
        if cls == 'DynamicManaAbility' and len(args) == 3 and re.fullmatch(r'"[^"]*"(?:\s*\+\s*[\w.]+\(\))?', args[2].strip()):
            args = args[:2]
        if cls == 'DynamicManaAbility' and len(args) in (2, 3) \
                and (n := re.fullmatch(r'Mana\.(White|Blue|Black|Red|Green|Colorless)Mana\(1\)', args[0].strip())):
            out = {'class': cls, 'java': cls, 'amount': self.amount(args[1])}
            if n.group(1) != 'Colorless':
                out['color'] = COLOR_LETTERS[n.group(1)]
            # a cost instead of tapping (tapping added after, Cabal Stronghold)
            if len(args) == 3:
                cost = self.cost(args[2])
                if cost.get('class') == 'TapSourceCost':
                    return out
                out['cost'], out['no_tap'] = [cost], True
            return out
        if cls == 'SimpleManaAbility' and len(args) == 3 and args[0].strip() == 'Zone.HAND' \
                and args[2].strip() == 'new ExileSourceFromHandCost()' \
                and (n := re.fullmatch(r'Mana\.(White|Blue|Black|Red|Green)Mana\((\d+)\)', args[1].strip())):
            return {'class': 'HandManaAbility', 'java': cls, 'color': COLOR_LETTERS[n.group(1)],
                    'amount': int(n.group(2)), 'cost': [{'class': 'ExileSourceFromHandCost'}]}
        if cls == 'SimpleManaAbility' and len(args) == 3 and args[0].strip() == 'Zone.BATTLEFIELD' \
                and args[2].strip() == 'new TapSourceCost()':
            if (n := re.fullmatch(r'new AddManaOfAnyColorEffect\((\d+)\)', args[1].strip())):
                return {'class': 'AnyColorManaAbility', 'java': cls, 'amount': int(n.group(1))}
            if (n := re.fullmatch(r'Mana\.ColorlessMana\((\d+)\)', args[1].strip())):
                return {'class': 'ColorlessManaAbility', 'java': cls, 'amount': int(n.group(1))}
        # Elfhame Druid: "{T}: Add {G}{G}. Spend this mana only to cast kicked spells."
        if cls == 'ConditionalColoredManaAbility' and [a.strip() for a in args] == \
                ['new TapSourceCost()', 'Mana.GreenMana(2)', 'new ElfhameDruidManaBuilder()']:
            return {'class': 'ConditionalManaAbility', 'java': cls, 'color': 'G', 'amount': 2, 'filter': [{'p': 'kicked_spell'}]}
        # "{T}: Add {G}. If <condition>, add {G}{G} instead" (Leafkin Druid)
        if cls == 'SimpleManaAbility' and len(args) in (2, 3) and args[-1].strip() == 'new TapSourceCost()' \
                and (len(args) == 2 or args[0].strip() == 'Zone.BATTLEFIELD') \
                and (n := re.fullmatch(r'new ConditionalManaEffect\(new BasicManaEffect\(Mana\.(White|Blue|Black|Red|Green)Mana\((\d+)\)\),'
                                       r'new BasicManaEffect\(Mana\.(White|Blue|Black|Red|Green)Mana\((\d+)\)\),(.*?),"[^"]*"(?:\+"[^"]*")*\)',
                                       canonical(args[-2]))):
            return {'class': 'ConditionalColorManaAbility', 'java': cls, 'color': COLOR_LETTERS[n.group(1)],
                    'amount': int(n.group(2)), 'otherwise': COLOR_LETTERS[n.group(3)], 'otherwise_amount': int(n.group(4)),
                    'condition': self.condition(n.group(5))}
        # "{T}: Add one mana of the chosen color"
        if cls == 'SimpleManaAbility' and [a.strip() for a in args] == ['new AddManaChosenColorEffect()', 'new TapSourceCost()']:
            return {'class': 'ChosenColorManaAbility', 'java': cls, 'amount': 1}
        # "{T}: Add N mana of any one color"
        if cls == 'SimpleManaAbility' and len(args) == 2 and args[1].strip() == 'new TapSourceCost()' \
                and (n := re.fullmatch(r'new AddManaOfAnyColorEffect\((\d+)\)', args[0].strip())):
            return {'class': 'AnyColorManaAbility', 'java': cls, 'amount': int(n.group(1))}
        # Cavern of Souls: any color, for a creature spell of the chosen type, which then can't be countered
        if cls == 'ConditionalAnyColorManaAbility' and [a.strip() for a in args] == \
                ['new TapSourceCost()', '1', 'new CavernOfSoulsManaBuilder()', 'true']:
            return {'class': 'ConditionalManaAbility', 'java': cls, 'filter': [{'p': 'type', 't': 'CREATURE'}],
                    'chosen_type': True, 'cant_counter': True}
        # "Add one mana of any color. Spend this mana only to cast an instant or sorcery spell."
        if cls == 'ConditionalAnyColorManaAbility' and [a.strip() for a in args] == ['1', 'new InstantOrSorcerySpellManaBuilder()']:
            return {'class': 'ConditionalManaAbility', 'java': cls, 'amount': 1,
                    'filter': [{'p': 'or', 'xs': [type_pred('INSTANT'), type_pred('SORCERY')]}]}
        # Castle Garenbrig: "{2}{G}{G}, {T}: Add six {G}. Spend this mana only to cast creature spells or activate
        # abilities of creatures."
        if cls == 'ConditionalColoredManaAbility' and len(args) == 3 \
                and args[2].strip() == 'new CastleGarenbrigManaBuilder()' \
                and (c := re.fullmatch(r'new ManaCostsImpl<>\("(\{[^"]*\})"\)', args[0].strip())) \
                and (n := re.fullmatch(r'Mana\.GreenMana\((\d+)\)', args[1].strip())):
            return {'class': 'ConditionalManaAbility', 'java': cls, 'color': 'G', 'amount': int(n.group(1)),
                    'filter': [{'p': 'type', 't': 'CREATURE'}], 'creature_abilities': True,
                    'cost': [{'class': 'ManaCost', 'cost': c.group(1)}]}
        # an Eldrazi Spawn or Scion: "Sacrifice this creature: Add {C}." (it doesn't tap)
        if cls == 'SimpleManaAbility' and len(args) == 3 and args[0].strip() == 'Zone.BATTLEFIELD' \
                and args[1].strip() == 'Mana.ColorlessMana(1)' and self.strip_setters(args[2].strip()) == 'new SacrificeSourceCost()':
            return {'class': 'ColorlessManaAbility', 'java': cls, 'cost': [{'class': 'SacrificeSourceCost'}], 'no_tap': True}
        # Arena of Glory: "{R}, {T}, Exert: Add {R}{R}" (its other costs and effect added after)
        if cls == 'SimpleManaAbility' and len(args) == 2 \
                and (n := re.fullmatch(r'new BasicManaEffect\(Mana\.(White|Blue|Black|Red|Green)Mana\((\d+)\)\)', args[0].strip())) \
                and (c := re.fullmatch(r'new ManaCostsImpl<>\("(\{[^"]*\})"\)', args[1].strip())):
            return {'class': 'ColoredManaAbility', 'java': cls, 'color': COLOR_LETTERS[n.group(1)],
                    'amount': int(n.group(2)), 'no_tap': True, 'cost': [{'class': 'ManaCost', 'cost': c.group(1)}]}
        # Heritage Druid: "Tap three untapped Elves you control: Add {G}{G}{G}." (it doesn't tap itself)
        if cls == 'SimpleManaAbility' and len(args) == 3 and args[0].strip() == 'Zone.BATTLEFIELD' \
                and re.fullmatch(r'new HeritageDruidManaEffect\(\w+\)', args[1].strip()) \
                and args[2].strip().startswith('new TapTargetCost('):
            return {'class': 'ColoredManaAbility', 'java': cls, 'color': 'G', 'amount': 3, 'no_tap': True,
                    'cost': [self.cost(args[2])]}
        # "{T}: Add {R}. Spend this mana only to cast a creature spell."
        if cls in ('ConditionalColoredManaAbility', 'ConditionalAnyColorManaAbility') and len(args) == 2 \
                and (b := re.fullmatch(r'new ConditionalSpellManaBuilder\((.*)\)', args[1].strip(), re.S)):
            if cls == 'ConditionalColoredManaAbility':
                n = re.fullmatch(r'Mana\.(White|Blue|Black|Red|Green)Mana\(1\)', args[0].strip())
                if n:
                    return {'class': 'ConditionalManaAbility', 'java': cls, 'color': COLOR_LETTERS[n.group(1)],
                            'filter': self.filter(b.group(1))}
            elif re.fullmatch(r'\d+', args[0].strip()):
                n = int(args[0])
                out = {'class': 'ConditionalManaAbility', 'java': cls, 'amount': n,
                       'filter': self.filter(b.group(1))}
                if n > 1:
                    out['combination'] = True
                return out
        # "{T}: Add {R}. Activate only if …"
        if cls == 'ActivateIfConditionManaAbility' and len(args) == 4 and args[0] == 'Zone.BATTLEFIELD' \
                and args[2] == 'new TapSourceCost()':
            n = re.fullmatch(r'new BasicManaEffect\(Mana\.(White|Blue|Black|Red|Green)Mana\(1\)\)', args[1])
            if n:
                return {'class': cls, 'java': cls, 'color': COLOR_LETTERS[n.group(1)],
                        'condition': self.condition(args[3])}
            if args[1] in ('new AddManaOfAnyColorEffect()', 'new AddManaOfAnyColorEffect(1)'):
                return {'class': 'ActivateIfConditionAnyColorManaAbility', 'java': cls, 'cost': [],
                        'condition': self.condition(args[3])}
        # enters with counters: a replacement effect, as `EntersBattlefieldAbility` with `AddCountersSourceEffect`
        if cls == 'EntersBattlefieldWithCountersAbility' and len(args) in (1, 2):
            return {'class': 'EntersBattlefieldAbility', 'java': cls,
                    'effects': [{'class': 'AddCountersSourceEffect', 'counter': self.value('counter', args[0])}]}
        # `+N: …`: sorcery speed, paid with loyalty counters
        # -X: X announced up to its loyalty, then that many loyalty counters removed (`PayVariableLoyaltyCost`)
        if cls == 'LoyaltyAbility' and len(args) == 1:
            return {'class': cls, 'java': cls, 'effects': [self.effect(args[0])],
                    'cost': [{'class': 'PayVariableLoyaltyCost'}]}
        if cls == 'LoyaltyAbility' and len(args) == 2:
            n = re.fullmatch(r'[+-]?\d+', args[1].strip())
            if not n:
                raise Unsupported('loyalty cost ' + args[1])
            return {'class': cls, 'java': cls, 'effects': [self.effect(args[0])],
                    'cost': [{'class': 'PayLoyaltyCost', 'amount': int(args[1].strip())}]}
        if cls == 'GainLifeControllerTriggeredAbility' and len(args) == 5 and args[0].strip() in ('Zone.BATTLEFIELD', 'Zone.COMMAND'):
            args = args[1:]
        # an emblem's cast trigger (the command zone is where emblems are)
        if cls == 'SpellCastControllerTriggeredAbility' and len(args) == 5 and args[0].strip() == 'Zone.COMMAND':
            args = args[1:]
        # "whenever you cast a spell from exile" (`fromZone`): the spell's filter, cast from there
        if cls == 'SpellCastControllerTriggeredAbility' and len(args) == 6 and args[0].strip() == 'Zone.BATTLEFIELD' \
                and args[4].strip() == 'SetTargetPointer.NONE' \
                and (z := re.fullmatch(r'Zone\.(GRAVEYARD|EXILED|HAND)', args[5].strip())):
            a = self.ability('new SpellCastControllerTriggeredAbility(' + ','.join(args[1:4]) + ')')
            a['on']['filter'] = a['on']['filter'] + [
                {'p': 'cast_from', 'zone': {'GRAVEYARD': 'graveyard', 'EXILED': 'exile', 'HAND': 'hand'}[z.group(1)]}]
            return a
        # `(zone, effect, filter, optional, setTargetPointer[, fromZone])`: from the battlefield or a graveyard (the
        # card triggers while it's there), pointing at the spell or not, only for spells cast from a zone
        if cls == 'SpellCastControllerTriggeredAbility' and len(args) in (5, 6) \
                and args[0].strip() in ('Zone.BATTLEFIELD', 'Zone.GRAVEYARD') \
                and args[4].strip() in ('SetTargetPointer.NONE', 'SetTargetPointer.SPELL') \
                and (len(args) == 5 or re.fullmatch(r'Zone\.(GRAVEYARD|EXILED|HAND)', args[5].strip())) \
                and not (args[0].strip() == 'Zone.BATTLEFIELD' and len(args) == 5):
            filt = 'StaticFilters.FILTER_SPELL_A' if args[2].strip() == 'null' else args[2]
            a = self.ability('new SpellCastControllerTriggeredAbility(' + ','.join([args[1], filt, args[3]]) + ')')
            if len(args) == 6:
                z = args[5].strip()[len('Zone.'):]
                a['on']['filter'] = a['on']['filter'] + [
                    {'p': 'cast_from', 'zone': {'GRAVEYARD': 'graveyard', 'EXILED': 'exile', 'HAND': 'hand'}[z]}]
            if args[4].strip() == 'SetTargetPointer.SPELL':
                a['set_target_pointer'] = True
            if args[0].strip() == 'Zone.GRAVEYARD':
                a['on']['e'] = 'spell_cast_in_graveyard'
            return a
        # the spell a cast trigger points at only gives Shark Typhoon its X (the engine's X for cast triggers)
        if cls == 'SpellCastControllerTriggeredAbility' and len(args) == 4 \
                and args[0].strip() == 'new SharkTyphoonCastEffect()' and args[3].strip() == 'SetTargetPointer.SPELL':
            args = args[:3] + ['SetTargetPointer.NONE']
        # `SetTargetPointer.SPELL`: its effects point at the spell cast ("copy that spell")
        if cls == 'SpellCastControllerTriggeredAbility' and len(args) == 4 and args[3].strip() == 'SetTargetPointer.SPELL':
            a = self.ability('new SpellCastControllerTriggeredAbility(' + ','.join(args[:3]) + ')')
            a['set_target_pointer'] = True
            return a
        # "when you do, …": its targets are added after (`DoWhenCostPaid`)
        if cls == 'ReflexiveTriggeredAbility' and len(args) == 2 and args[1].strip() == 'false':
            return {'class': 'Reflexive', 'effects': [self.effect(args[0])], 'targets': []}
        # with its own text (`getRule`: the text with its first letter upper case, and a period)
        if cls == 'ReflexiveTriggeredAbility' and len(args) == 3 and args[1].strip() == 'false' \
                and (r := re.fullmatch(r'"([^"]*)"', canonical(args[2]).replace('"+"', ''))):
            return {'class': 'Reflexive', 'effects': [self.effect(args[0])], 'targets': [],
                    'rule': r.group(1)[:1].upper() + r.group(1)[1:] + '.'}
        # "when that creature dies this turn, …": its text is the spell's sentence that starts so
        if cls == 'WhenTargetDiesDelayedTriggeredAbility' and len(args) in (1, 2) \
                and (len(args) == 1 or args[1].strip() in ('SetTargetPointer.NONE', 'SetTargetPointer.PLAYER')):
            # (an effect whose own text is more than one sentence is the whole text after the phrase: End-Blaze
            # Epiphany's "…, then choose a card exiled this way. Until the end of your next turn, …")
            t = re.search(r'\.setText\(((?:"(?:[^"\\]|\\.)*"\+?)+)\)$', canonical(args[0]))
            text = ''.join(re.findall(r'"((?:[^"\\]|\\.)*)"', t.group(1))) if t else ''
            rule = 'When that creature dies this turn, ' + text + '.' if '. ' in text \
                else RULE_FROM + 'When that creature dies this turn, >'
            return {'class': 'WhenTargetDiesDelayed', 'effects': [self.effect(args[0])],
                    'rule': rule,
                    'to_player': len(args) == 2 and args[1].strip() == 'SetTargetPointer.PLAYER'}
        # (effect, Duration.EndOfTurn, SetTargetPointer.NONE, true): "when that creature dies under your control this
        # turn" (the spell's text may say "when it dies …"); (effect, SetTargetPointer.PERMANENT) for a card's own
        # effect, which reads the creature that died (`StackItem::died`)
        only = len(args) == 4 and args[1].strip() == 'Duration.EndOfTurn' and args[2].strip() == 'SetTargetPointer.NONE' \
            and args[3].strip() == 'true'
        own = len(args) == 2 and args[1].strip() == 'SetTargetPointer.PERMANENT'
        card_ptr = (len(args) == 2 and args[1].strip() == 'SetTargetPointer.CARD') or (
            len(args) >= 3 and args[1].strip() == 'Duration.EndOfTurn' and args[2].strip() == 'SetTargetPointer.CARD'
        )
        only_card = card_ptr and len(args) == 4 and args[3].strip() == 'true'
        if cls == 'WhenTargetDiesDelayedTriggeredAbility' and (only or own or card_ptr):
            e = self.effect(args[0])
            if own and e.get('class') != 'CardEffect':
                raise Unsupported('WhenTargetDiesDelayedTriggeredAbility pointing at the permanent')
            phrase = 'When that creature dies%s this turn, ' % (' under your control' if (only or only_card) else '')
            out = {'class': 'WhenTargetDiesDelayed', 'effects': [e], 'to_player': False,
                   'rule': RULE_FROM + phrase + '\x00' + r'When (?:that creature|it) dies%s this turn, '
                   % (' under your control' if (only or only_card) else '') + '>'}
            if only or only_card:
                out['only_controlled'] = True
            if card_ptr:
                out['to_card'] = True
            if own:
                out['to_permanent'] = True
            return out
        # "at the beginning of your next main phase, …" (the effect's own text after it)
        if cls == 'AtTheBeginOfMainPhaseDelayedTriggeredAbility' and len(args) == 4 and args[1].strip() == 'false' \
                and args[2].strip() == 'TargetController.YOU':
            phase = {'PhaseSelection.NEXT_MAIN': ('main', 'next main phase'),
                     'PhaseSelection.NEXT_MAIN_THIS_TURN': ('main_this_turn', 'next main phase this turn'),
                     'PhaseSelection.NEXT_PRECOMBAT_MAIN': ('precombat', 'next first main phase'),
                     'PhaseSelection.NEXT_POSTCOMBAT_MAIN': ('postcombat', 'next postcombat main phase')}.get(
                re.sub(r'^AtTheBeginOfMainPhaseDelayedTriggeredAbility\.', '', args[3].strip()))
            m = re.fullmatch(r'new AddManaToManaPoolSourceControllerEffect\(Mana\.(Red|Green|Blue|White|Black|Colorless|Generic)Mana\((\d+)\)\)',
                             canonical(args[0].strip()))
            if phase is None or not m:
                raise Unsupported(cls + ' ' + args[0][:60])
            n = int(m.group(2))
            # (generic mana goes to the pool as colorless; `Mana.toString` writes it "{2}")
            if m.group(1) == 'Generic':
                effect, text = {'class': 'BasicManaEffect', 'colored': [0] * 5, 'colorless': n}, '{%d}' % n
            else:
                sym = {'Red': 'R', 'Green': 'G', 'Blue': 'U', 'White': 'W', 'Black': 'B', 'Colorless': 'C'}[m.group(1)]
                effect, text = self.effect(args[0]), '{%s}' % sym * n
            return {'class': 'NextMainDelayed', 'effects': [effect], 'phase': phase[0],
                    'rule': 'At the beginning of your %s, add %s.' % (phase[1], text)}
        if cls == 'AtTheBeginOfNextUpkeepDelayedTriggeredAbility' and (
                len(args) == 1 or (len(args) == 2 and args[1].strip() == 'Duration.OneUse')) \
                and (m := re.fullmatch(r'new DrawCardSourceControllerEffect\((\d+)(?:,false)?\)',
                                       canonical(args[0].strip()))):
            n = int(m.group(1))
            words = {1: 'a', 2: 'two', 3: 'three', 4: 'four', 5: 'five'}
            if n in words:
                noun = 'card' if n == 1 else 'cards'
                return {'class': 'NextUpkeepDelayed', 'effects': [self.effect(args[0])],
                        'rule': "Draw %s %s at the beginning of the next turn's upkeep." % (words[n], noun)}
        # "at the beginning of your next upkeep, …": its text is the ability's sentence that starts so
        if cls == 'AtTheBeginOfYourNextUpkeepDelayedTriggeredAbility' and len(args) == 1:
            if (m := re.fullmatch(r'new (\w+)\(\)', args[0].strip())) \
                    and (text := class_static_text(getattr(self, 'source', None), m.group(1))) is not None:
                e = self.effect(args[0])
                if e.get('class') == 'CardEffect':
                    return {'class': 'YourNextUpkeepDelayed', 'effects': [e],
                            'rule': 'At the beginning of your next upkeep, ' + text + '.'}
            return {'class': 'YourNextUpkeepDelayed', 'effects': [self.effect(args[0])],
                    'rule': RULE_FROM + 'At the beginning of your next upkeep, >'}
        if cls == 'PactDelayedTriggeredAbility' and len(args) == 1 \
                and (m := re.fullmatch(r'new ManaCostsImpl<>\("([^"]+)"\)', args[0].strip())):
            cost = m.group(1)
            return {'class': 'YourNextUpkeepDelayed',
                    'effects': [{'class': 'PactEffect', 'cost': cost}],
                    'rule': '<br>At the beginning of your next upkeep, pay %s. If you don\'t, you lose the game.' % cost}
        # "transform {this} at the beginning of the next upkeep" (Archangel Avacyn): `getRule` is the effect's text
        # first, then " at the beginning of the next turn's upkeep."
        if cls == 'AtTheBeginOfNextUpkeepDelayedTriggeredAbility' and len(args) == 1 \
                and args[0].strip() == 'new TransformSourceEffect()':
            return {'class': 'NextUpkeepDelayed', 'effects': [self.effect(args[0])],
                    'rule': "Transform {this} at the beginning of the next turn's upkeep."}
        # a class the card declares, with a handler: its `staticText` is the delayed trigger's text
        if cls == 'AtTheBeginOfNextUpkeepDelayedTriggeredAbility' \
                and len(args) == 1 and (m := re.fullmatch(r'new (\w+)\(\)', args[0].strip())) \
                and (text := class_static_text(getattr(self, 'source', None), m.group(1))) is not None:
            e = self.effect(args[0])
            if e.get('class') != 'CardEffect':
                raise Unsupported('delayed ability ' + args[0])
            return {'class': 'NextUpkeepDelayed', 'effects': [e],
                    'rule': "At the beginning of the next turn's upkeep, " + text + '.'}
        if cls == 'AtTheBeginOfNextUpkeepDelayedTriggeredAbility' and len(args) == 1 \
                and (v := args[0].strip()) in self.vars \
                and (m := re.search(r'\b' + v + r'\.setText\("([^"\\]*)"\);', getattr(self, 'source', None) or '')):
            return {'class': 'NextUpkeepDelayed', 'effects': [self.vars[v]], 'has_targets': True,
                    'rule': m.group(1) + " at the beginning of the next turn's upkeep."}
        if cls == 'AtTheEndOfCombatDelayedTriggeredAbility' and len(args) == 1:
            tp = re.search(r'\.setTriggerPhrase\("([^"]*)"\)', expr)
            phrase = tp.group(1) if tp else 'At end of combat, '
            inner = args[0].strip()
            t = re.fullmatch(r'(new \w+\(.*\))\.setText\("([^"]*)"\)', inner, re.S)
            if t and balanced(t.group(1)):
                eff = self.effect(t.group(1))
                text = t.group(2)
            else:
                eff = self.effect(inner)
                text = ''
            return {'class': 'EndOfCombatDelayed', 'effects': [eff], 'rule': phrase + text,
                    'copy_targets': eff.get('class', '').endswith('TargetEffect')}
        if cls == 'AtTheBeginOfNextEndStepDelayedTriggeredAbility' and len(args) in (1, 2) \
                and (len(args) == 1 or args[1].strip() in ('TargetController.YOU', 'TargetController.ANY')):
            you = len(args) == 2 and args[1].strip() == 'TargetController.YOU'
            phrase = 'At the beginning of your next end step, ' if you else 'At the beginning of the next end step, '
            eff_expr = self.strip_setters(args[0])
            if canonical(eff_expr) in NEXT_END_STEP_TEXTS:
                return {'class': 'NextEndStepDelayed', 'effects': [self.effect(eff_expr)],
                        'rule': phrase + NEXT_END_STEP_TEXTS[canonical(eff_expr)] + '.', 'you': you}
            if eff_expr == 'new UntapLandsEffect(2)':
                return {'class': 'NextEndStepDelayed', 'effects': [self.effect(eff_expr)],
                        'rule': phrase + 'untap up to two lands.', 'you': you}
            if (m := re.fullmatch(r'new (\w+)\(\)', eff_expr)) \
                    and (text := class_static_text(getattr(self, 'source', None), m.group(1))) is not None:
                e = self.effect(eff_expr)
                if e.get('class') != 'CardEffect':
                    raise Unsupported('delayed ability ' + args[0])
                return {'class': 'NextEndStepDelayed', 'effects': [e], 'rule': phrase + text + '.', 'you': you}
            if (v := eff_expr) in self.vars and self.vars[v].get('class') == 'CardEffect' \
                    and (m := re.search(r'\b' + v + r'\.setText\("([^"\\]*)"\);', getattr(self, 'source', None) or '')):
                return {'class': 'NextEndStepDelayed', 'effects': [self.vars[v]],
                        'rule': phrase + m.group(1) + '.', 'you': you}
            if (v := eff_expr) in self.vars and self.vars[v].get('class') == 'FlipCoinEffect' \
                    and '.setTriggerPhrase("")' in expr \
                    and (m := re.search(r'\b' + v + r'\s*=[^;]*?\.setText\("([^"\\]*)"\)', getattr(self, 'source', None) or '', re.S)):
                return {'class': 'NextEndStepDelayed', 'effects': [self.vars[v]],
                        'rule': m.group(1).rstrip('.') + '.', 'you': you}
            e = self.effect(eff_expr)
            return {'class': 'NextEndStepDelayed', 'effects': [e], 'rule': RULE_FROM + phrase + '>', 'you': you}
        if cls == 'GiveManaAbilityAndCastSourceAbility' and len(args) in (1, 2):
            m = re.fullmatch(r'"([WUBRGC]+)"', args[0].strip())
            if not m:
                raise Unsupported(cls + ' ' + args[0])
            colors = m.group(1)
            generic = 2 if len(args) == 1 else int(args[1].strip())
            return {
                'class': 'GiveManaAbilityAndCastSourceAbility',
                'java': 'GiveManaAbilityAndCastSourceAbility',
                'cost': [
                    {'class': 'ManaCost', 'cost': '{%d}' % generic},
                    {'class': 'ExileSourceFromHandCost'},
                ],
                'effects': [{'class': 'GiveManaAbilityAndCastSourceEffect', 'colors': colors}],
                'targets': [self.target('new TargetLandPermanent()')],
            }
        if cls == 'EntwineAbility' and len(args) in (1, 2):
            a0 = canonical(args[0].strip())
            if len(args) == 1 and (m := re.fullmatch(r'"(\{[^"]*\})"', a0)):
                return {'class': 'EntwineAbility', 'java': 'EntwineAbility', 'cost': m.group(1)}
            if (m := re.fullmatch(r'new ManaCostsImpl<>\("(\{[^"]*\})"\)', a0)):
                return {'class': 'EntwineAbility', 'java': 'EntwineAbility', 'cost': m.group(1)}
            if a0.startswith('new '):
                return {'class': 'EntwineAbility', 'java': 'EntwineAbility', 'costs': [self.cost(args[0])]}
            raise Unsupported(cls + ' ' + args[0])
        # bloodthirst N: it enters with N +1/+1 counters if an opponent was dealt damage this turn
        if cls == 'BloodthirstAbility' and len(args) == 1 and re.fullmatch(r'\d+', args[0].strip()):
            n = int(args[0].strip())
            return {'class': 'EntersBattlefieldAbility', 'java': cls, 'condition': {'c': 'opponent_dealt_damage'},
                    'effects': [{'class': 'AddCountersSourceEffect', 'counter': {'name': '+1/+1', 'amount': n}}]}
        if cls == 'BuybackAbility' and len(args) == 1:
            a0 = canonical(args[0].strip())
            if (m := re.fullmatch(r'"(\{[^"]*\})"', a0)):
                return {'class': 'BuybackAbility', 'java': 'BuybackAbility', 'cost': m.group(1)}
            if (m := re.fullmatch(r'new ManaCostsImpl<>\("(\{[^"]*\})"\)', a0)):
                return {'class': 'BuybackAbility', 'java': 'BuybackAbility', 'cost': m.group(1)}
            if a0.startswith('new '):
                return {'class': 'BuybackAbility', 'java': 'BuybackAbility', 'costs': [self.cost(args[0])]}
            raise Unsupported(cls + ' ' + args[0])
        t = self.keyword_ability(cls, [x.strip() for x in args])
        if t is not None:
            return t
        t = self.wave4_ability(cls, [x.strip() for x in args])
        if t is not None:
            return t
        t = self.more_triggers(cls, [x.strip() for x in args])
        if t is not None:
            return t
        if (m := self.more_mana_abilities(cls, [x.strip() for x in args])) is not None:
            m['java'] = cls
            return m
        # the mana abilities of one kind of mana for a cost, last: the cards' own forms above go first
        if (m := self.mana_ability(cls, args)) is not None:
            m['java'] = cls
            return m
        # "whenever equipped creature attacks alone": the attached trigger, with its `attacksAlone` check a handler
        if cls == 'AttacksAloneAttachedTriggeredAbility' and 1 <= len(args) <= 4:
            a = self.ability('new AttacksAttachedTriggeredAbility(' + ','.join(args) + ')')
            a['java'], a['check'] = cls, 'AttacksAloneAttachedTriggeredAbility'
            return a
        # `StateTriggeredAbility` handler: emits `on: {'e': 'state'}` directly
        if (h := card_handlers.find(getattr(self, 'source', None), cls, 'trigger')) \
                and card_handlers.handlers()[h]['base'] == 'StateTriggeredAbility':
            hd = card_handlers.handlers()[h]
            effs = [self.effect(x) for x in hd['effects']]
            if not effs:
                inner = cls.split('.')[-1]
                bm = re.search(r'class ' + re.escape(inner) + r' extends StateTriggeredAbility\b[^{]*\{(.*?)\n\}',
                               getattr(self, 'source', '') or '', re.S)
                sup = bm and re.search(r'\bsuper\s*\(', bm.group(1))
                if sup:
                    sup_parts = split_args(balanced_args(bm.group(1), sup.end() - 1))
                    if len(sup_parts) >= 2 and sup_parts[0].strip() == 'Zone.BATTLEFIELD':
                        effs = [self.effect(sup_parts[1])]
            return {'class': 'TriggeredAbility', 'java': cls, 'on': {'e': 'state'}, 'check': h, 'effects': effs, 'targets': []}
        # a trigger class written by hand in Rust (src/cards/, card_handlers.py)
        if cls not in ABILITIES and (h := card_handlers.trigger(self, cls, args)) is not None:
            # a keyword's trigger reads as its `getRule`
            if cls == 'IncrementAbility':
                h['rule'] = ('Increment <i>(Whenever you cast a spell, if the amount of mana you spent is greater than'
                             " this creature's power or toughness, put a +1/+1 counter on this creature.)</i>")
            return h
        if cls not in ABILITIES and not args and (h := self.own_mana_ability(cls)) is not None:
            return h
        if (m := self.conditional_mana(cls, args)) is not None:
            m['java'] = cls
            return m
        if cls not in ABILITIES:
            try:
                return custom_triggers.translate(self, cls, [x.strip() for x in args], getattr(self, 'source', None), sys.modules[__name__])
            except (custom_triggers.Unsupported, Unsupported):
                pass
            raise Unsupported('ability ' + cls)
        a = self.build(cls, args, ABILITIES[cls], 'ability')
        if 'effect' in a:
            e = a.pop('effect')
            a['effects'] = [] if e is None else [e]
        return triggered(a)

    def own_mana_ability(self, cls):
        """a card's own `ActivatedManaAbilityImpl` (`super(Zone.BATTLEFIELD, new XManaEffect(), cost)`, then
        `this.addCost(…)`) whose mana effect has a mana handler: a `CardManaAbility`; None if not one"""
        body = re.search(r'class ' + cls + r' extends ActivatedManaAbilityImpl \{(.*?)\n\}', self.source or '', re.S)
        ctor = body and re.search(r'\n    (?:public )?' + cls + r'\(\)\s*\{(.*?)\n    \}', body.group(1), re.S)
        if not ctor:
            return None
        sts = statements(ctor.group(1))
        sup = sts and re.fullmatch(r'super\((.*)\)', sts[0], re.S)
        args = sup and [a.strip() for a in split_args(sup.group(1))]
        if not args or len(args) != 3 or args[0] != 'Zone.BATTLEFIELD':
            return None
        cost, no_tap = self.mana_cost_part(args[2])
        condition, per_turn = None, None
        for st in sts[1:]:
            if (c := re.fullmatch(r'this\.addCost\((.*)\)', st, re.S)):
                if canonical(c.group(1)) == 'new TapSourceCost()':
                    no_tap = False
                else:
                    cost.append(self.cost(c.group(1)))
            elif (c := re.fullmatch(r'this\.condition=(.*)', st, re.S)):
                condition = self.condition(c.group(1))
            elif (c := re.fullmatch(r'this\.maxActivationsPerTurn=(\d+)', st)):
                per_turn = int(c.group(1))
            elif not re.fullmatch(r'this\.addHint\(.*\)', st, re.S):
                raise Unsupported('mana ability ' + cls + ': ' + st[:60])
        out = card_handlers.mana_ability(self, args[1], cost, no_tap)
        if out is None and (condition or per_turn):
            # a framework mana effect, "activate only …" and "only once each turn" (Vivi Ornitier)
            out = self.more_mana_abilities('SimpleManaAbility', [args[1], args[2]])
            if not out or out.get('class') != 'ManaAbility':
                return None
            out['cost'], out['no_tap'] = cost, no_tap
            if condition:
                out['condition'] = condition
            if per_turn:
                out['per_turn'] = per_turn
        elif out is not None and (condition or per_turn):
            raise Unsupported('mana ability ' + cls + ': a handler with a condition')
        if out is not None:
            out['java'] = cls
        return out

    def copy_applier(self, expr):
        """a card's own `CopyApplier` whose `apply` adds subtypes, abilities, supertypes or a name (`CopyApplierDef`);
        `AbilityCopyApplier(ability)` and `COPY_APPLIERS`."""
        m = re.fullmatch(r'new AbilityCopyApplier\((.*)\)', expr.strip(), re.S)
        if m and len(split_args(m.group(1))) == 1:
            ab = self.ability(m.group(1))
            ab.pop('java', None)
            return {'applier': {'abilities': [ab]}}
        m = re.fullmatch(r'new (\w+)\(\)', expr.strip())
        if m and m.group(1) in COPY_APPLIERS and re.search(r'class ' + m.group(1) + r' extends CopyApplier\b', self.source or ''):
            return {'applier': COPY_APPLIERS[m.group(1)]}
        block = None
        if re.fullmatch(r'\w+', expr.strip()):
            f = re.search(r'CopyApplier\s+' + re.escape(expr.strip()) + r'\s*=\s*new CopyApplier\(\)\s*\{',
                          self.source or '')
            if f:
                end = custom_effects._matching(self.source, f.end() - 1, '{', '}')
                block = self.source[f.end():end - 1]
        elif m:
            f = re.search(r'class ' + m.group(1) + r' extends CopyApplier\s*\{', self.source or '')
            if f:
                end = custom_effects._matching(self.source, f.end() - 1, '{', '}')
                block = self.source[f.end():end - 1]
        apply_m = block and re.search(r'public boolean apply\([^)]*\)\s*\{', block)
        if not apply_m or re.search(r'public \w+ (?!apply\b|getText\b)\w+\(', block):
            raise Unsupported('copy applier ' + expr[:60])
        apply_end = custom_effects._matching(block, apply_m.end() - 1, '{', '}')
        apply_body = block[apply_m.end():apply_end - 1]
        subtypes = subtype_names()
        added_subtypes, ap = [], {}
        for st in statements(apply_body):
            c = re.sub(r'\s*\.\s*', '.', canonical(st)).rstrip(';')
            if c == 'return true':
                continue
            if (s := re.fullmatch(r'blueprint\.setName\(("[^"]*")\)', c)):
                ap['name'] = json.loads(s.group(1))
                continue
            if (s := re.fullmatch(r'blueprint\.addSubType\(((?:SubType\.\w+,?)+)\)', c)):
                for t in re.findall(r'SubType\.(\w+)', s.group(1)):
                    if t not in subtypes:
                        raise Unsupported('copy applier subtype ' + t)
                    added_subtypes.append(subtypes[t])
                continue
            if (s := re.fullmatch(r'blueprint\.(add|remove)SuperType\(SuperType\.(\w+)\)', c)):
                key = 'add_supertypes' if s.group(1) == 'add' else 'remove_supertypes'
                ap.setdefault(key, []).append(s.group(2))
                continue
            if (s := re.fullmatch(r'blueprint\.addCardType\(CardType\.(\w+)\)', c)):
                ap.setdefault('add_card_types', []).append(s.group(1))
                continue
            if (s := re.fullmatch(r'blueprint\.getAbilities\(\)\.add\((.*)\)', c, re.S)):
                ab = self.ability(s.group(1))
                ab.pop('java', None)
                ap.setdefault('abilities', []).append(ab)
                continue
            raise Unsupported('copy applier statement ' + st[:60])
        out = {}
        if added_subtypes:
            out['subtypes'] = added_subtypes
        if ap:
            out['applier'] = ap
        return out

    def creature_token(self, expr):
        """`new CreatureToken(p, t, "…").withColor("R").withSubType(SubType.GOBLIN).withAbility(…)…`"""
        expr = expr.strip()
        chain = []
        while True:
            m = re.fullmatch(r'(.*\))\s*\.(with\w+)\((.*)\)', expr, re.S)
            if not m or split_args(m.group(3)) != [m.group(3).strip()] and m.group(3).strip():
                break
            # the last call's argument must be the whole parenthesised tail
            inner = m.group(1)
            if inner.count('(') != inner.count(')'):
                break
            expr, chain = inner.strip(), [(m.group(2), m.group(3).strip())] + chain
        n = re.fullmatch(r'new CreatureToken\((-?\d+),(-?\d+)(?:,(".*?"))?((?:,SubType\.\w+)*)\)', canonical(expr), re.S)
        if not n:
            raise Unsupported('creature token ' + expr[:80])
        out = {'name': '', 'types': ['CREATURE'], 'colors': [], 'subtypes': [], 'power': int(n.group(1)),
               'toughness': int(n.group(2)), 'abilities': []}
        subtypes = subtype_names()
        # `CreatureToken(p, t, text, SubType... )`
        for st in re.findall(r'SubType\.(\w+)', n.group(4) or ''):
            if st not in subtypes:
                raise Unsupported('creature token subtype ' + st)
            out['subtypes'].append(subtypes[st])
        for call, arg in chain:
            if call == 'withColor' and re.fullmatch(r'"[WUBRG]+"', arg):
                out['colors'] += list(arg[1:-1])
            elif call == 'withSubType' and arg.startswith('SubType.') and arg[8:] in subtypes:
                out['subtypes'].append(subtypes[arg[8:]])
            elif call == 'withType' and arg.startswith('CardType.'):
                out['types'].append(arg[9:])
            elif call == 'withAllCreatureTypes' and arg == 'true':
                out['all_creature_types'] = True
            elif call == 'withSuperType' and arg == 'SuperType.LEGENDARY':
                out['supertypes'] = out.get('supertypes', []) + ['LEGENDARY']
            elif call == 'withName' and re.fullmatch(r'"(?:[^"\\]|\\.)*"', arg):
                out['name'] = json.loads(arg)
            elif call == 'withAbility':
                a = self.ability(arg)
                if 'rule' not in a:
                    # the text a triggered ability was given, else a keyword's own
                    text = getattr(self, 'sources', {}).get(arg, arg)
                    r = re.search(r',\s*("(?:[^"\\]|\\.)*")\s*\)\s*$', self.strip_setters(text))
                    # a static ability's rule is its effect's text (`new SimpleStaticAbility(new XEffect(…, "text"))`)
                    if not r and self.strip_setters(text).startswith('new SimpleStaticAbility(new '):
                        r = re.search(r',\s*("(?:[^"\\]|\\.)*")\s*\)\s*\)\s*$', self.strip_setters(text))
                    if r:
                        a['rule'] = json.loads(r.group(1))
                    # "{0}: Switch this creature's power and toughness until end of turn." (Wandering Fumarole):
                    # the effect's own text after the cost
                    elif re.fullmatch(r'new SimpleActivatedAbility\(new SwitchPowerToughnessSourceEffect\('
                                      r'Duration\.EndOfTurn\),new ManaCostsImpl<>\("(\{[^"]*\})"\)\)',
                                      canonical(self.strip_setters(text))):
                        a['rule'] = re.search(r'"(\{[^"]*\})"', text).group(1) + \
                            ": Switch {this}'s power and toughness until end of turn."
                    elif (mb := re.fullmatch(r'new SimpleActivatedAbility\(new BoostSourceEffect\((-?\d+),(-?\d+),Duration\.EndOfTurn\),new ManaCostsImpl<>\("(\{[^"]*\})"\)\)',
                                             canonical(self.strip_setters(text)))):
                        p, t = int(mb.group(1)), int(mb.group(2))
                        sp, st = (f'+{p}' if p >= 0 else str(p)), (f'+{t}' if t >= 0 else str(t))
                        a['rule'] = f'{mb.group(3)}: {{this}} gets {sp}/{st} until end of turn.'
                    elif a.get('java') == 'BushidoAbility':
                        eff0 = (a.get('effects') or [{}])[0]
                        nv = eff0.get('power') if isinstance(eff0.get('power'), int) else None
                        if nv is not None:
                            a['rule'] = f'Bushido {nv}  <i>(Whenever this creature blocks or becomes blocked, it gets +{nv}/+{nv} until end of turn.)</i>'
                        else:
                            a['rule'] = 'Bushido'
                    elif a.get('class') == 'WardAbility' and a['effects'][0]['cost'][0]['class'] == 'ManaCost' \
                            and len(split_args(arg[len('new WardAbility('):-1])) == 1:
                        # `WardAbility.getRule` with its hint
                        c = a['effects'][0]['cost'][0]['cost']
                        a['rule'] = ('ward ' + c + ' <i>(Whenever this creature becomes the target of a spell or ability'
                                     ' an opponent controls, counter it unless that player pays ' + c + '.)</i>')
                    elif a.get('class') == 'SimpleStaticAbility':
                        a['rule'] = ''
                    elif a.get('class') in ('SimpleActivatedAbility', 'TriggeredAbility') and n.group(3) \
                            and (tq := re.findall(r'"([^"]+)"', ''.join(
                                json.loads('"' + p + '"') for p in re.findall(r'"((?:[^"\\]|\\.)*)"', n.group(3))
                            ))):
                        tok_rule = re.sub(r'\b([Tt])his (?:creature|permanent|artifact|land|enchantment)\b', '{this}', tq[-1])
                        a['rule'] = tok_rule
                    elif a.get('class') == 'SimpleActivatedAbility':
                        # Flip-card tokens (`CreatureToken(..., "")` with a `SimpleActivatedAbility` variable)
                        parts = []
                        for c in a.get('cost', []):
                            ck = c.get('class')
                            if ck == 'ManaCost':
                                parts.append(c['cost'])
                            elif ck == 'TapSourceCost':
                                parts.append('{T}')
                            elif ck == 'RemoveCountersSourceCost':
                                parts.append('Remove a %s counter from {this}' % c['counter']['name'])
                            elif ck == 'SacrificeTargetCost':
                                parts.append('Sacrifice a creature')
                            else:
                                parts = None
                                break
                        effs = a.get('effects', [])
                        eff_rule = None
                        if parts is not None and len(effs) == 1:
                            e0 = effs[0]
                            ek = e0.get('class')
                            if ek == 'BoostTargetEffect' and isinstance(e0.get('power'), int) and isinstance(e0.get('toughness'), int):
                                sp = ('+%d' % e0['power']) if e0['power'] >= 0 else str(e0['power'])
                                st_ = ('+%d' % e0['toughness']) if e0['toughness'] >= 0 else str(e0['toughness'])
                                eff_rule = 'Target creature gets %s/%s until end of turn.' % (sp, st_)
                            elif ek == 'CounterUnlessPaysEffect' and len(e0.get('cost', [])) == 1 and e0['cost'][0].get('class') == 'ManaCost':
                                eff_rule = 'Counter target spell unless its controller pays %s.' % e0['cost'][0]['cost']
                            elif ek == 'GainControlTargetEffect' and e0.get('duration') == 'EndOfTurn':
                                eff_rule = 'Gain control of target creature until end of turn.'
                            elif ek == 'PreventDamageToTargetEffect':
                                eff_rule = 'Prevent all damage that would be dealt to target creature this turn.'
                            elif ek == 'GainAbilityTargetEffect' and e0.get('ability', {}).get('class') == 'FearAbility':
                                eff_rule = 'Target creature gains fear until end of turn.'
                            elif ek == 'DamageTargetEffect' and isinstance(e0.get('amount'), int):
                                eff_rule = '{this} deals %d damage to target creature that was dealt damage this turn.' % e0['amount']
                            elif ek == 'DrawCardTargetEffect' and e0.get('amount') == {'v': 'cards_in_hand'}:
                                eff_rule = 'Target player draws X cards, where X is the number of cards in your hand.'
                            elif ek == 'CardEffect' and e0.get('handler') == 'KitsuneMystic.AutumnTailEffect':
                                eff_rule = 'Attach target Aura attached to a creature to another creature.'
                        if parts is not None and eff_rule is not None:
                            a['rule'] = ', '.join(parts) + ': ' + eff_rule
                        else:
                            raise Unsupported('creature token ability without a text ' + arg[:60])
                    elif a.get('class') not in KEYWORDS and a.get('class') != 'ProtectionAbility':
                        raise Unsupported('creature token ability without a text ' + arg[:60])
                a.pop('java', None)
                out['abilities'].append(a)
            else:
                raise Unsupported('creature token ' + call + ' ' + arg)
        return out

    def keyword_effect(self, cls, args):
        """Keyword effects (wave 2's keyword mechanics), read by shape; None if `cls` isn't one"""
        n = len(args)
        # support on a permanent's ability: the ability has its own "up to N other target creatures"
        if cls == 'SupportEffect' and n == 3 and args[0] == 'this' and args[1].isdigit() and args[2] == 'true':
            return {'class': 'AddCountersTargetEffect', 'counter': {'name': '+1/+1', 'amount': 1}}
        if cls == 'RecruitEffect' and n in (0, 1):
            return {'class': cls, 'token': token('HumanSoldierToken')}
        if cls == 'ConniveTargetEffect' and n == 0:
            return {'class': cls}
        if cls == 'ConniveSourceEffect' and (n == 0 or n == 1 and re.fullmatch(r'"[^"]*"', args[0])):
            return {'class': cls}
        # detain: until your next turn, can't attack or block and its activated abilities can't be activated
        if cls == 'DetainTargetEffect' and n == 0:
            return {'class': 'EdificeOfAuthorityEffect'}
        # endure N: N +1/+1 counters on it, or an N/N white Spirit
        if cls == 'EndureSourceEffect' and n in (1, 2) and args[0].isdigit() \
                and (n == 1 or re.fullmatch(r'"[^"]*"', args[1])):
            k = int(args[0])
            spirit = {1: 'NoFlyingSpiritWhite11Token', 2: 'NoFlyingSpiritWhite22Token',
                      3: 'NoFlyingSpiritWhite33Token'}.get(k, 'SpiritXXToken')
            return {'class': cls, 'amount': k, 'token': token(spirit)}
        return None

    def wave4_effect(self, cls, args):
        """Named mechanics' effects (wave 4), read by shape; None if `cls` isn't one"""
        n = len(args)
        # "you may cast a card of the filter from your hand without paying its mana cost"
        # (`CardUtil.castSpellWithAttributesForFree` over the hand)
        if cls == 'CastFromHandForFreeEffect' and n == 1:
            return {'class': cls, 'filter': self.filter(args[0])}
        # roll a dN: its table's rows come from `effect.addTableEntry(min, max, effects…)` statements
        if cls == 'RollDieWithResultTableEffect' and (n == 0 or (n in (1, 2) and args[0].isdigit())) \
                and (n < 2 or re.fullmatch(r'"[^"]*"(?:\+"[^"]*")*', args[1])):
            return {'class': cls, 'sides': int(args[0]) if n else 20, 'table': []}
        # incubate N: an Incubator token with N +1/+1 counters ("{2}: Transform this artifact": a 0/0 Phyrexian)
        if cls == 'IncubateEffect' and n == 1 and args[0].isdigit():
            return {'class': cls, 'amount': int(args[0]), 'token': token('IncubatorToken')}
        return None

    def keyword_ability(self, cls, args):
        """Named keyword abilities (wave 2's keyword mechanics), read by shape; None if `cls` isn't one"""
        n = len(args)

        def flag(x):
            if x not in ('true', 'false'):
                raise Unsupported(cls + ' argument ' + x)
            return x == 'true'

        def trig(on, effects, optional=False, **more):
            out = {'class': 'TriggeredAbility', 'java': cls, 'on': on, 'effects': effects, 'optional': optional,
                   'targets': []}
            out.update(more)
            return out
        # landcycling: cycling that searches for a land card of the kind, revealed, into your hand
        if cls in LANDCYCLING and n == 1:
            cost = self.cost(args[0])
            if cost.get('class') != 'ManaCost':
                raise Unsupported(cls + ' cost ' + args[0])
            return {'class': 'CyclingAbility', 'java': cls, 'cost': [cost, {'class': 'DiscardSourceCost'}],
                    'effects': [{'class': 'SearchLibraryEffect', 'filter': LANDCYCLING[cls], 'min': 1, 'max': 1,
                                 'to': 'HAND'}]}
        # exhaust: an activated ability each object activates once
        if cls == 'ExhaustAbility' and n in (2, 3, 4):
            if n == 4 and args[3] not in ('true', 'false') or n >= 3 and args[2] not in ('true', 'false'):
                raise Unsupported(cls + ' overload')
            return {'class': 'ExhaustAbility', 'java': cls, 'effects': [self.effect(args[0])], 'cost': [self.cost(args[1])],
                    'targets': [], 'sorcery': n == 4 and args[3] == 'true'}
        # "activate only once": exhaust's form, once per object ([zone,] effect, cost[, condition][, timing])
        if cls == 'ActivateOncePerGameActivatedAbility' and n in (2, 3, 4, 5):
            rest = list(args)
            if rest[0].startswith('Zone.'):
                if rest[0] != 'Zone.BATTLEFIELD':
                    raise Unsupported(cls + ' ' + rest[0])
                rest = rest[1:]
            sorcery = False
            if rest[-1].startswith('TimingRule.'):
                sorcery = rest[-1] == 'TimingRule.SORCERY'
                rest = rest[:-1]
            if len(rest) not in (2, 3):
                raise Unsupported(cls + ' overload')
            a = {'class': 'ExhaustAbility', 'java': cls, 'effects': [self.effect(rest[0])], 'cost': [self.cost(rest[1])],
                 'targets': [], 'sorcery': sorcery, 'once': True}
            if len(rest) == 3:
                a['condition'] = self.condition(rest[2])
            return a
        # outlast: {cost}, {T}: a +1/+1 counter on this, as a sorcery
        if cls == 'OutlastAbility' and n == 1:
            return {'class': 'ActivateAsSorceryActivatedAbility', 'java': cls, 'cost': [self.cost(args[0]), {'class': 'TapSourceCost'}],
                    'effects': [{'class': 'AddCountersSourceEffect', 'counter': {'name': '+1/+1', 'amount': 1}}], 'targets': []}
        # afterlife N: when this dies, N 1/1 white and black flying Spirits
        if cls == 'AfterlifeAbility' and n == 1 and args[0].isdigit():
            return trig({'e': 'dies'}, [{'class': 'CreateTokenEffect', 'token': token('WhiteBlackSpiritToken'), 'amount': int(args[0]),
                                         'tapped': False, 'attacking': False}])
        # battalion: whenever this and at least two other creatures attack
        if cls == 'BattalionAbility' and n == 1:
            return trig({'e': 'battalion'}, [self.effect(args[0])])
        # inspired: whenever this becomes untapped
        if cls == 'InspiredAbility' and n in (1, 2, 3):
            # (the third argument only drops the ability word from the text: Key to the City)
            return trig({'e': 'becomes_untapped'}, [self.effect(args[0])], n >= 2 and flag(args[1]))
        # renown N: combat damage to a player, if it isn't renowned: N +1/+1 counters, and it's renowned
        if cls == 'RenownAbility' and n == 1 and args[0].isdigit():
            return trig({'e': 'combat_damage_to_player'}, [{'class': 'BecomesRenownedSourceEffect', 'amount': int(args[0])}],
                        condition={'c': 'not', 'x': {'c': 'source_renowned'}})
        # monstrosity N: an activated ability ({X} paid: N is X); "when this becomes monstrous" is a trigger of its own
        if cls == 'MonstrosityAbility' and n in (2, 4) and re.fullmatch(r'"(\{[^"]*\})+"', args[0].strip()) \
                and (args[1].strip().isdigit() or args[1].strip() == 'Integer.MAX_VALUE') \
                and (n == 2 or args[2].strip() == 'null' or (
                    (adj := re.fullmatch(r'(\w+)\.instance', args[2].strip())) and adj.group(1) in COST_ADJUSTERS)):
            amount = {'v': 'x'} if args[1].strip() == 'Integer.MAX_VALUE' else int(args[1])
            costs = [{'class': 'ManaCost', 'cost': args[0].strip()[1:-1]}]
            if n == 4 and args[2].strip() != 'null':
                costs.append(self.cost_adjuster(re.fullmatch(r'(\w+)\.instance', args[2].strip()).group(1)))
            return {'class': 'SimpleActivatedAbility', 'java': cls, 'targets': [],
                    'cost': costs, 'effects': [{'class': 'BecomeMonstrousSourceEffect', 'amount': amount}]}
        # tribute N: as this enters, an opponent may put N +1/+1 counters on it
        if cls == 'TributeAbility' and n == 1 and args[0].isdigit():
            return {'class': 'EntersBattlefieldAbility', 'java': cls, 'effects': [{'class': 'TributeEffect', 'amount': int(args[0])}]}
        # exploit: when this enters, you may sacrifice a creature
        if cls == 'OfferingAbility' and n == 1:
            return {'class': cls, 'java': cls, 'filter': self.filter(args[0])}
        if cls == 'SkipExtraTurnsAbility' and n in (0, 1):
            return {'class': cls, 'java': cls, 'only_opponents': n == 1 and flag(args[0])}
        if cls == 'ExploitAbility' and n == 0:
            return trig({'e': 'enters'}, [{'class': 'ExploitEffect'}], True)
        # "when this exploits a creature" (`EXPLOITED_CREATURE`)
        if cls == 'ExploitCreatureTriggeredAbility' and (n in (1, 2) or n == 3 and args[2] == 'SetTargetPointer.NONE'):
            return trig({'e': 'exploits'}, [self.effect(args[0])], n >= 2 and flag(args[1]))
        # (`SetTargetPointer.PERMANENT`: the effects point at the exploited creature, Profaner of the Dead)
        if cls == 'ExploitCreatureTriggeredAbility' and n == 3 and args[2] == 'SetTargetPointer.PERMANENT':
            return trig({'e': 'exploits'}, [self.effect(args[0])], flag(args[1]), set_target_pointer=True)
        if cls == 'BecomesMonstrousSourceTriggeredAbility' and n in (1, 2):
            return trig({'e': 'becomes_monstrous'}, [self.effect(args[0])], n == 2 and flag(args[1]))
        # mentor: whenever this attacks, a +1/+1 counter on target attacking creature with lesser power
        if cls == 'MentorAbility' and n == 0:
            return trig({'e': 'attacks'}, [{'class': 'AddCountersTargetEffect', 'counter': {'name': '+1/+1', 'amount': 1}}],
                        targets=[{'class': 'TargetPermanent', 'filter': [CREATURE, {'p': 'attacking'}, {'p': 'power_less_than_source'}]}])
        # afflict N: whenever this becomes blocked, the defending player loses N life
        if cls == 'AfflictAbility' and n == 1 and args[0].isdigit():
            return trig({'e': 'becomes_blocked'}, [{'class': 'LoseLifeTargetEffect', 'amount': int(args[0])}],
                        set_target_pointer_player=True)
        # riot: enters with a +1/+1 counter or haste
        if cls == 'RiotAbility' and n == 0:
            return {'class': 'EntersBattlefieldAbility', 'java': cls, 'effects': [{'class': 'RiotEffect'}]}
        # extort: whenever you cast a spell, you may pay {W/B}; if you do, drain 1
        if cls == 'ExtortAbility' and n == 0:
            return trig({'e': 'spell_cast', 'filter': [], 'who': 'you'},
                        [self.effect('new DoIfCostPaid(new LoseLifeOpponentsYouGainLifeLostEffect(1),new ManaCostsImpl<>("{W/B}"))')])
        # survival: at the beginning of your second main phase, if this is tapped
        if cls == 'SurvivalAbility' and n in (1, 2):
            return trig({'e': 'step_begins', 'step': 'main2', 'who': 'you'}, [self.effect(args[0])], n == 2 and flag(args[1]),
                        condition={'c': 'source_tapped'})
        # fabricate N: as it enters, N +1/+1 counters or N Servos
        if cls == 'FabricateAbility' and n == 1 and args[0].isdigit():
            return trig({'e': 'enters'}, [{'class': 'FabricateEffect', 'amount': int(args[0]), 'token': token('ServoToken')}])
        # boast: once each turn, only if this attacked this turn
        if cls == 'BoastAbility' and n == 2:
            cost = self.cost(args[1]) if not re.fullmatch(r'"[^"]*"', args[1]) else {'class': 'ManaCost', 'cost': args[1][1:-1]}
            return {'class': 'LimitedTimesPerTurnActivatedAbility', 'java': cls, 'effects': [self.effect(args[0])],
                    'cost': [cost], 'limit': 1, 'condition': {'c': 'source_attacked_this_turn'}, 'targets': []}
        # "when this Equipment enters, attach it to target creature you control" (`AttachEffect`, as equip's)
        if cls == 'EntersBattlefieldAttachToTarget' and n in (0, 1):
            return trig({'e': 'enters'}, [{'class': 'EquipEffect'}],
                        targets=[{'class': 'TargetPermanent', 'filter': self.filter(args[0]) if n else [CREATURE, YOU]}])
        # unleash: it may enter with a +1/+1 counter, and can't block while it has one
        if cls == 'UnleashAbility' and n == 0:
            return {'class': 'EntersBattlefieldAbility', 'java': cls, 'effects': [{'class': 'UnleashEffect'}]}
        # cohort: {T}, tap an untapped Ally you control
        if cls == 'CohortAbility' and n == 1:
            return {'class': 'SimpleActivatedAbility', 'java': cls, 'effects': [self.effect(args[0])], 'targets': [],
                    'cost': [{'class': 'TapSourceCost'},
                             {'class': 'TapTargetCost', 'filter': [{'p': 'subtype', 's': 'Ally'}, {'p': 'tapped', 'v': False}],
                              'amount': 1}]}
        # bloodrush: from hand, {cost} and discard this: the effect on target attacking creature
        if cls == 'BloodrushAbility' and n == 2 and re.fullmatch(r'"[^"]*"', args[0]):
            return {'class': 'ChannelAbility', 'java': cls, 'effects': [self.effect(args[1])],
                    'cost': [{'class': 'ManaCost', 'cost': args[0][1:-1]}, {'class': 'DiscardSourceCost'}],
                    'targets': [{'class': 'TargetPermanent', 'filter': [CREATURE, {'p': 'attacking'}]}]}
        # support N: when this enters, a +1/+1 counter on each of up to N other target creatures
        if cls == 'SupportAbility' and n in (2, 3) and args[0] == 'this' and args[1].isdigit() \
                and (n == 2 or args[2] in ('true', 'false')):
            return trig({'e': 'enters'}, [{'class': 'AddCountersTargetEffect', 'counter': {'name': '+1/+1', 'amount': 1}}],
                        targets=[{'class': 'TargetPermanent', 'filter': [CREATURE, {'p': 'another'}], 'min': 0,
                                  'max': int(args[1])}])
        # affinity for a kind of permanent: the spell costs {1} less for each one you control
        if cls == 'AffinityAbility' and n == 1 and (m := re.fullmatch(r'AffinityType\.(\w+)', args[0])) \
                and (f := affinity_filter(m.group(1))) is not None:
            return {'class': 'SimpleStaticAbility', 'java': cls, 'effects': [{
                'class': 'SpellCostReductionForEachSourceEffect', 'per': 1,
                'amount': {'v': 'permanents', 'filter': f + [YOU]}}]}
        # eerie: whenever an enchantment you control enters and whenever you fully unlock a Room
        if cls == 'EerieAbility' and n in (1, 2):
            return trig({'e': 'eerie'}, [self.effect(args[0])], n == 2 and flag(args[1]))
        # (zone, effect, optional): from its owner's graveyard (Fear of Infinity)
        if cls == 'EerieAbility' and n == 3 and args[0] in ('Zone.BATTLEFIELD', 'Zone.GRAVEYARD'):
            on = {'e': 'eerie', 'graveyard': True} if args[0] == 'Zone.GRAVEYARD' else {'e': 'eerie'}
            return trig(on, [self.effect(args[1])], flag(args[2]))
        return None

    def wave4_ability(self, cls, args):
        """Named mechanics (wave 4): saddle, embalm and eternalize, scavenge, ingest, pack tactics, job select …, read
        by shape; None if `cls` isn't one"""
        n = len(args)

        def flag(x):
            if x not in ('true', 'false'):
                raise Unsupported(cls + ' argument ' + x)
            return x == 'true'

        def trig(on, effects, optional=False, **more):
            out = {'class': 'TriggeredAbility', 'java': cls, 'on': on, 'effects': effects, 'optional': optional,
                   'targets': []}
            out.update(more)
            return out
        # saddle N: tap other creatures with total power N or more: this becomes saddled until end of turn, as a
        # sorcery (`SaddleAbility`)
        # craft with <materials> {cost}: exile this and the materials (other permanents you control, cards from your
        # graveyard), then return it transformed, as a sorcery (`CraftAbility`)
        if cls == 'CraftAbility' and n >= 1 and re.fullmatch(r'"(\{[^"]*\})+"', args[0]):
            rest = args[1:]
            lo = hi = 1
            if len(rest) >= 2 and all(re.fullmatch(r'"(?:[^"\\]|\\.)*"(?:\+"(?:[^"\\]|\\.)*")*', x) for x in rest[:2]):
                rest = rest[2:]
                if len(rest) >= 2 and rest[0].isdigit() and (rest[1].isdigit() or rest[1] == 'Integer.MAX_VALUE'):
                    lo, hi = int(rest[0]), (99 if rest[1] == 'Integer.MAX_VALUE' else int(rest[1]))
                    rest = rest[2:]
                preds = []
                for x in rest:
                    if (m := re.fullmatch(r'CardType\.([A-Z]+)\.getPredicate\(\)', x)):
                        preds.append({'p': 'type', 't': m.group(1)})
                    elif (m := re.fullmatch(r'SubType\.\w+\.getPredicate\(\)', x)):
                        preds.append({'p': 'subtype', 's': self.value('subtype', x[:-len('.getPredicate()')])})
                    else:
                        raise Unsupported('craft material ' + x)
            elif not rest:
                preds = [{'p': 'type', 't': 'ARTIFACT'}]
            else:
                raise Unsupported('craft ' + ','.join(args))
            return {'class': 'ActivateAsSorceryActivatedAbility', 'java': cls, 'effects': [{'class': 'CraftEffect'}],
                    'cost': [{'class': 'ManaCost', 'cost': args[0][1:-1]}, {'class': 'ExileSourceCost'},
                             {'class': 'CraftCost', 'filter': preds, 'min': lo, 'max': hi}], 'targets': []}
        # mayhem: cast from your graveyard for this if you discarded it this turn
        if cls == 'MayhemAbility' and n == 2 and args[0] == 'this' and re.fullmatch(r'"(\{[^"]*\})+"', args[1]):
            return {'class': cls, 'java': cls, 'cost': args[1][1:-1]}
        # renew: "{cost}, exile this card from your graveyard: put the counters on target creature", as a sorcery
        if cls == 'RenewAbility' and n >= 2 and re.fullmatch(r'"(\{[^"]*\})+"', args[0]):
            return {'class': 'GraveyardActivatedAbility', 'java': cls, 'sorcery': True,
                    'effects': [self.effect('new AddCountersTargetEffect(' + c + ')') for c in args[1:]],
                    'cost': [{'class': 'ManaCost', 'cost': args[0][1:-1]}, {'class': 'ExileSourceFromGraveCost'}],
                    'targets': [self.target('new TargetCreaturePermanent()')]}
        # jump-start: cast from the graveyard for its mana cost and a discard, then exiled (a flashback that costs
        # the card's own mana cost)
        if cls == 'JumpStartAbility' and args == ['this']:
            return {'class': 'FlashbackAbility', 'java': cls, 'cost': JUMP_START,
                    'costs': [{'class': 'DiscardCardCost', 'filter': []}]}
        # battle cry: whenever it attacks, each other attacking creature you control gets +1/+0 until end of turn
        if cls == 'BattleCryAbility' and not n:
            a = self.ability('new AttacksTriggeredAbility(new BoostControlledEffect(1,0,Duration.EndOfTurn,'
                             'new FilterAttackingCreature(),true),false)')
            a['java'] = cls
            return a
        # station: tap another untapped creature you control: charge counters equal to its power, as a sorcery
        if cls == 'StationAbility' and not n:
            return {'class': 'ActivateAsSorceryActivatedAbility', 'java': cls, 'effects': [{'class': 'StationEffect'}],
                    'cost': [{'class': 'StationCost'}], 'targets': []}
        if cls == 'SaddleAbility' and n == 1 and args[0].isdigit():
            return {'class': 'ActivateAsSorceryActivatedAbility', 'java': cls, 'effects': [{'class': 'SaddleEventEffect'}],
                    'cost': [{'class': 'SaddleCost', 'value': int(args[0])}], 'targets': []}
        # "whenever this attacks while saddled": an attack trigger, only if it was saddled this turn (checked as it
        # triggers, `checkTrigger`)
        if cls == 'AttacksWhileSaddledTriggeredAbility' and n == 1 and args[0] != 'null':
            a = self.ability('new AttacksTriggeredAbility(' + args[0] + ')')
            a['java'] = cls
            a['trigger_condition'] = {'c': 'source_saddled'}
            return a
        # "whenever this creature attacks, tap target creature defending player controls" (Grasp of the Hieromancer's
        # own class): an attack trigger whose `checkTrigger` swaps its target for one of the defending player's
        # creatures (`defending_player_targets`)
        if cls == 'GraspOfTheHieromancerTriggeredAbility' and n == 2 and args[1] == 'false':
            a = self.ability('new AttacksTriggeredAbility(' + args[0] + ',false)')
            a['java'] = cls
            return a
        # embalm and eternalize: {cost}, exile this from your graveyard: a token copy, as a sorcery
        if cls in ('EmbalmAbility', 'EternalizeAbility') and n in (2, 3) and args[1] == 'this':
            cost = self.cost(args[0])
            if cost.get('class') != 'ManaCost':
                raise Unsupported(cls + ' cost ' + args[0])
            e = {'class': 'EmbalmEffect'}
            if cls == 'EternalizeAbility':
                e['eternalize'] = True
            return {'class': 'GraveyardActivatedAbility', 'java': cls, 'effects': [e],
                    'cost': [cost, {'class': 'ExileSourceFromGraveCost'}], 'sorcery': True, 'targets': []}
        # encore: {cost}, exile this from your graveyard: for each opponent, a hasty token copy that must attack them,
        # sacrificed at the next end step; as a sorcery
        if cls == 'EncoreAbility' and n == 1:
            a0 = canonical(args[0].strip())
            if (m := re.fullmatch(r'new ManaCostsImpl<>\("(\{[^"]*\})"\)', a0)):
                cost = {'class': 'ManaCost', 'cost': m.group(1)}
            elif (m := re.fullmatch(r'new GenericManaCost\((\d+)\)', a0)):
                cost = {'class': 'ManaCost', 'cost': '{%s}' % m.group(1)}
            else:
                raise Unsupported(cls + ' cost ' + args[0])
            return {'class': 'GraveyardActivatedAbility', 'java': cls, 'effects': [{'class': 'EncoreEffect'}],
                    'cost': [cost, {'class': 'ExileSourceFromGraveCost'}], 'sorcery': True, 'targets': []}
        # scavenge: {cost}, exile this from your graveyard: +1/+1 counters equal to its power on target creature
        if cls == 'ScavengeAbility' and n == 1:
            cost = self.cost(args[0])
            if cost.get('class') != 'ManaCost':
                raise Unsupported(cls + ' cost ' + args[0])
            return {'class': 'GraveyardActivatedAbility', 'java': cls, 'effects': [{'class': 'ScavengeEffect'}],
                    'cost': [cost, {'class': 'ExileSourceFromGraveCost'}], 'sorcery': True,
                    'targets': [{'class': 'TargetPermanent', 'filter': [CREATURE]}]}
        # ingest: whenever this deals combat damage to a player, that player exiles the top card of their library
        if cls == 'IngestAbility' and n == 0:
            return trig({'e': 'combat_damage_to_player'}, [{'class': 'ExileCardsFromTopOfLibraryTargetEffect', 'amount': 1}],
                        set_target_pointer=True)
        # pack tactics: whenever this attacks, if the attackers' total power is 6 or more (checked as it triggers)
        if cls == 'PackTacticsAbility' and n == 1:
            return trig({'e': 'attacker_declared'}, [self.effect(args[0])],
                        trigger_condition={'c': 'attacking_power', 'n': 6})
        # repartee: whenever you cast an instant or sorcery spell that targets a creature
        if cls == 'ReparteeAbility' and n in (1, 2):
            return trig({'e': 'spell_cast', 'who': 'you', 'filter': [
                {'p': 'or', 'xs': [type_pred('INSTANT'), type_pred('SORCERY')]},
                {'p': 'targets_permanent', 'filter': [CREATURE]}]}, [self.effect(args[0])], n == 2 and flag(args[1]))
        # emerge: a spell ability of its own, sacrificing a creature (or the filter's permanent) for less
        if cls == 'EmergeAbility' and n in (2, 4) and args[0] == 'this' and re.fullmatch(r'"(\{[^"]*\})+"', args[1]):
            out = {'class': cls, 'java': cls, 'cost': args[1][1:-1]}
            if n == 4:
                out['filter'] = self.filter(args[2])
            return out
        # job select: when this Equipment enters, a 1/1 Hero, then attach this to it
        if cls == 'JobSelectAbility' and n == 0:
            return trig({'e': 'enters'}, [{'class': 'CreateTokenEffect', 'token': token('HeroToken'), 'amount': 1,
                                           'attach_source': False}])
        return None

    def more_triggers(self, cls, args):
        """Trigger classes whose overloads differ by argument type, read by shape; None if `cls` isn't one"""
        def flag(x):
            if x not in ('true', 'false'):
                raise Unsupported(cls + ' argument ' + x)
            return x == 'true'

        def out(on, effect, optional=False, pointer=False):
            return {'class': 'TriggeredAbility', 'java': cls, 'on': on, 'effects': [self.effect(effect)],
                    'optional': optional, 'set_target_pointer': pointer}

        n = len(args)
        # (effect, mountsAlso, yourMainPhaseOnly): "whenever this saddles a Mount or crews a Vehicle during your main
        # phase" (Canyon Vaulter)
        if cls == 'CrewsVehicleSourceTriggeredAbility' and n == 3 and args[1] in ('true', 'false') \
                and args[2] in ('true', 'false'):
            return out({'e': 'crews_vehicle', 'mounts': flag(args[1]), 'main_phase': flag(args[2])}, args[0])
        # "whenever you cast a spell of the filter, … that spell …": a target pointer at the spell
        if cls == 'SpellCastControllerTriggeredAbility' and n == 4 and args[3] == 'SetTargetPointer.SPELL':
            return out({'e': 'spell_cast', 'filter': self.filter(args[1]), 'who': 'you'}, args[0], flag(args[2]), True)
        # "when this dies, return it to its owner's hand at the beginning of the next end step"
        if cls == 'DiesSourceTriggeredAbility' and n == 3 and args[1] == 'false' and args[2] == 'SetTargetPointer.CARD' \
                and re.fullmatch(r'new CreateDelayedTriggeredAbilityEffect\(new AtTheBeginOfNextEndStepDelayedTriggeredAbility\('
                                 r'new ReturnToHandTargetEffect\(\)\)\)(\.setText\(.*\))?', args[0], re.S):
            return self.ability('new DiesSourceTriggeredAbility(new ReturnSourceToHandNextEndStepEffect(),false)')
        # "when this enters and at the beginning of your upkeep"
        if cls == 'OrTriggeredAbility' and n == 4 and args[0].strip() == 'Zone.BATTLEFIELD' \
                and args[2].strip() == 'new EntersBattlefieldTriggeredAbility(null)' \
                and args[3].strip() == 'new BeginningOfUpkeepTriggeredAbility(null)':
            return out({'e': 'enters_or_upkeep'}, args[1])
        # Voice of Resurgence: "whenever an opponent casts a spell during your turn or when this dies"
        if cls == 'OrTriggeredAbility' and n == 4 and args[0].strip() == 'Zone.BATTLEFIELD' \
                and canonical(args[2]) == 'new SpellCastOpponentTriggeredAbility(null,StaticFilters.FILTER_SPELL_A,false).withTriggerCondition(MyTurnCondition.instance)' \
                and canonical(args[3]) == 'new DiesSourceTriggeredAbility(null,false)':
            return out({'e': 'opponent_casts_on_your_turn_or_dies'}, args[1])
        # "whenever a creature an opponent controls becomes tapped, if it isn't being declared as an attacker"
        # (effect, optional: Verity Circle)
        if cls == 'TappedNotAttackingTriggeredAbility' and n == 2:
            return out({'e': 'becomes_tapped_all', 'filter': [CREATURE, {'p': 'controller', 'who': 'opponent'}],
                        'not_attacking': True}, args[0], flag(args[1]))
        # "whenever a <filter> becomes tapped" ([Zone.BATTLEFIELD,] effect, optional[, filter[, setTargetPointer]])
        if cls == 'BecomesTappedTriggeredAbility' and n in (2, 3, 4):
            return out({'e': 'becomes_tapped_all',
                        'filter': self.filter(args[2] if n >= 3 else 'StaticFilters.FILTER_PERMANENT_A')},
                       args[0], flag(args[1]), n == 4 and flag(args[3]))
        if cls == 'BecomesTappedTriggeredAbility' and n == 5 and args[0] == 'Zone.BATTLEFIELD':
            return out({'e': 'becomes_tapped_all', 'filter': self.filter(args[3])},
                       args[1], flag(args[2]), flag(args[4]))
        if cls == 'AnnihilatorAbility' and n == 1 and re.fullmatch(r'\d+', args[0]):
            k = int(args[0])
            words = {1: 'a permanent', 2: 'two permanents', 3: 'three permanents', 4: 'four permanents',
                     5: 'five permanents', 6: 'six permanents'}.get(k, f'{k} permanents')
            return {'class': 'TriggeredAbility', 'java': 'AnnihilatorAbility', 'optional': False,
                    'on': {'e': 'attacks'}, 'set_target_pointer_player': True,
                    'effects': [{'class': 'SacrificeEffect', 'filter': [], 'amount': k}],
                    'rule': f'Annihilator {k} <i>(Whenever this creature attacks, defending player sacrifices {words}.)</i>'}
        if cls == 'MeleeAbility' and n == 0:
            return {'class': 'TriggeredAbility', 'java': 'MeleeAbility', 'optional': False,
                    'on': {'e': 'attacks'},
                    'effects': [{'class': 'BoostSourceEffect',
                                 'power': {'v': 'attacked_this_combat_opponents_count'},
                                 'toughness': {'v': 'attacked_this_combat_opponents_count'},
                                 'duration': 'EndOfTurn'}],
                    'rule': 'melee <i>(Whenever this creature attacks, it gets +1/+1 until end of turn for each opponent you attacked this combat.)</i>'}
        if cls == 'PutIntoGraveFromBattlefieldAllTriggeredAbility' and n in (4, 5):
            only_yours = n == 5 and flag(args[4])
            kind = {'true': 'card', 'false': None, 'SetTargetPointer.PERMANENT': 'card',
                    'SetTargetPointer.CARD': 'card', 'SetTargetPointer.NONE': None}.get(args[3], '?')
            if kind == '?':
                raise Unsupported(cls + ' overload')
            on = {'e': 'dies_all', 'filter': self.filter(args[2]), 'include_self': True}
            if only_yours:
                on['only_to_controller_graveyard'] = True
            return out(on, args[0], flag(args[1]), kind == 'card')
        if cls == 'DiesCreatureTriggeredAbility':
            # (Zone.BATTLEFIELD, effect, optional, filter, pointer): the pointer a flag or `SetTargetPointer`
            # (PERMANENT: at the card it became; PLAYER: at the dying creature's controller)
            # (an emblem's, `Zone.COMMAND`, the same: its triggers wait from the command zone)
            # (Zone.GRAVEYARD, effect, optional, filter, false): while this card is in its owner's graveyard
            # (Furious Forebear)
            if n == 5 and args[0] == 'Zone.GRAVEYARD' and args[3] not in ('true', 'false') \
                    and args[4] in ('false', 'SetTargetPointer.NONE'):
                return out({'e': 'dies_all', 'filter': self.filter(args[3]), 'graveyard': True}, args[1],
                           flag(args[2]))
            if n == 5 and args[0] in ('Zone.BATTLEFIELD', 'Zone.COMMAND') and args[3] not in ('true', 'false'):
                kind = {'true': 'card', 'false': None, 'SetTargetPointer.PERMANENT': 'card', 'SetTargetPointer.NONE': None,
                        'SetTargetPointer.PLAYER': 'player'}.get(args[4], '?')
                if kind == '?':
                    raise Unsupported(cls + ' overload')
                a = out({'e': 'dies_all', 'filter': self.filter(args[3]), 'include_self': True}, args[1],
                        flag(args[2]), kind == 'card')
                if kind == 'player':
                    a['set_target_pointer_player'] = True
                return a
            if n >= 3 and args[2] not in ('true', 'false'):
                ptr = n > 3 and (flag(args[3]) if args[3] in ('true', 'false') else args[3] == 'SetTargetPointer.PERMANENT')
                return out({'e': 'dies_all', 'filter': self.filter(args[2]), 'include_self': True}, args[0],
                           flag(args[1]), ptr)
            if n in (2, 3, 4):
                another = n >= 3 and flag(args[2])
                ptr = n == 4 and (args[3] == 'SetTargetPointer.PERMANENT' if args[3] not in ('true', 'false') else flag(args[3]))
                return out({'e': 'dies_all', 'filter': [CREATURE] + ([{'p': 'another'}] if another else []),
                            'include_self': not another}, args[0], flag(args[1]), ptr)
            raise Unsupported(cls + ' overload')
        # "whenever a creature dealt damage by this creature this turn dies" (Sengir Vampire): a dies trigger of any
        # creature the source damaged this turn (the `DealtDamageAndDiedTriggeredAbility` predicate handler), its
        # pointer at the card it became
        if cls == 'DealtDamageAndDiedTriggeredAbility' and n in (1, 2):
            damaged = {'p': 'card', 'handler': 'DealtDamageAndDiedTriggeredAbility'}
            return out({'e': 'dies_all', 'filter': [CREATURE, damaged], 'include_self': True}, args[0],
                       n == 2 and flag(args[1]), True)
        if cls == 'DealtDamageAndDiedTriggeredAbility' and n == 4 and args[3] == 'SetTargetPointer.CARD':
            damaged = {'p': 'card', 'handler': 'DealtDamageAndDiedTriggeredAbility'}
            return out({'e': 'dies_all', 'filter': self.filter(args[2]) + [damaged], 'include_self': True},
                       args[0], flag(args[1]), True)
        # whenever a permanent of the filter deals combat damage to a player
        if cls == 'DealsDamageToAPlayerAllTriggeredAbility' and n == 5 and args[3] == 'SetTargetPointer.NONE' \
                and args[4] == 'true':
            return out({'e': 'combat_damage_to_player_all', 'filter': self.filter(args[1])}, args[0], flag(args[2]))
        if cls == 'AttacksAloneSourceTriggeredAbility' and n == 1:
            return out({'e': 'attacks_alone'}, args[0])
        # "at end of combat" (every combat)
        if cls == 'EndOfCombatTriggeredAbility' and n == 2 and args[1] in ('true', 'false'):
            return out({'e': 'step_begins', 'step': 'endcombat', 'who': 'any'}, args[0], flag(args[1]))
        # "when enchanted artifact is put into a graveyard, return that card to its owner's hand"
        if cls == 'DiesAttachedTriggeredAbility' and n in (3, 4) and args[0] == 'new ReturnToHandAttachedEffect()' \
                and args[2:] in (['false'], ['false', 'false']):
            return out({'e': 'dies_attached'}, 'new ReturnToHandTargetEffect()', False)
        # whenever a permanent of the filter leaves the battlefield
        if cls == 'LeavesBattlefieldAllTriggeredAbility' and n == 3 and args[2] in ('true', 'false'):
            return out({'e': 'leaves_all', 'filter': self.filter(args[1])}, args[0], flag(args[2]))
        if cls == 'LeavesBattlefieldAllTriggeredAbility' and n == 2:
            return out({'e': 'leaves_all', 'filter': self.filter(args[1])}, args[0])
        # `ZoneChangeAllTriggeredAbility(Zone.BATTLEFIELD, Zone.BATTLEFIELD, null, …)`: a permanent of the filter
        # leaves the battlefield (to anywhere)
        if cls == 'ZoneChangeAllTriggeredAbility' and n == 7 and args[:3] == ['Zone.BATTLEFIELD', 'Zone.BATTLEFIELD', 'null'] \
                and re.fullmatch(r'"[^"]*"', args[5]):
            return out({'e': 'leaves_all', 'filter': self.filter(args[4])}, args[3], flag(args[6]))
        # `ZoneChangeAllTriggeredAbility(Zone.BATTLEFIELD, Zone.BATTLEFIELD, Zone.HAND, …)`: a permanent of the filter
        # returned to its owner's hand from the battlefield (Tameshi)
        if cls == 'ZoneChangeAllTriggeredAbility' and n == 7 \
                and args[:3] == ['Zone.BATTLEFIELD', 'Zone.BATTLEFIELD', 'Zone.HAND'] and re.fullmatch(r'"[^"]*"', args[5]):
            return out({'e': 'leaves_all', 'filter': self.filter(args[4]), 'to_hand': True}, args[3], flag(args[6]))
        if cls == 'AttacksWithCreaturesTriggeredAbility' and n in (2, 3):
            if not re.fullmatch(r'\d+', args[1]):
                raise Unsupported(cls + '(' + ','.join(args) + ')')
            if n == 2:
                return out({'e': 'attacks_with', 'min': int(args[1]), 'filter': [CREATURE]}, args[0])
            if n == 3:
                return out({'e': 'attacks_with', 'min': int(args[1]), 'filter': self.filter(args[2])}, args[0])
        # (zone, effect, min, filter[, setTargetPointer[, optional]]): from the battlefield or the graveyard; the
        # pointer is at every attacker of the filter ("they gain deathtouch")
        if cls == 'AttacksWithCreaturesTriggeredAbility' and n in (4, 5, 6) \
                and args[0] in ('Zone.BATTLEFIELD', 'Zone.GRAVEYARD') and re.fullmatch(r'\d+', args[2]) \
                and all(a in ('true', 'false') for a in args[4:]):
            on = {'e': 'attacks_with', 'min': int(args[2]), 'filter': self.filter(args[3])}
            if args[0] == 'Zone.GRAVEYARD':
                on['graveyard'] = True
            return out(on, args[1], n == 6 and flag(args[5]), n >= 5 and flag(args[4]))
        if cls == 'AttacksWithCreaturesTriggeredAbility':
            raise Unsupported(cls + ' overload')
        # "whenever you attack a player with N or more creatures of the filter"
        if cls == 'AttacksPlayerWithCreaturesTriggeredAbility':
            tp, min_atk, only_opp, opt, filt, eff = None, 1, False, False, [CREATURE, YOU], None
            if n == 2:
                eff, tp = args[0], args[1]
            elif n == 3:
                eff, filt, tp = args[0], self.filter(args[1]), args[2]
            elif n == 5 and re.fullmatch(r'\d+', args[1]):
                eff, min_atk, filt, tp, only_opp = args[0], int(args[1]), self.filter(args[2]), args[3], flag(args[4])
            elif n == 7 and args[0] == 'Zone.BATTLEFIELD' and re.fullmatch(r'\d+', args[2]):
                eff, min_atk, filt, tp, only_opp, opt = args[1], int(args[2]), self.filter(args[3]), args[4], flag(args[5]), flag(args[6])
            if tp in ('SetTargetPointer.NONE', 'SetTargetPointer.PLAYER', 'SetTargetPointer.PERMANENT'):
                on = {'e': 'attacks_player_with', 'filter': filt}
                if min_atk != 1:
                    on['min'] = min_atk
                if only_opp:
                    on['only_opponents'] = True
                a = out(on, eff, opt, tp == 'SetTargetPointer.PERMANENT')
                if tp == 'SetTargetPointer.PLAYER':
                    a['set_target_pointer_player'] = True
                return a
        if cls == 'AttacksCreatureYouControlTriggeredAbility':
            filt, pointer = [CREATURE, YOU], False
            if n == 3 and args[2] in ('true', 'false'):
                pointer = flag(args[2])
            elif n >= 3:
                filt = self.filter(args[2])
                pointer = n == 4 and flag(args[3])
            return out({'e': 'attacks_all', 'filter': filt}, args[0], n >= 2 and flag(args[1]), pointer)
        # "when you sacrifice {this}": a sacrifice of the source itself (`SACRIFICED_PERMANENT` naming it)
        if cls == 'CounterRemovedFromSourceWhileExiledTriggeredAbility' and n in (2, 3) and args[0] in COUNTERS:
            return out({'e': 'counter_removed_while_exiled', 'counter': COUNTERS[args[0]]}, args[1],
                       n == 3 and flag(args[2]))
        if cls == 'UnattachedTriggeredAbility' and n == 2:
            return out({'e': 'unattached'}, args[0], flag(args[1]))
        if cls == 'BlocksOrBecomesBlockedByOneOrMoreTriggeredAbility' and n in (2, 3, 4):
            filt = self.filter(args[1] if n >= 3 else 'StaticFilters.FILTER_PERMANENT_CREATURE')
            opt = flag(args[1] if n == 2 else args[2])
            return out({'e': 'blocks_or_becomes_blocked_by_one_or_more', 'filter': filt}, args[0], opt)
        if cls == 'WonCoinFlipControllerTriggeredAbility' and n in (1, 2):
            return out({'e': 'won_coin_flip'}, args[0], n == 2 and flag(args[1]))
        if cls == 'WonCoinFlipControllerTriggeredAbility' and n == 3 and args[0] == 'Zone.BATTLEFIELD':
            return out({'e': 'won_coin_flip'}, args[1], flag(args[2]))
        if cls == 'TheRingTemptsYouTriggeredAbility' and n == 1:
            return out({'e': 'tempted_by_ring'}, args[0])
        if cls == 'TheRingTemptsYouTriggeredAbility' and n == 3 and args[0] in ('Zone.BATTLEFIELD', 'Zone.GRAVEYARD'):
            ev = 'tempted_by_ring_graveyard' if args[0] == 'Zone.GRAVEYARD' else 'tempted_by_ring'
            return out({'e': ev}, args[1], flag(args[2]))
        if cls == 'TheRingTemptsYouChooseAnotherTriggeredAbility' and n in (1, 2):
            return out({'e': 'tempted_by_ring_choose_another'}, args[0], n == 2 and flag(args[1]))
        if cls == 'SacrificeSourceTriggeredAbility' and n in (1, 2) and (n == 1 or args[1] in ('true', 'false')):
            return out({'e': 'sacrificed', 'filter': [{'p': 'not', 'x': {'p': 'another'}}], 'who': 'you'}, args[0],
                       n == 2 and flag(args[1]))
        if cls == 'SacrificePermanentTriggeredAbility':
            # from its card in its owner's graveyard (Curious Cadaver)
            if n == 6 and args[0] == 'Zone.GRAVEYARD' and args[4] == 'SetTargetPointer.NONE':
                return out({'e': 'sacrificed', 'filter': self.filter(args[2]),
                            'who': self.value('target_controller', args[3]), 'graveyard': True}, args[1],
                           flag(args[5]))
            if n == 6 and args[0] == 'Zone.BATTLEFIELD' and args[4] in ('SetTargetPointer.NONE', 'SetTargetPointer.PLAYER'):
                return out({'e': 'sacrificed', 'filter': self.filter(args[2]),
                            'who': self.value('target_controller', args[3])}, args[1], flag(args[5]),
                           args[4] == 'SetTargetPointer.PLAYER')
            # `SetTargetPointer.PERMANENT` for a card's own effect, which reads the sacrificed permanent
            # (`StackItem::sacrificed_permanent`: Rakdos, the Muscle), or target-reading effects (It That Betrays)
            if n == 6 and args[0] == 'Zone.BATTLEFIELD' and args[4] == 'SetTargetPointer.PERMANENT':
                a = out({'e': 'sacrificed', 'filter': self.filter(args[2]),
                         'who': self.value('target_controller', args[3])}, args[1], flag(args[5]))
                if a['effects'][0].get('class') != 'CardEffect':
                    a['on']['to_permanent'] = True
                return a
            if n in (2, 3):
                return out({'e': 'sacrificed', 'filter': self.filter(args[1]),
                            'who': self.value('target_controller', args[2]) if n == 3 else 'you'}, args[0])
            raise Unsupported(cls + ' overload')
        # (effect, cost): once each turn, from the battlefield
        if cls == 'LimitedTimesPerTurnActivatedAbility' and n == 2 and not args[0].strip().startswith('Zone.'):
            return {'class': cls, 'java': cls, 'effects': [self.effect(args[0])], 'cost': [self.cost(args[1])],
                    'limit': 1}
        if cls == 'LimitedTimesPerTurnActivatedAbility' and n in (3, 4, 5) and args[0] == 'Zone.BATTLEFIELD' \
                and (n == 3 or re.fullmatch(r'\d+', args[3])):
            a = {'class': cls, 'java': cls, 'effects': [self.effect(args[1])], 'cost': [self.cost(args[2])],
                 'limit': int(args[3]) if n > 3 else 1}
            if n == 5:
                a['condition'] = self.condition(args[4])
            return a
        # "whenever you tap a creature for mana, add an additional {G}"
        if cls == 'TapForManaAllTriggeredManaAbility' and n == 3:
            raw_eff = re.sub(r'^\(\s*ManaEffect\s*\)\s*', '', self.strip_setters(args[0])).strip()
            var_eff = self.vars.get(raw_eff)
            if args[2] == 'SetTargetPointer.NONE' \
                    and (m := re.fullmatch(r'new BasicManaEffect\(Mana\.(White|Blue|Black|Red|Green)Mana\(1\)\)',
                                           self.strip_setters(raw_eff))):
                return {'class': cls, 'java': cls, 'filter': self.filter(args[1]),
                        'color': {'White': 'W', 'Blue': 'U', 'Black': 'B', 'Red': 'R', 'Green': 'G'}[m.group(1)]}
            if args[2] == 'SetTargetPointer.PLAYER' \
                    and (m := re.fullmatch(r'new AddManaToManaPoolTargetControllerEffect\(new Mana\(ColoredManaSymbol\.([WUBRG])\),"their"\)',
                                           self.strip_setters(raw_eff))):
                return {'class': cls, 'java': cls, 'filter': self.filter(args[1]), 'color': m.group(1),
                        'any_player': True}
            if args[2] == 'SetTargetPointer.PLAYER' and isinstance(var_eff, dict) \
                    and var_eff.get('class') == 'AddManaToManaPoolTargetControllerEffect' \
                    and var_eff.get('colorless', 0) == 0 and sum(var_eff.get('colored', [])) == 1:
                cidx = var_eff['colored'].index(1)
                return {'class': cls, 'java': cls, 'filter': self.filter(args[1]), 'color': 'WUBRG'[cidx],
                        'any_player': True}
            # "whenever a player taps a land for mana, that player adds one mana of any type that land produced"
            # (Zhur-Taa Ancient; the filter as Java matches it, so any player's unless it says "you")
            if args[2] == 'SetTargetPointer.PERMANENT' \
                    and (raw_eff == 'new AddManaOfAnyTypeProducedEffect()'
                         or (isinstance(var_eff, dict) and var_eff.get('class') == 'AddManaOfAnyTypeProducedEffect')):
                return {'class': cls, 'java': cls, 'filter': self.filter(args[1]), 'color': 'produced',
                        'any_player': True}
        # non-mana "whenever <filter> is tapped for mana" trigger (Manabarbs, Burning Earth, Sanctimony, etc.)
        if cls == 'TapForManaAllTriggeredAbility' and n in (3, 4) \
                and args[2] in ('SetTargetPointer.NONE', 'SetTargetPointer.PERMANENT', 'SetTargetPointer.PLAYER'):
            a = out({'e': 'tap_for_mana_all', 'filter': self.filter(args[1])}, args[0],
                    n == 4 and flag(args[3]), args[2] == 'SetTargetPointer.PERMANENT')
            if args[2] == 'SetTargetPointer.PLAYER':
                a['set_target_pointer_player'] = True
            return a
        # "whenever enchanted land is tapped for mana, its controller adds …"
        if cls == 'EnchantedTappedTriggeredManaAbility' and n in (1, 2):
            e = self.strip_setters(args[0])
            if e == 'new AddManaAnyColorAttachedControllerEffect()':
                return {'class': cls, 'java': cls, 'color': 'any', 'amount': 1}
            if e == 'new DawnsReflectionManaEffect()':
                return {'class': cls, 'java': cls, 'color': 'any', 'amount': 2}
            if e == 'new UtopiaSprawlEffect()':
                return {'class': cls, 'java': cls, 'color': 'chosen', 'amount': 1}
            if e == 'new MarketFestivalManaEffect()':
                return {'class': cls, 'java': cls, 'color': 'any', 'amount': 2, 'aura_controller': True}
            m = re.fullmatch(r'new AddManaToManaPoolTargetControllerEffect\(new Mana\(ColoredManaSymbol\.([WUBRG])\),'
                             r'"their"\)', e)
            if m:
                return {'class': cls, 'java': cls, 'color': m.group(1), 'amount': 1}
            m2 = re.fullmatch(r'new AddManaToManaPoolTargetControllerEffect\(Mana\.(White|Blue|Black|Red|Green)Mana\((\d+)\),'
                              r'"their"\)', e)
            if m2:
                return {'class': cls, 'java': cls,
                        'color': {'White': 'W', 'Blue': 'U', 'Black': 'B', 'Red': 'R', 'Green': 'G'}[m2.group(1)],
                        'amount': int(m2.group(2))}
        # gift (an instant's or sorcery's: the gift is given as it resolves, before its effects)
        if cls == 'GiftAbility' and n == 2 and args[0] == 'this' and args[1] in GIFTS:
            name, tok = GIFTS[args[1]]
            out = {'class': cls, 'java': cls, 'name': name}
            if tok:
                out['token'] = token(tok)
            if args[1] in UNTAPPED_GIFTS:
                out['untapped'] = True
            return out
        if cls == 'DethroneAbility' and n == 0:
            return {'class': 'TriggeredAbility', 'java': cls, 'on': {'e': 'dethrone'}, 'optional': False,
                    'effects': [{'class': 'AddCountersSourceEffect', 'counter': {'name': '+1/+1', 'amount': 1}}],
                    'rule': 'Dethrone <i>(Whenever this creature attacks the player with the most life or tied for most life, put a +1/+1 counter on it.)</i>'}
        if cls == 'RampageAbility' and n in (1, 2) and args[0].strip().isdigit():
            amt = int(args[0].strip())
            v = {'v': 'blocking_creatures_beyond_first', 'factor': amt}
            return {'class': 'TriggeredAbility', 'java': cls, 'on': {'e': 'becomes_blocked'}, 'optional': False,
                    'effects': [{'class': 'BoostSourceEffect', 'power': v, 'toughness': v, 'duration': 'EndOfTurn'}],
                    'rule': f'rampage {amt}'}
        # training: "whenever this attacks with another creature with greater power, put a +1/+1 counter on this"
        if cls == 'TrainingAbility' and n == 0:
            return {'class': 'TriggeredAbility', 'java': cls, 'on': {'e': 'training'}, 'optional': False,
                    'effects': [{'class': 'AddCountersSourceEffect', 'counter': {'name': '+1/+1', 'amount': 1}}]}
        # firebending N: "whenever this attacks, add N {R}; it lasts until end of combat"
        if cls == 'FirebendingAbility' and n == 1 and re.fullmatch(r'\d+', args[0]):
            return {'class': 'TriggeredAbility', 'java': cls, 'on': {'e': 'attacks'}, 'optional': False,
                    'effects': [{'class': 'FirebendingEffect', 'amount': int(args[0])}]}
        # firebending X, where X is a value (this creature's power)
        if cls == 'FirebendingAbility' and n == 1:
            return {'class': 'TriggeredAbility', 'java': cls, 'on': {'e': 'attacks'}, 'optional': False,
                    'effects': [{'class': 'FirebendingEffect', 'amount': self.amount(args[0])}]}
        # (no condition: Zahid, Djinn of the Lamp)
        if cls == 'AlternativeCostSourceAbility' and n == 3 and args[1].strip() == 'null' and args[2].strip().startswith('"') \
                and args[0].startswith('new '):
            return {'class': cls, 'java': cls, 'costs': [self.cost(args[0])]}
        if cls == 'AlternativeCostSourceAbility' and n == 3 and args[2].strip().startswith('"'):
            return {'class': cls, 'java': cls, 'costs': [self.cost(args[0])], 'condition': self.condition(args[1])}
        # "you may pay {cost} rather than pay this spell's mana cost" (if the condition holds); costs added to it with
        # `addCost` are paid with it
        if cls == 'AlternativeCostSourceAbility' and n == 2 and args[0].strip() == 'null':
            return {'class': cls, 'java': cls, 'costs': [], 'condition': self.condition(args[1])}
        if cls == 'AlternativeCostSourceAbility' and n in (1, 2) and args[0].startswith('new ') \
                and not re.match(r'new \w+Condition\b', args[0]):
            out = {'class': cls, 'java': cls, 'costs': [self.cost(args[0])]}
            if n == 2:
                out['condition'] = self.condition(args[1])
            return out
        # (its own ATTACKER_DECLARED trigger, so it waits before the DECLARED_ATTACKERS "whenever this attacks" ones:
        # Goblin Guide's before Impetuous Devils')
        if cls == 'GoblinGuideTriggeredAbility' and args == ['new GoblinGuideEffect()', 'false']:
            return {'class': 'TriggeredAbility', 'java': cls, 'on': {'e': 'attacker_declared'}, 'optional': False,
                    'effects': [{'class': 'GoblinGuideEffect'}]}
        if cls in ('SpreeAbility', 'TieredAbility') and args == ['this']:
            return {'class': cls, 'java': cls}
        if cls == 'OffspringAbility' and n == 1 and re.fullmatch(r'"(\{[^"]*\})+"', args[0]):
            return {'class': cls, 'java': cls, 'cost': args[0][1:-1]}
        # backup N: "when this enters, put N +1/+1 counters on target creature; if that's another creature, it gains
        # the following abilities until end of turn" (the abilities added with `backupAbility.addAbility`)
        if cls == 'BackupAbility' and n == 2 and args[0] == 'this' and args[1].isdigit():
            return {'class': 'TriggeredAbility', 'java': cls, 'on': {'e': 'enters'}, 'optional': False,
                    'effects': [{'class': 'BackupEffect', 'amount': int(args[1]), 'abilities': []}],
                    'targets': [{'class': 'TargetPermanent', 'filter': [CREATURE]}]}
        # miracle: when drawn as the first card this turn, may reveal and cast for this cost
        if cls == 'MiracleAbility' and n == 1 and (m := re.fullmatch(r'"((\{[^"]*\})+)"', args[0].strip())):
            return {'class': cls, 'java': cls, 'cost': m.group(1)}
        # madness: the static (its replacement: discarded into exile), then its "when this card is exiled this way"
        # trigger, listed on its own (`MadnessTriggeredAbility`, a sub-ability)
        if cls == 'MadnessAbility' and n in (1, 2) and (m := re.fullmatch(r'new ManaCostsImpl<>\("((\{[^"]*\})+)"\)(?:\.setText\([^)]*\))?', canonical(args[0].strip()))) \
                and (n == 1 or args[1].strip().isdigit()):
            return {'class': cls, 'java': cls, 'cost': m.group(1), 'life': int(args[1]) if n == 2 else 0}
        # disturb: the card's back face cast from the graveyard for this cost (`SpellTransformedAbility`)
        if cls == 'DisturbAbility' and n == 2 and args[0] == 'this' and re.fullmatch(r'"(\{[^"]*\})+"', args[1].strip()):
            return {'class': cls, 'java': cls, 'cost': args[1].strip()[1:-1]}
        # sneak: a spell ability of its own, for its sneak cost and an unblocked attacker returned to hand
        if cls == 'SneakAbility' and n == 2 and args[0] == 'this' and re.fullmatch(r'"(\{[^"]*\})+"', args[1].strip()):
            return {'class': cls, 'java': cls, 'cost': args[1].strip()[1:-1]}
        # web-slinging: a spell ability of its own, for its cost and a tapped creature you control returned to hand
        if cls == 'WebSlingingAbility' and n == 2 and args[0] == 'this' and re.fullmatch(r'"(\{[^"]*\})+"', args[1].strip()):
            return {'class': cls, 'java': cls, 'cost': args[1].strip()[1:-1]}
        # awaken: a spell ability of its own, for its awaken cost, with a target land you control too
        if cls == 'AwakenAbility' and n == 3 and args[0] == 'this' and args[1].strip().isdigit() \
                and re.fullmatch(r'"(\{[^"]*\})+"', args[2].strip()):
            return {'class': cls, 'java': cls, 'amount': int(args[1]), 'cost': args[2].strip()[1:-1]}
        # escalate: the spell costs this more for each mode chosen beyond the first
        if cls == 'EscalateAbility' and n == 1:
            return {'class': cls, 'java': cls, 'cost': [self.cost(args[0])]}
        # strive: the spell costs this more for each target beyond the first (of its "any number of" target)
        if cls == 'StriveAbility' and n == 1 and re.fullmatch(r'"(\{[^"]*\})+"', args[0]):
            return {'class': cls, 'java': cls, 'cost': args[0][1:-1]}
        # mutate: a spell ability of its own, for its mutate cost, targeting a non-Human creature you own
        if cls == 'MutateAbility' and n == 2 and args[0] == 'this' and re.fullmatch(r'"(\{[^"]*\})+"', args[1]):
            return {'class': cls, 'java': cls, 'cost': args[1][1:-1]}
        # bestow: cast as an Aura spell with enchant creature for this
        if cls == 'BestowAbility' and n == 2 and args[0] == 'this' and re.fullmatch(r'"(\{[^"]*\})+"', args[1]):
            return {'class': cls, 'java': cls, 'cost': args[1][1:-1]}
        if cls == 'PrototypeAbility' and n == 4 and args[0] == 'this' and re.fullmatch(r'"(\{[^"]*\})+"', args[1]) \
                and args[2].isdigit() and args[3].isdigit():
            return {'class': cls, 'java': cls, 'mana': args[1][1:-1], 'power': int(args[2]), 'toughness': int(args[3])}
        if cls == 'BlitzAbility' and n == 2 and args[0] == 'this' and re.fullmatch(r'"(\{[^"]*\})+"', args[1]):
            return {'class': cls, 'java': cls, 'mana': args[1][1:-1], 'cost': []}
        if cls == 'WardAbility' and n in (1, 2) and (n == 1 or args[1] in ('true', 'false')):
            return {'class': 'WardAbility', 'java': cls, 'hint': n == 1 or args[1] == 'true',
                    'effects': [{'class': 'CounterUnlessPaysEffect', 'cost': [self.cost(args[0])]}]}
        if cls == 'CascadeAbility' and args in ([], ['false'], ['true']):
            with_reminder = not args or args[0] == 'true'
            rule = ('cascade <i>(When you cast this spell, exile cards from the top of your library until you exile a'
                    ' nonland card that costs less. You may cast it without paying its mana cost. Put the exiled cards'
                    ' on the bottom of your library in a random order.)</i>') if with_reminder else 'cascade'
            return {'class': 'CascadeAbility', 'java': cls, 'rule': rule}
        if cls == 'ChannelAbility' and n == 2 and re.fullmatch(r'"(\{[^"]*\})"', args[0]):
            return {'class': 'ChannelAbility', 'java': cls, 'cost': [{'class': 'ManaCost', 'cost': args[0][1:-1]},
                                                                     {'class': 'DiscardSourceCost'}],
                    'effects': [self.effect(args[1])]}
        # the fetch lands: {T}, pay 1 life (unless withDamage is false), sacrifice it: a land card of either subtype
        if cls == 'FetchLandActivatedAbility' and n in (2, 3):
            subs = args[-2:]
            if not all(re.fullmatch(r'SubType\.[A-Z]+', s) for s in subs) or (n == 3 and args[0] not in ('true', 'false')):
                raise Unsupported('FetchLandActivatedAbility ' + ','.join(args))
            cost = [{'class': 'TapSourceCost'}]
            if n == 2 or args[0] == 'true':
                cost.append({'class': 'PayLifeCost', 'amount': 1})
            cost.append({'class': 'SacrificeSourceCost'})
            names = [self.value('subtype', s) for s in subs]
            return {'class': 'SimpleActivatedAbility', 'java': cls, 'cost': cost,
                    'effects': [{'class': 'SearchLibraryEffect', 'filter': [{'p': 'or', 'xs': [{'p': 'subtype', 's': x} for x in names]}],
                                 'min': 1, 'max': 1, 'to': 'BATTLEFIELD', 'optional': False}]}
        if cls == 'CyclingAbility' and n == 1 and (m := re.fullmatch(r'new GenericManaCost\((\d+)\)', args[0])):
            return {'class': 'CyclingAbility', 'java': cls, 'cost': [{'class': 'ManaCost', 'cost': '{' + m.group(1) + '}'},
                                                                     {'class': 'DiscardSourceCost'}],
                    'effects': [{'class': 'DrawCardSourceControllerEffect', 'amount': 1}]}
        if cls == 'CyclingAbility' and n == 1 and (m := re.fullmatch(r'new ManaCostsImpl<>\("(\{[^"]*\})"\)', args[0])):
            return {'class': 'CyclingAbility', 'java': cls, 'cost': [{'class': 'ManaCost', 'cost': m.group(1)},
                                                                     {'class': 'DiscardSourceCost'}],
                    'effects': [{'class': 'DrawCardSourceControllerEffect', 'amount': 1}]}
        # typecycling (`CyclingAbility(cost, filter, text)`, Halflingcycling): cycling that searches for a card of the
        # filter, revealed, into your hand
        if cls == 'CyclingAbility' and n == 3 and re.fullmatch(r'"[^"]*"', args[2]):
            cost = self.cost(args[0])
            if cost.get('class') != 'ManaCost':
                raise Unsupported(cls + ' cost ' + args[0])
            return {'class': 'CyclingAbility', 'java': cls, 'cost': [cost, {'class': 'DiscardSourceCost'}],
                    'effects': [{'class': 'SearchLibraryEffect', 'filter': self.filter(args[1]), 'min': 1, 'max': 1,
                                 'to': 'HAND'}]}
        if cls == 'DealsCombatDamageToAPlayerOrPlaneswalkerTriggeredAbility' and n == 2:
            return out({'e': 'combat_damage_to_player_or_planeswalker'}, args[0], flag(args[1]))
        # X is the damage dealt (`SavedDamageValue.MANY`)
        if cls == 'DealsCombatDamageToAPlayerOrBattleTriggeredAbility' and n == 2:
            return out({'e': 'combat_damage_to_player_or_battle'}, args[0], flag(args[1]))
        if cls == 'FlurryAbility' and n == 1:
            return out({'e': 'cast_second_spell', 'who': 'you'}, args[0])
        if cls == 'CastSecondSpellTriggeredAbility' and n == 2:
            who = 'active' if args[1].strip() == 'TargetController.ACTIVE' else self.value('target_controller', args[1])
            return out({'e': 'cast_second_spell', 'who': who}, args[0])
        if cls == 'BecomesExertSourceTriggeredAbility' and n == 1:
            return out({'e': 'exerted'}, args[0])
        if cls == 'ExertCreatureControllerTriggeredAbility' and n == 1:
            return out({'e': 'exerted_creature_you'}, args[0])
        if cls == 'CycleTriggeredAbility' and n in (1, 2):
            return out({'e': 'cycled'}, args[0], n == 2 and flag(args[1]))
        if cls == 'CycleAllTriggeredAbility' and n == 2:
            return out({'e': 'any_cycle'}, args[0], flag(args[1]))
        if cls == 'DiscardedByOpponentTriggeredAbility' and n == 1:
            return out({'e': 'discarded_by_opponent'}, args[0])
        if cls == 'GrandeurAbility' and n == 2 and re.fullmatch(r'"[^"]*"', args[1]):
            name = args[1][1:-1]
            return {
                'class': 'SimpleActivatedAbility',
                'java': cls,
                'effects': [self.effect(args[0])],
                'cost': [{'class': 'DiscardCardCost', 'filter': [{'p': 'name', 'n': name}, {'p': 'another'}], 'amount': 1}],
            }
        if cls == 'MeditateAbility' and n == 1:
            return {
                'class': 'ActivateAsSorceryActivatedAbility',
                'java': cls,
                'effects': [{'class': 'ReturnToHandSourceEffect', 'battlefield_only': True}],
                'cost': [self.cost(args[0])],
            }
        if cls == 'RecoverAbility' and n == 2 and args[1] == 'this':
            return {
                'class': 'TriggeredAbility',
                'java': cls,
                'on': {'e': 'dies_all', 'filter': [CREATURE, {'p': 'owner', 'who': 'you'}], 'graveyard': True},
                'effects': [{
                    'class': 'DoIfCostPaid',
                    'effect': {'class': 'ReturnToHandSourceEffect', 'battlefield_only': False},
                    'otherwise': [{'class': 'CardEffect', 'handler': 'ExileSourceEffect'}],
                    'cost': [self.cost(args[0])],
                }],
                'optional': False,
            }
        if cls == 'DemonstrateAbility' and n == 0:
            return {
                'class': 'TriggeredAbility',
                'java': cls,
                'on': {'e': 'cast_this'},
                'effects': [{'class': 'DemonstrateEffect'}],
                'optional': True,
                'rule': "Demonstrate <i>(When you cast this spell, you may copy it. If you do, choose an opponent to also copy it. Players may choose new targets for their copies.)</i>",
            }
        if cls == 'PutIntoGraveFromAnywhereSourceAbility' and n == 1 \
                and canonical(args[0]) == 'new RevealAndShuffleIntoLibrarySourceEffect()':
            return {
                'class': 'PutIntoGraveShuffleIntoLibraryAbility',
                'java': cls,
                'rule': "If {this} would be put into a graveyard from anywhere, reveal {this} and shuffle it into its owner's library instead.",
            }
        if cls == 'DealsDamageToYouAllTriggeredAbility':
            if n == 3:
                filt, eff, opt, only_combat, tp = self.filter(args[0]), args[1], False, flag(args[2]), 'SetTargetPointer.PERMANENT'
            elif n == 6 and args[0] == 'Zone.BATTLEFIELD':
                filt, eff, opt, only_combat, tp = self.filter(args[1]), args[2], flag(args[3]), flag(args[4]), args[5]
            else:
                tp = None
            if tp in ('SetTargetPointer.NONE', 'SetTargetPointer.PERMANENT', 'SetTargetPointer.PLAYER'):
                on = {'e': 'deals_damage_to_you_all', 'filter': filt}
                if only_combat:
                    on['only_combat'] = True
                a = out(on, eff, opt, tp == 'SetTargetPointer.PERMANENT')
                if tp == 'SetTargetPointer.PLAYER':
                    a['set_target_pointer_player'] = True
                return a
        if cls == 'SacrificeIfCastAtInstantTimeTriggeredAbility' and n == 0:
            return {
                'class': 'TriggeredAbility',
                'java': cls,
                'on': {'e': 'sacrifice_if_cast_at_instant_time'},
                'effects': [{'class': 'SacrificeSourceAtNextCleanupEffect'}],
                'rule': "If you cast it any time a sorcery couldn't have been cast, the controller of the permanent it becomes sacrifices it at the beginning of the next cleanup step.",
            }
        if cls == 'CommittedCrimeTriggeredAbility' and n == 1:
            return out({'e': 'committed_crime'}, args[0])
        if cls == 'EntersBattlefieldOrLeavesSourceTriggeredAbility' and n == 2:
            return out({'e': 'enters_or_leaves'}, args[0], flag(args[1]))
        # "whenever one or more artifacts you control leave the battlefield during your turn": once each turn
        if cls == 'OniCultAnvilTriggeredAbility' and n == 0:
            a = self.ability('new LeavesBattlefieldAllTriggeredAbility(new CreateTokenEffect(new ConstructToken()),'
                             'StaticFilters.FILTER_CONTROLLED_PERMANENT_ARTIFACTS,false)')
            a['java'] = cls
            a['limit_per_turn'] = 1
            a['trigger_condition'] = {'c': 'my_turn'}
            return a
        if cls == 'CollectEvidenceTriggeredAbility' and n in (1, 2):
            return out({'e': 'collect_evidence'}, args[0], n == 2 and flag(args[1]))
        if cls == 'ForageTriggeredAbility' and n == 1:
            return out({'e': 'forage'}, args[0])
        if cls == 'BecomesPlottedSourceTriggeredAbility' and n == 1:
            return out({'e': 'becomes_plotted'}, args[0])
        if cls == 'ExpendTriggeredAbility' and n == 2 and (m := re.fullmatch(r'ExpendTriggeredAbility\.Expend\.(FOUR|SIX|EIGHT)', args[1])):
            return out({'e': 'expend', 'n': {'FOUR': 4, 'SIX': 6, 'EIGHT': 8}[m.group(1)]}, args[0])
        # once for each batch: one sacrifice at a time in these decks
        if cls == 'SacrificeOneOrMorePermanentsTriggeredAbility' and n == 2:
            return out({'e': 'sacrificed_batch', 'filter': self.filter(args[1]), 'who': 'you'}, args[0])
        if cls == 'ValiantTriggeredAbility' and n == 1:
            return out({'e': 'valiant'}, args[0])
        if cls == 'BecomesTargetSourceTriggeredAbility' and n == 4 and args[2] in ('SetTargetPointer.PLAYER', 'SetTargetPointer.NONE'):
            # a `FilterStackObject`'s abilities count too (Tenured Concocter targeted by a fight ability)
            a = out({'e': 'becomes_target_of_spell', 'filter': self.filter(args[1])}, args[0], flag(args[3]),
                    args[2] == 'SetTargetPointer.PLAYER')
            if self.stack_filter_abilities(args[1]):
                a['on']['abilities'] = True
            return a
        if cls == 'BecomesTargetSourceFirstTimeTriggeredAbility' and n == 4 \
                and args[2] in ('SetTargetPointer.PLAYER', 'SetTargetPointer.NONE', 'SetTargetPointer.SPELL'):
            a = out({'e': 'becomes_target_of_spell', 'filter': self.filter(args[1]), 'first_time': True},
                    args[0], flag(args[3]), args[2] == 'SetTargetPointer.PLAYER')
            if args[2] == 'SetTargetPointer.SPELL':
                a['on']['at_spell'] = True
            if self.stack_filter_abilities(args[1]):
                a['on']['abilities'] = True
            return a
        # (effect[, filter]): any spell or ability, or the filter's, no pointer; (…, SPELL, optional): at that spell
        if cls == 'BecomesTargetSourceTriggeredAbility' and (n in (1, 2) or n == 4 and args[2] == 'SetTargetPointer.SPELL'):
            stack = args[1] if n > 1 else 'StaticFilters.FILTER_SPELL_OR_ABILITY_A'
            a = out({'e': 'becomes_target_of_spell', 'filter': self.filter(stack)}, args[0], n == 4 and flag(args[3]))
            if self.stack_filter_abilities(stack):
                a['on']['abilities'] = True
            if n == 4:
                if a['on'].get('abilities'):
                    raise Unsupported(cls + ' at an ability')
                a['on']['at_spell'] = True
            return a
        # "whenever a permanent of the filter becomes the target of a spell or ability (of the filter)": with a
        # pointer at that permanent (the default), the targeting object's controller, that spell, or none
        if cls == 'BecomesTargetAnyTriggeredAbility' and n in (2, 3, 5):
            stack = args[2] if n > 2 else 'StaticFilters.FILTER_SPELL_OR_ABILITY_A'
            at = {'SetTargetPointer.PERMANENT': 'permanent', 'SetTargetPointer.PLAYER': 'player',
                  'SetTargetPointer.SPELL': 'spell', 'SetTargetPointer.NONE': 'none'}.get(args[3] if n == 5 else 'SetTargetPointer.PERMANENT')
            if at is None:
                raise Unsupported(cls + ' pointer ' + args[3])
            on = {'e': 'becomes_target_any', 'target': self.filter(args[1]), 'filter': self.filter(stack), 'at': at}
            if self.stack_filter_abilities(stack):
                if at == 'spell':
                    raise Unsupported(cls + ' at an ability')
                on['abilities'] = True
            return out(on, args[0], n == 5 and flag(args[4]))
        # "when enchanted creature becomes the target of a spell or ability (of the filter)": once for the targeting
        # object, a pointer at its controller, that spell, or none
        if cls == 'BecomesTargetAttachedTriggeredAbility' and n in (1, 4):
            stack = args[1] if n == 4 else 'StaticFilters.FILTER_SPELL_OR_ABILITY_A'
            at = {'SetTargetPointer.PLAYER': 'player', 'SetTargetPointer.SPELL': 'spell',
                  'SetTargetPointer.NONE': 'none'}.get(args[2] if n == 4 else 'SetTargetPointer.NONE')
            if at is None:
                raise Unsupported(cls + ' pointer ' + args[2])
            on = {'e': 'becomes_target_any', 'target': [], 'filter': self.filter(stack), 'at': at, 'attached': True}
            if self.stack_filter_abilities(stack):
                if at == 'spell':
                    raise Unsupported(cls + ' at an ability')
                on['abilities'] = True
            return out(on, args[0], n == 4 and flag(args[3]))
        # a card's own `TARGETED` trigger class, as its handler's base: (effect, permanent filter, stack filter, the
        # stack object's controller, pointer, the players that count, once for the targeting object, abilities only)
        if cls == 'BecomesTargetPlayerOrPermanentTriggeredAbility' and n == 8:
            at = {'SetTargetPointer.PLAYER': 'player', 'SetTargetPointer.NONE': 'none'}.get(args[4])
            who = TARGET_CONTROLLERS.get(args[3])
            players = TARGET_CONTROLLERS.get(args[5])
            if at is None or who is None or players is None:
                raise Unsupported(cls + ' arguments')
            stack = self.filter(args[2]) + ([] if who == 'any' else [{'p': 'controller', 'who': who}])
            on = {'e': 'becomes_target_any', 'target': self.filter(args[1]), 'filter': stack, 'at': at,
                  'players': players, 'abilities': True}
            if flag(args[6]):
                on['once'] = True
            if flag(args[7]):
                on['no_spells'] = True
            return out(on, args[0])
        # "when this dies, put it on the bottom of its owner's library"
        if cls == 'DiesSourceTriggeredAbility' and n == 3 and args[2] == 'SetTargetPointer.CARD' \
                and (m := re.fullmatch(r'new PutOnLibraryTargetEffect\((true|false)\)', self.strip_setters(args[0]))):
            return {'class': 'TriggeredAbility', 'java': cls, 'on': {'e': 'dies'},
                    'effects': [{'class': 'PutOnLibrarySourceEffect', 'top': m.group(1) == 'true'}],
                    'optional': flag(args[1]), 'set_target_pointer': False}
        if cls == 'HeroicAbility' and n in (1, 2, 3):
            return out({'e': 'spell_cast_targeting_this'}, args[0], n == 2 and flag(args[1]))
        # (the third argument: the enrage ability word)
        if cls == 'DealtDamageToSourceTriggeredAbility' and (n == 2 or (n == 3 and args[2] in ('true', 'false'))):
            return out({'e': 'dealt_damage'}, args[0], flag(args[1]))
        # "whenever enchanted land (equipped creature) becomes tapped" (effect, description[, optional[, pointer]])
        if cls == 'BecomesTappedAttachedTriggeredAbility' and 2 <= n <= 4 and re.fullmatch(r'"[^"]*"', args[1]) \
                and (n < 4 or args[3] in ('SetTargetPointer.NONE', 'SetTargetPointer.PERMANENT')):
            return out({'e': 'becomes_tapped_attached'}, args[0], n >= 3 and flag(args[2]),
                       n == 4 and args[3] == 'SetTargetPointer.PERMANENT')
        # (`SetTargetPointer.PLAYER`, which Java's class refuses: only a trigger handler's base, for a class of its
        # own that points at the attached permanent's controller: Chronic Flooding)
        if cls == 'BecomesTappedAttachedTriggeredAbility' and n == 4 and re.fullmatch(r'"[^"]*"', args[1]) \
                and args[3] == 'SetTargetPointer.PLAYER':
            a = out({'e': 'becomes_tapped_attached'}, args[0], flag(args[2]), False)
            a['set_target_pointer_player'] = True
            return a
        # "whenever enchanted (equipped) creature is dealt damage", once for each of its batches
        # (the one-argument form: `Zone.BATTLEFIELD, effect, false, SetTargetPointer.NONE`, Sleep Magic)
        if cls == 'DealtDamageAttachedTriggeredAbility' and n == 1:
            return out({'e': 'dealt_damage_attached'}, args[0], False, False)
        if cls == 'DealtDamageAttachedTriggeredAbility' and n == 4 and args[0] == 'Zone.BATTLEFIELD' \
                and args[3] in ('SetTargetPointer.NONE', 'SetTargetPointer.PERMANENT', 'SetTargetPointer.PLAYER'):
            a = out({'e': 'dealt_damage_attached'}, args[1], flag(args[2]), args[3] == 'SetTargetPointer.PERMANENT')
            if args[3] == 'SetTargetPointer.PLAYER':
                a['set_target_pointer_player'] = True
            return a
        # whenever you draw your second card each turn
        if cls == 'DrawNthCardTriggeredAbility' and n == 1:
            return out({'e': 'draws_nth', 'n': 2}, args[0])
        if cls == 'DrawCardControllerTriggeredAbility' and n == 2:
            return out({'e': 'draws', 'who': 'you'}, args[0], flag(args[1]))
        if cls == 'DrawCardControllerTriggeredAbility' and n == 3 and args[0] == 'Zone.COMMAND':
            return out({'e': 'draws', 'who': 'you'}, args[1], flag(args[2]))
        # Ob Nixilis Reignited's emblem: "whenever a player draws a card" (`DREW_CARD` of any player, from the command
        # zone)
        if cls == 'ObNixilisEmblemTriggeredAbility' and n == 2 \
                and 'class ObNixilisEmblemTriggeredAbility' in (getattr(self, 'source', None) or ''):
            return out({'e': 'draws', 'who': 'any'}, args[0], flag(args[1]))
        if cls == 'DrawCardOpponentTriggeredAbility' and n == 3:
            return out({'e': 'draws', 'who': 'opponent'}, args[0], flag(args[1]), flag(args[2]))
        # "whenever a source deals damage to this": the source's controller the player pointer (`DAMAGED_PERMANENT`)
        if cls == 'SourceDealsDamageToThisTriggeredAbility' and n in (1, 2):
            a = out({'e': 'damaged_permanent', 'of': 'to_this'}, args[0], n == 2 and flag(args[1]))
            a['set_target_pointer_player'] = True
            return a
        # "whenever a source an opponent controls deals damage to you (or a permanent of the filter you control)": its
        # controller the player pointer
        if cls == 'SourceDealsDamageToYouTriggeredAbility' and n in (2, 3):
            on = {'e': 'damaged_permanent', 'of': 'to_you'}
            if n == 3 and args[1] != 'null':
                on = {'e': 'damaged_permanent', 'of': 'to_you_or_yours', 'filter': self.filter(args[1])}
            a = out(on, args[0], flag(args[n - 1]))
            a['set_target_pointer_player'] = True
            return a
        # "whenever this deals combat damage to a creature", each `DAMAGED_PERMANENT` event
        if cls == 'DealsCombatDamageToACreatureTriggeredAbility' and n in (2, 3):
            f = self.filter('StaticFilters.FILTER_PERMANENT_A_CREATURE')
            return out({'e': 'damaged_permanent', 'of': 'this_to', 'filter': f, 'combat': True}, args[0],
                       flag(args[1]), n == 3 and flag(args[2]))
        # "whenever this deals (combat) damage to a creature (of the filter)", each `DAMAGED_PERMANENT` event
        if cls == 'DealsDamageToACreatureTriggeredAbility' and n in (4, 5):
            f = self.filter(args[4]) if n == 5 else self.filter('StaticFilters.FILTER_PERMANENT_A_CREATURE')
            return out({'e': 'damaged_permanent', 'of': 'this_to', 'filter': f, 'combat': flag(args[1])}, args[0],
                       flag(args[2]), flag(args[3]))
        # Thassa's Emissary: "whenever this creature or enchanted creature deals combat damage to a player"
        if cls == 'ThassasEmissaryTriggeredAbility' and n == 2:
            return out({'e': 'attached_deals_damage_to_player', 'only_combat': True, 'who': 'any', 'or_this': True},
                       args[0], flag(args[1]))
        # Giant's Skewer: "whenever equipped creature deals combat damage to a creature" (in Java, to any permanent)
        if cls == 'GiantsSkewerTriggeredAbility' and n == 0:
            return out({'e': 'damaged_permanent', 'of': 'attached_to', 'combat': True},
                       'new CreateTokenEffect(new FoodToken())')
        # "whenever this deals (combat) damage", once for each batch of its damage (`DAMAGED_BATCH_BY_SOURCE`)
        if cls == 'DealsDamageSourceTriggeredAbility' and n in (1, 2):
            return out({'e': 'deals_damage'}, args[0], n == 2 and flag(args[1]))
        if cls == 'DealsCombatDamageTriggeredAbility' and n == 2:
            return out({'e': 'deals_damage', 'only_combat': True}, args[0], flag(args[1]))
        # "whenever a creature you control deals (combat) damage": the permanent or its controller is the pointer
        if cls == 'DealsDamageToAnyTriggeredAbility' and n == 6 and args[0] == 'Zone.BATTLEFIELD':
            pointer = args[3]
            if pointer not in ('SetTargetPointer.NONE', 'SetTargetPointer.PERMANENT', 'SetTargetPointer.PLAYER'):
                raise Unsupported(cls + ' ' + pointer)
            a = out({'e': 'deals_damage', 'filter': self.filter(args[2]), 'only_combat': flag(args[4])}, args[1],
                    flag(args[5]), pointer == 'SetTargetPointer.PERMANENT')
            if pointer == 'SetTargetPointer.PLAYER':
                a['set_target_pointer_player'] = True
            return a
        # "whenever this deals damage to a player" (not "or planeswalker")
        if cls == 'DealsDamageToAPlayerTriggeredAbility' and n in (2, 3, 4) and (n < 4 or args[3] == 'false'):
            return out({'e': 'deals_damage_to_opponent', 'any': True}, args[0], flag(args[1]), n >= 3 and flag(args[2]))
        # "whenever a source you control deals noncombat damage to an opponent" ([optional,] pointer at that player)
        if cls == 'SourceDealsNoncombatDamageToOpponentTriggeredAbility' and n in (1, 2, 3) \
                and (n == 1 or args[-1] in ('SetTargetPointer.NONE', 'SetTargetPointer.PLAYER')) \
                and (n < 3 or args[1] in ('true', 'false')):
            a = out({'e': 'source_deals_noncombat_damage_to_opponent'}, args[0], n == 3 and flag(args[1]))
            if n >= 2 and args[-1] == 'SetTargetPointer.PLAYER':
                a['set_target_pointer_player'] = True
            return a
        if cls == 'DealsDamageToOpponentTriggeredAbility' and 1 <= n <= 4:
            return out({'e': 'deals_damage_to_opponent', 'only_combat': n >= 3 and flag(args[2])}, args[0],
                       n >= 2 and flag(args[1]), n == 4 and flag(args[3]))
        if cls == 'LeavesBattlefieldTriggeredAbility' and n in (1, 2):
            return out({'e': 'leaves_battlefield'}, args[0], n == 2 and flag(args[1]))
        if cls == 'SpellCastAllTriggeredAbility':
            # an emblem's (Kaito, Cunning Infiltrator's), in the command zone: the same
            if n == 5 and args[0] in ('Zone.COMMAND', 'Zone.BATTLEFIELD'):
                return self.ability('new SpellCastAllTriggeredAbility(' + ','.join(args[1:]) + ')')
            if n == 2:
                return out({'e': 'spell_cast', 'filter': [], 'who': 'any'}, args[0], flag(args[1]))
            if n == 3 or (n == 4 and args[3] == 'SetTargetPointer.NONE'):
                return out({'e': 'spell_cast', 'filter': self.filter(args[1]), 'who': 'any'}, args[0], flag(args[2]))
            if n == 4 and args[3] == 'SetTargetPointer.SPELL':
                return out({'e': 'spell_cast', 'filter': self.filter(args[1]), 'who': 'any'}, args[0], flag(args[2]), True)
            if n == 4 and args[3] == 'SetTargetPointer.PLAYER':
                a = out({'e': 'spell_cast', 'filter': self.filter(args[1]), 'who': 'any'}, args[0], flag(args[2]))
                a['set_target_pointer_player'] = True
                return a
            raise Unsupported(cls + ' overload')
        # whenever `who` loses life; "that much" is the trigger's X
        if cls == 'LoseLifeTriggeredAbility' and n == 1:
            return out({'e': 'loses_life', 'who': 'you'}, args[0], False, False)
        if cls == 'LoseLifeTriggeredAbility' and n == 4:
            return out({'e': 'loses_life', 'who': self.value('target_controller', args[1])}, args[0], flag(args[2]),
                       flag(args[3]))
        # "whenever a player attacks with N or more creatures" (`DECLARED_ATTACKERS`)
        if cls == 'AureliaTheLawAboveTriggeredAbility' and n == 2 and re.fullmatch(r'\d+', args[1]):
            return out({'e': 'attacks_with', 'min': int(args[1]), 'filter': [CREATURE], 'who': 'any'}, args[0])
        # Duelist's Heritage: "whenever one or more creatures attack, you may …" (`DECLARED_ATTACKERS`, any player's
        # attack; the Java AI's custom outcome only steers its own choice)
        if cls == 'DuelistsHeritageTriggeredAbility' and n == 2 and args[0] == 'Zone.BATTLEFIELD':
            return out({'e': 'attacks_with', 'min': 1, 'filter': [CREATURE], 'who': 'any'}, args[1], True)
        # "whenever an opponent attacks with creatures, if two or more of those creatures are attacking you and/or
        # planeswalkers you control, draw a card" (in a duel, every attacker is)
        if cls == 'MangaraTheDiplomatTriggeredAbility' and n == 0:
            return out({'e': 'attacks_with', 'min': 2, 'filter': [CREATURE], 'who': 'opponent'},
                       'new DrawCardSourceControllerEffect(1)')
        # "whenever a player discards one or more cards" (`DISCARDED_CARDS`, any player)
        if cls == 'TinybonesPocketNuisanceTriggeredAbility' and n == 1:
            return out({'e': 'discards_one_or_more', 'filter': [], 'any_player': True}, args[0])
        # (effect): whenever you lose life (Vilis)
        if cls == 'LoseLifeTriggeredAbility' and n == 1:
            return out({'e': 'loses_life', 'who': 'you'}, args[0])
        # whenever a permanent of the filter enters under an opponent's control
        # (Zone.BATTLEFIELD, effect, filter, optional, SetTargetPointer): the pointer is the entering permanent or its
        # controller (Sire of Stagnation's "that player")
        if cls == 'EntersBattlefieldOpponentTriggeredAbility' and n == 5 and args[0] == 'Zone.BATTLEFIELD' \
                and args[4] in ('SetTargetPointer.PERMANENT', 'SetTargetPointer.PLAYER', 'SetTargetPointer.NONE') \
                and args[3] in ('true', 'false'):
            return triggered({'class': 'EntersBattlefieldAllTriggeredAbility',
                              'java': 'EntersBattlefieldOpponentTriggeredAbility',
                              'effects': [self.effect(args[1])],
                              'filter': self.filter(args[2]) + [{'p': 'controller', 'who': 'opponent'}],
                              'optional': args[3] == 'true',
                              'set_target_pointer': args[4] == 'SetTargetPointer.PERMANENT',
                              'set_target_pointer_player': args[4] == 'SetTargetPointer.PLAYER'})
        if cls == 'EntersBattlefieldOpponentTriggeredAbility' and n == 3:
            return out({'e': 'enters_all', 'filter': self.filter(args[1]) + [{'p': 'controller', 'who': 'opponent'}]},
                       args[0], flag(args[2]))
        if cls == 'EntersBattlefieldThisOrAnotherTriggeredAbility' and n == 4:
            filt = self.filter(args[1]) + ([YOU] if flag(args[3]) else [])
            return out({'e': 'enters_all', 'filter': filt, 'include_self': True}, args[0], flag(args[2]))
        # (effect, filter, optional, SetTargetPointer, onlyControlled): the pointer at the permanent that entered
        # ("that creature explores": Ambuscade Shaman) or at its controller
        if cls == 'EntersBattlefieldThisOrAnotherTriggeredAbility' and n == 5 \
                and args[3] in ('SetTargetPointer.NONE', 'SetTargetPointer.PERMANENT', 'SetTargetPointer.PLAYER'):
            filt = self.filter(args[1]) + ([YOU] if flag(args[4]) else [])
            a = out({'e': 'enters_all', 'filter': filt, 'include_self': True}, args[0], flag(args[2]),
                    args[3] == 'SetTargetPointer.PERMANENT')
            if args[3] == 'SetTargetPointer.PLAYER':
                a['set_target_pointer_player'] = True
            return a
        return self.wave2_triggers(cls, args, flag, out)

    def wave2_triggers(self, cls, args, flag, out):
        """More trigger classes (wave 2), read by shape; None if `cls` isn't one of them"""
        n = len(args)
        # an emblem's (Vraska, Golgari Queen's): the same from the command zone
        if cls == 'DealsDamageToAPlayerAllTriggeredAbility' and n == 7 and args[0] == 'Zone.COMMAND':
            return self.ability('new ' + cls + '(' + ','.join(args[1:]) + ')')
        # "whenever a creature you control deals combat damage to a player": the permanent (PERMANENT), its
        # controller (PLAYER) or, with affectsDefendingPlayer, the damaged player is the pointer; X is the damage
        if cls == 'DealsDamageToAPlayerAllTriggeredAbility' and n in (5, 6, 7) and not args[0].startswith('Zone.') \
                and args[4] == 'true':
            pointer = args[3]
            damaged = n >= 6 and args[5] == 'true'
            who = 'opponent' if n == 7 and args[6] == 'TargetController.OPPONENT' else ''
            if n == 7 and args[6] not in ('TargetController.OPPONENT', 'TargetController.ANY'):
                raise Unsupported(cls + ' ' + args[6])
            if pointer not in ('SetTargetPointer.NONE', 'SetTargetPointer.PERMANENT', 'SetTargetPointer.PLAYER'):
                raise Unsupported(cls + ' ' + pointer)
            on = {'e': 'combat_damage_to_player_all', 'filter': self.filter(args[1])}
            if who:
                on['who'] = who
            if damaged:
                on['damaged'] = True
            a = out(on, args[0], flag(args[2]), pointer == 'SetTargetPointer.PERMANENT' and not damaged)
            if damaged or pointer == 'SetTargetPointer.PLAYER':
                a['set_target_pointer_player'] = True
            return a
        # "whenever a creature deals combat damage to you": at that creature (`SetTargetPointer.PERMANENT`)
        if cls == 'DealsDamageToYouAllTriggeredAbility' and n == 3 and args[2] == 'true':
            on = {'e': 'combat_damage_to_player_all', 'filter': self.filter(args[0]), 'who': 'you'}
            return out(on, args[1], False, True)
        if cls == 'DealsDamageToACreatureAllTriggeredAbility' and n == 5 \
                and args[3] in ('SetTargetPointer.NONE', 'SetTargetPointer.PERMANENT',
                                'SetTargetPointer.PERMANENT_TARGET', 'SetTargetPointer.PLAYER') \
                and args[4] in ('true', 'false'):
            on = {'e': 'damaged_permanent', 'of': 'source_to', 'source_filter': self.filter(args[2]),
                  'filter': [dict(CREATURE)]}
            if args[4] == 'true':
                on['combat'] = True
            if args[3] == 'SetTargetPointer.PERMANENT':
                on['target_source'] = True
            a = out(on, args[0], flag(args[1]), args[3] == 'SetTargetPointer.PERMANENT_TARGET')
            if args[3] == 'SetTargetPointer.PLAYER':
                a['set_target_pointer_player'] = True
            return a
        if cls == 'CombatDamageDealtToYouTriggeredAbility' and n in (1, 2, 4):
            eff, opt, ptr = args[0], False, 'SetTargetPointer.NONE'
            if n == 2:
                ptr = args[1]
            elif n == 4:
                if args[0] != 'Zone.BATTLEFIELD':
                    raise Unsupported(cls + ' ' + args[0])
                eff, ptr, opt = args[1], args[2], flag(args[3])
            if ptr not in ('SetTargetPointer.NONE', 'SetTargetPointer.PERMANENT', 'SetTargetPointer.PLAYER'):
                raise Unsupported(cls + ' ' + ptr)
            a = out({'e': 'you_dealt_combat_damage'}, eff, opt, ptr == 'SetTargetPointer.PERMANENT')
            if ptr == 'SetTargetPointer.PLAYER':
                a['set_target_pointer_player'] = True
            return a
        if cls == 'OneOrMoreMilledTriggeredAbility' and n in (2, 3):
            opt = n == 3 and flag(args[2])
            return out({'e': 'one_or_more_milled', 'filter': self.filter(args[0])}, args[1], opt)
        if cls == 'CreatureConnivesTriggeredAbility' and n in (1, 2):
            return out({'e': 'creature_connives'}, args[0], False, n == 2 and args[1] == 'SetTargetPointer.PERMANENT')
        if cls == 'DealtDamageAttachedAndDiedTriggeredAbility' and n == 5 \
                and args[3] in ('SetTargetPointer.NONE', 'SetTargetPointer.CARD', 'SetTargetPointer.PERMANENT'):
            on = {'e': 'dealt_damage_attached_and_died', 'filter': self.filter(args[2])}
            if args[3] == 'SetTargetPointer.PERMANENT':
                on['target_creature'] = True
            return out(on, args[0], flag(args[1]), args[3] == 'SetTargetPointer.CARD')
        if cls == 'AttachedToCreatureSourceTriggeredAbility' and n == 2:
            return out({'e': 'attached', 'who': '', 'source_only': True}, args[0], flag(args[1]))
        if cls == 'TurnedFaceUpAllTriggeredAbility' and len(args) == 5 and args[0].strip() == 'Zone.GRAVEYARD' \
                and args[4].strip() in ('true', 'false'):
            a = triggered({'class': cls, 'java': cls, 'effects': [self.effect(args[1])], 'filter': self.filter(args[2]),
                           'set_target_pointer': args[3].strip() == 'SetTargetPointer.PERMANENT',
                           'optional': args[4].strip() == 'true'})
            a['on']['graveyard'] = True
            return a
        if cls == 'BecomesTargetControllerTriggeredAbility' and len(args) in (2, 3, 5):
            if len(args) == 5:
                filt = self.filter(args[2]) if args[2].strip() != 'null' else []
                at = 'spell' if args[3].strip() == 'SetTargetPointer.SPELL' else 'none'
                opt = args[4].strip() == 'true'
                return triggered({'class': 'TriggeredAbility', 'java': cls,
                                  'on': {'e': 'becomes_target_any', 'target': [], 'filter': filt,
                                         'players': 'you', 'player_only': True, 'abilities': True, 'at': at},
                                  'effects': [self.effect(args[0])],
                                  'optional': opt,
                                  'set_target_pointer': at == 'spell'})
            return triggered({'class': 'TriggeredAbility', 'java': cls,
                              'on': {'e': 'becomes_target_any', 'target': [], 'filter': [],
                                     'players': 'you', 'player_only': True, 'abilities': True, 'at': 'spell'},
                              'effects': [self.effect(args[0])],
                              'optional': len(args) == 3 and args[2].strip() == 'true',
                              'set_target_pointer': True})
        # "whenever a land card is put into your graveyard from anywhere"
        if cls == 'PutCardIntoGraveFromAnywhereAllTriggeredAbility' and n in (3, 4, 5) \
                and (n < 5 or args[4] in ('SetTargetPointer.NONE', 'SetTargetPointer.CARD')) and args[n - 1 if n < 5 else 3] in TARGET_CONTROLLERS:
            tc = args[n - 1 if n < 5 else 3]
            return out({'e': 'put_into_graveyard_all', 'filter': self.filter(args[2]) if n >= 4 else [],
                        'who': TARGET_CONTROLLERS[tc]}, args[0], flag(args[1]),
                       n == 5 and args[4] == 'SetTargetPointer.CARD')
        # "whenever you discard one or more cards": once per discard, X the cards of the filter
        if cls == 'DiscardOneOrMoreCardsTriggeredAbility' and n in (1, 2, 4):
            if n == 4 and args[0] != 'Zone.BATTLEFIELD':
                raise Unsupported(cls + ' ' + args[0])
            filt = self.filter(args[3]) if n == 4 else []
            return out({'e': 'discards_one_or_more', 'filter': filt}, args[1] if n == 4 else args[0],
                       n > 1 and flag(args[2] if n == 4 else args[1]))
        if cls == 'FirstSpellOpponentsTurnTriggeredAbility' and n == 2:
            return out({'e': 'first_spell_opponents_turn'}, args[0], flag(args[1]))
        # "when this dies, return it …": its target is the card in the graveyard
        if cls == 'DiesSourceTriggeredAbility' and n == 3 and args[2] in ('SetTargetPointer.CARD', 'SetTargetPointer.NONE'):
            return out({'e': 'dies'}, args[0], flag(args[1]), args[2] == 'SetTargetPointer.CARD')
        # constellation: "whenever this or another enchantment you control enters" (`thisOr` false: "an enchantment")
        if cls == 'ConstellationAbility' and 1 <= n <= 3:
            return out({'e': 'enters_all', 'filter': [type_pred('ENCHANTMENT'), YOU], 'include_self': n < 3 or flag(args[2])},
                       args[0], n >= 2 and flag(args[1]))
        # alliance: "whenever another creature you control enters"
        if cls == 'AllianceAbility' and n == 1:
            return out({'e': 'enters_all', 'filter': self.filter('StaticFilters.FILTER_CONTROLLED_ANOTHER_CREATURE') + [YOU]},
                       args[0])
        # rally: "whenever this or another Ally you control enters"
        if cls == 'AllyEntersBattlefieldTriggeredAbility' and n == 2:
            return out({'e': 'enters_all', 'filter': [{'p': 'subtype', 's': 'Ally'}, YOU], 'include_self': True},
                       args[0], flag(args[1]))
        # "whenever you draw your first or second card each turn" (`DrawNthOrNthCardTriggeredAbility(effect[,
        # optional])`): either draw, one trigger (Lady Octopus)
        if cls == 'DrawNthOrNthCardTriggeredAbility' and n in (1, 2):
            return out({'e': 'or', 'ts': [{'e': 'draws_nth', 'n': 1}, {'e': 'draws_nth', 'n': 2}]}, args[0],
                       n == 2 and flag(args[1]))
        # whenever you draw your `n`th card each turn
        if cls == 'DrawNthCardTriggeredAbility' and n == 3 and re.fullmatch(r'\d+', args[2]):
            return out({'e': 'draws_nth', 'n': int(args[2])}, args[0], flag(args[1]))
        # (zone, effect, optional, controller, n): from its owner's graveyard (Wolfbat)
        if cls == 'DrawNthCardTriggeredAbility' and n == 5 and args[0] in ('Zone.BATTLEFIELD', 'Zone.GRAVEYARD'):
            a = self.ability('new DrawNthCardTriggeredAbility(' + ','.join(args[1:]) + ')')
            if args[0] == 'Zone.GRAVEYARD':
                a['on']['graveyard'] = True
            return a
        # an opponent (any player, or active player) draws their `n`th card each turn
        if cls == 'DrawNthCardTriggeredAbility' and n in (4, 5) and re.fullmatch(r'\d+', args[3]) \
                and (n == 4 or args[4] in ('true', 'false')) \
                and args[2] in ('TargetController.YOU', 'TargetController.OPPONENT', 'TargetController.ANY', 'TargetController.ACTIVE'):
            who = {'TargetController.YOU': None, 'TargetController.OPPONENT': 'opponent',
                   'TargetController.ANY': 'any', 'TargetController.ACTIVE': 'active'}[args[2]]
            return out(dict({'e': 'draws_nth', 'n': int(args[3])}, **({'who': who} if who else {})),
                       args[0], flag(args[1]), n == 5 and flag(args[4]))
        if cls == 'CastSecondSpellTriggeredAbility' and n == 1:
            return out({'e': 'cast_second_spell', 'who': 'you'}, args[0])
        # whenever an opponent casts a spell of the filter; with a target pointer at that player or that spell
        if cls == 'SpellCastOpponentTriggeredAbility':
            pointer = 'SetTargetPointer.NONE'
            if n >= 4 and args[0] == 'Zone.BATTLEFIELD':
                args = args[1:]
                if len(args) == 4 and args[3].startswith('SetTargetPointer.'):
                    pointer = args.pop()
                n = len(args)
            if n == 2 and args[1] in ('true', 'false'):
                args = [args[0], 'StaticFilters.FILTER_SPELL_A', args[1]]
            if len(args) != 3 or pointer not in ('SetTargetPointer.NONE', 'SetTargetPointer.PLAYER', 'SetTargetPointer.SPELL'):
                raise Unsupported(cls + ' overload')
            a = out({'e': 'spell_cast', 'filter': self.filter(args[1]), 'who': 'opponent'}, args[0], flag(args[2]),
                    pointer == 'SetTargetPointer.SPELL')
            if pointer == 'SetTargetPointer.PLAYER':
                a['set_target_pointer_player'] = True
            return a
        # whenever a permanent of the filter is put into a graveyard from the battlefield (any graveyard)
        if cls == 'PutIntoGraveFromBattlefieldAllTriggeredAbility' and n in (4, 5) and args[3] == 'false' \
                and (n == 4 or args[4] == 'false'):
            return out({'e': 'dies_all', 'filter': self.filter(args[2]), 'include_self': True}, args[0], flag(args[1]))
        # `ZoneChangeAllTriggeredAbility(BATTLEFIELD, BATTLEFIELD, GRAVEYARD, effect, filter, text, optional)`: the
        # same as a permanent of the filter put into a graveyard from the battlefield (Kothophed's)
        if cls == 'ZoneChangeAllTriggeredAbility' and n == 7 \
                and args[:3] == ['Zone.BATTLEFIELD', 'Zone.BATTLEFIELD', 'Zone.GRAVEYARD']:
            return out({'e': 'dies_all', 'filter': self.filter(args[4]), 'include_self': True}, args[3], flag(args[6]))
        # whenever a creature of the filter attacks (any controller's); "you or a planeswalker you control": in a
        # duel, an opponent's creature; with a target pointer at it, at the defending player or at its controller
        if cls == 'AttacksAllTriggeredAbility' and n in (2, 3, 5, 6):
            filt, pointer, you, controller = [CREATURE], 'SetTargetPointer.NONE', False, False
            if n == 3:
                you = flag(args[2])
            elif n >= 5:
                filt, pointer, you = self.filter(args[2]), args[3], flag(args[4])
                controller = n == 6 and flag(args[5])
            if pointer not in ('SetTargetPointer.NONE', 'SetTargetPointer.PERMANENT', 'SetTargetPointer.PLAYER'):
                raise Unsupported(cls + ' ' + pointer)
            on = {'e': 'attacks_all', 'filter': filt + ([OPPONENT] if you else [])}
            if controller and pointer == 'SetTargetPointer.PLAYER':
                on['attacker_controller'] = True
            a = out(on, args[0], flag(args[1]), pointer == 'SetTargetPointer.PERMANENT')
            if pointer == 'SetTargetPointer.PLAYER':
                a['set_target_pointer_player'] = True
            return a
        # "whenever this attacks, … defending player …"
        if cls == 'AttacksTriggeredAbility' and n == 4 and args[3] == 'SetTargetPointer.PLAYER' \
                and (args[2] == 'null' or re.fullmatch(r'"[^"]*"', args[2])):
            a = out({'e': 'attacks'}, args[0], flag(args[1]))
            a['set_target_pointer_player'] = True
            return a
        # whenever a creature of the filter attacks alone; with a target pointer at it
        if cls == 'AttacksAloneControlledTriggeredAbility' and 1 <= n <= 4:
            filt, pointer, optional = [CREATURE, YOU], False, False
            if n == 2:
                optional = flag(args[1])
            elif n == 3:
                pointer, optional = flag(args[1]), flag(args[2])
            elif n == 4:
                filt, pointer, optional = self.filter(args[1]), flag(args[2]), flag(args[3])
            return out({'e': 'attacks_alone_all', 'filter': filt}, args[0], optional, pointer)
        # whenever a creature you control attacks a player alone; always with a target pointer at it
        if cls == 'AttacksPlayerAloneControlledTriggeredAbility' and n == 1:
            return out({'e': 'attacks_alone_all', 'filter': [CREATURE, YOU], 'player': True}, args[0], False, True)
        # whenever the equipped (enchanted) creature attacks; with a target pointer at it or the defending player
        if cls == 'AttacksAttachedTriggeredAbility' and 1 <= n <= 4:
            if n >= 3 and args[1] not in ('AttachmentType.EQUIPMENT', 'AttachmentType.AURA'):
                raise Unsupported(cls + ' ' + args[1])
            optional = (n == 2 and flag(args[1])) or (n >= 3 and flag(args[2]))
            pointer = args[3] if n == 4 else 'SetTargetPointer.NONE'
            if pointer not in ('SetTargetPointer.NONE', 'SetTargetPointer.PERMANENT', 'SetTargetPointer.PLAYER'):
                raise Unsupported(cls + ' ' + pointer)
            a = out({'e': 'attacks_attached'}, args[0], optional, pointer == 'SetTargetPointer.PERMANENT')
            if pointer == 'SetTargetPointer.PLAYER':
                a['set_target_pointer_player'] = True
            return a
        # "whenever equipped (enchanted) creature deals (combat) damage to a player"
        if cls == 'DealsDamageToAPlayerAttachedTriggeredAbility' and 3 <= n <= 6 and re.fullmatch(r'"[^"]*"', args[1]):
            who = {'TargetController.ANY': 'any', 'TargetController.OPPONENT': 'opponent',
                   'TargetController.YOU': 'you'}.get(args[5] if n == 6 else 'TargetController.ANY')
            if who is None:
                raise Unsupported(cls + ' ' + args[5])
            return out({'e': 'attached_deals_damage_to_player', 'only_combat': n < 5 or flag(args[4]), 'who': who},
                       args[0], flag(args[2]), n >= 4 and flag(args[3]))
        # "whenever an opponent is dealt noncombat damage" (Massacre Girl, Most Wanted): once for each player's batch
        if cls == 'OpponentDealtNoncombatDamageTriggeredAbility' and (n == 1 or (n == 3 and args[0] == 'Zone.BATTLEFIELD')):
            return out({'e': 'opponent_dealt_noncombat_damage_batch'}, args[-2] if n == 3 else args[0],
                       n == 3 and flag(args[2]))
        # "whenever one or more <filter> you control deal (combat) damage to a player" (effect, filter, onlyCombat,
        # onlyControlled): the engine's batch counts only the permanents you control
        if cls == 'OneOrMoreDamagePlayerTriggeredAbility' and n == 4 and args[3] == 'true':
            return out({'e': 'damage_player_batch', 'filter': self.filter(args[1]), 'only_combat': flag(args[2])},
                       args[0], False)
        # "whenever one or more creatures you control deal combat damage to a player"
        if cls == 'OneOrMoreCombatDamagePlayerTriggeredAbility' and 1 <= n <= 5:
            filt, pointer, optional = self.filter('StaticFilters.FILTER_PERMANENT_CREATURES'), 'SetTargetPointer.NONE', False
            if n == 2 and args[1].startswith('SetTargetPointer.'):
                pointer = args[1]
            elif n == 2:
                filt = self.filter(args[1])
            elif n == 4:
                pointer, filt, optional = args[1], self.filter(args[2]), flag(args[3])
            # (an emblem's, `Zone.COMMAND`: Lolth's, as the battlefield's)
            elif n == 5 and args[0] in ('Zone.BATTLEFIELD', 'Zone.GRAVEYARD', 'Zone.COMMAND'):
                graveyard = args[0] == 'Zone.GRAVEYARD'
                args = args[1:]
                filt, pointer, optional = self.filter(args[1]), args[2], flag(args[3])
            elif n != 1:
                raise Unsupported(cls + ' overload')
            if pointer not in ('SetTargetPointer.NONE', 'SetTargetPointer.PLAYER'):
                raise Unsupported(cls + ' ' + pointer)
            a = out({'e': 'damage_player_batch', 'filter': filt, 'only_combat': True}, args[0], optional)
            if n == 5 and graveyard:
                a['on']['graveyard'] = True
            if pointer == 'SetTargetPointer.PLAYER':
                a['set_target_pointer_player'] = True
            return a
        # "whenever … or …": one trigger on any of its abilities' events (once for an event that several match)
        if cls == 'OrTriggeredAbility' and n >= 3 and args[0] in ('Zone.BATTLEFIELD', 'Zone.ALL'):
            effect, optional, subs = args[1], False, args[2:]
            if subs[0] in ('true', 'false') and len(subs) >= 3 and (subs[1] == 'null' or subs[1].startswith('"')):
                optional, subs = flag(subs[0]), subs[2:]
            ons = []
            stps = []
            for sub in subs:
                m = re.fullmatch(r'new (\w+)\((Zone\.\w+,)?(?:\(Effect\) ?)?null(\)|,.*\))', canonical(sub), re.S)
                if not m:
                    raise Unsupported(cls + ' part ' + sub[:60])
                # (a part's own "optional" doesn't count: the whole ability's does)
                a = self.ability('new ' + m.group(1) + '(' + (m.group(2) or '') + effect + m.group(3))
                on = a.get('on')
                if a.get('class') != 'TriggeredAbility' or a.get('targets') \
                        or a.get('condition') or a.get('trigger_condition') \
                        or a.get('set_target_pointer_player') or a.get('limit_per_turn') \
                        or on.get('e') not in OR_PARTS or on.get('batch') or on.get('graveyard'):
                    raise Unsupported(cls + ' part ' + m.group(1))
                ons.append(on)
                stps.append(bool(a.get('set_target_pointer')))
            if len(set(stps)) != 1:
                raise Unsupported(cls + ' mixed target pointer')
            return out({'e': 'or', 'ts': ons}, effect, optional, stps[0])
        # "whenever you gain or lose life during your turn" (`GAINED_LIFE` or `LOST_LIFE_BATCH_FOR_ONE_PLAYER`, while
        # you're the active player as it triggers)
        if cls == 'GainLoseLifeYourTurnTriggeredAbility' and n == 1:
            a = out({'e': 'or', 'ts': [{'e': 'you_gain_life'}, {'e': 'loses_life', 'who': 'you'}]}, args[0])
            a['trigger_condition'] = {'c': 'my_turn'}
            return a
        # discarding, cycling, cards leaving your graveyard
        if cls == 'CycleOrDiscardControllerTriggeredAbility' and n in (1, 2):
            return out({'e': 'discards', 'who': 'you'}, args[0], n == 2 and flag(args[1]))
        if cls == 'DiscardCardControllerTriggeredAbility' and n in (2, 3):
            return out({'e': 'discards', 'who': 'you', 'filter': self.filter(args[2]) if n == 3 else []}, args[0],
                       flag(args[1]))
        # "whenever a player discards a card" (`DISCARDED_CARD` of any player: Hostile Investigator)
        if cls == 'DiscardCardPlayerTriggeredAbility' and n == 2:
            return out({'e': 'discards', 'who': 'any'}, args[0], flag(args[1]))
        if cls == 'DiscardsACardOpponentTriggeredAbility' and n in (2, 3) \
                and (n == 2 or args[2] in ('SetTargetPointer.NONE', 'SetTargetPointer.PLAYER')):
            a = out({'e': 'discards', 'who': 'opponent'}, args[0], flag(args[1]))
            if n == 3 and args[2] == 'SetTargetPointer.PLAYER':
                a['set_target_pointer_player'] = True
            return a
        if cls == 'CycleControllerTriggeredAbility' and n in (1, 2, 3):
            return out({'e': 'you_cycle'}, args[0], n >= 2 and flag(args[1]))
        if cls == 'CardsLeaveGraveyardTriggeredAbility' and n in (1, 2, 3):
            a = out({'e': 'cards_leave_graveyard', 'filter': self.filter(args[1]) if n >= 2 else []}, args[0])
            if n == 3 and flag(args[2]):
                a['trigger_condition'] = {'c': 'my_turn'}
            return a
        # combat: blocking and becoming blocked
        if cls == 'AttacksOrBlocksTriggeredAbility' and n == 2:
            return out({'e': 'attacks_or_blocks'}, args[0], flag(args[1]))
        # "whenever enchanted creature attacks or blocks" (Sinister Possession)
        if cls == 'AttacksOrBlocksAttachedTriggeredAbility' and n == 2 \
                and args[1].strip() in ('AttachmentType.AURA', 'AttachmentType.EQUIPMENT'):
            return out({'e': 'attacks_or_blocks_attached'}, args[0])
        if cls == 'BlocksSourceTriggeredAbility' and n in (1, 2):
            return out({'e': 'blocks'}, args[0], n == 2 and flag(args[1]))
        # "whenever this blocks or becomes blocked" (Jukai Trainee)
        if cls == 'BlocksOrBlockedSourceTriggeredAbility' and n in (1, 2):
            return out({'e': 'blocks_or_becomes_blocked'}, args[0], n == 2 and flag(args[1]))
        if cls == 'BlocksAllTriggeredAbility' and 1 <= n <= 4:
            pointer = args[3] if n == 4 else 'SetTargetPointer.NONE'
            if pointer not in ('SetTargetPointer.NONE', 'SetTargetPointer.PERMANENT', 'SetTargetPointer.PLAYER'):
                raise Unsupported(cls + ' ' + pointer)
            a = out({'e': 'blocks_all', 'filter': self.filter(args[2]) if n >= 3 else [CREATURE]}, args[0],
                    n >= 2 and flag(args[1]), pointer == 'SetTargetPointer.PERMANENT')
            if pointer == 'SetTargetPointer.PLAYER':
                a['set_target_pointer_player'] = True
            return a
        if cls == 'BecomesBlockedSourceTriggeredAbility' and n in (2, 3):
            a = out({'e': 'becomes_blocked'}, args[0], flag(args[1]))
            if n == 3 and flag(args[2]):
                a['set_target_pointer_player'] = True
            return a
        if cls == 'AttacksAndIsNotBlockedTriggeredAbility' and n in (1, 2, 3) \
                and (n < 3 or args[2].strip() in ('SetTargetPointer.NONE', 'SetTargetPointer.PLAYER')):
            a = out({'e': 'attacks_unblocked'}, args[0], n >= 2 and flag(args[1]))
            if n == 3 and args[2].strip() == 'SetTargetPointer.PLAYER':
                a['set_target_pointer_player'] = True
            return a
        if cls == 'BecomesBlockedAllTriggeredAbility' and n in (2, 4):
            return out({'e': 'becomes_blocked_all', 'filter': self.filter(args[2]) if n == 4 else [CREATURE]}, args[0],
                       flag(args[1]), n == 4 and flag(args[3]))
        if cls == 'BecomesBlockedAttachedTriggeredAbility' and n in (2, 3):
            a = out({'e': 'becomes_blocked_attached'}, args[0], flag(args[1]),
                    n == 3 and args[2].strip() == 'SetTargetPointer.PERMANENT')
            if n == 3 and args[2].strip() == 'SetTargetPointer.PLAYER':
                a['set_target_pointer_player'] = True
            return a
        if cls == 'EntersBattlefieldOrAttacksAllTriggeredAbility' and n in (2, 3, 4):
            if args[0].strip() == 'Zone.BATTLEFIELD' and n == 4:
                eff, flt, opt = args[1], self.filter(args[2]), flag(args[3])
            elif args[0].strip() != 'Zone.BATTLEFIELD' and not args[0].strip().startswith('Zone.'):
                eff, flt, opt = args[0], self.filter(args[1]), False
            else:
                raise Unsupported('ability ' + cls)
            return out({'e': 'or', 'ts': [
                {'e': 'enters_all', 'filter': flt},
                {'e': 'attacks_all', 'filter': flt},
            ]}, eff, opt)
        if cls == 'BlocksCreatureTriggeredAbility' and n in (1, 2, 3):
            filt = self.filter(args[1]) if n == 3 else [CREATURE]
            return out({'e': 'blocker_declared', 'filter': filt, 'blocks': True}, args[0], n >= 2 and flag(args[-1]))
        if cls == 'BecomesBlockedByCreatureTriggeredAbility' and n in (2, 3):
            filt = self.filter(args[1]) if n == 3 else [CREATURE]
            return out({'e': 'blocker_declared', 'filter': filt, 'blocked': True}, args[0], flag(args[-1]))
        if cls == 'BlocksOrBlockedByCreatureSourceTriggeredAbility' and n in (1, 2, 3):
            filt, optional = [CREATURE], False
            if n == 2 and args[1] in ('true', 'false'):
                optional = flag(args[1])
            elif n >= 2:
                filt, optional = self.filter(args[1]), n == 3 and flag(args[2])
            return out({'e': 'blocker_declared', 'filter': filt, 'blocks': True, 'blocked': True}, args[0], optional)
        # Mage Hunter's own class: "whenever an opponent casts or copies an instant or sorcery spell, they lose 1 life"
        # (`COPIED_STACKOBJECT` or `SPELL_CAST`, a `FixedTarget` at the spell's controller)
        if cls == 'MageHunterTriggeredAbility' and n == 0 \
                and 'class MageHunterTriggeredAbility extends TriggeredAbilityImpl' in (getattr(self, 'source', '') or ''):
            a = out({'e': 'spell_cast_or_copied', 'filter': [{'p': 'or', 'xs': [type_pred('INSTANT'), type_pred('SORCERY')]}],
                     'who': 'opponent'}, 'new LoseLifeTargetEffect(1)')
            a['set_target_pointer_player'] = True
            return a
        # whenever you cast or copy an instant or sorcery spell
        if cls == 'MagecraftAbility' and n in (1, 2):
            return out({'e': 'spell_cast_or_copied', 'filter': [{'p': 'or', 'xs': [type_pred('INSTANT'), type_pred('SORCERY')]}],
                        'who': 'you'}, args[0], n == 2 and flag(args[1]))
        # "when the enchanted (equipped) creature dies": its controller (`ATTACHED_TO_CONTROLLER`) or the card
        # (`CARD`) as the target
        if cls == 'DiesAttachedTriggeredAbility' and 2 <= n <= 5 and re.fullmatch(r'"[^"]*"', args[1]):
            pointer = args[4] if n == 5 else 'SetTargetPointer.NONE'
            if pointer not in ('SetTargetPointer.NONE', 'SetTargetPointer.CARD', 'SetTargetPointer.ATTACHED_TO_CONTROLLER'):
                raise Unsupported(cls + ' ' + pointer)
            # "return that card to its owner's hand" (`getValue("attachedTo")`'s card: Demonic Vigor)
            if args[0].strip() == 'new ReturnToHandAttachedEffect()' and pointer == 'SetTargetPointer.NONE':
                return out({'e': 'dies_attached'}, 'new ReturnToHandTargetEffect()', n >= 3 and flag(args[2]))
            a = out({'e': 'dies_attached'}, args[0], n >= 3 and flag(args[2]))
            if pointer == 'SetTargetPointer.ATTACHED_TO_CONTROLLER':
                a['set_target_pointer_player'] = True
            # (a card's own effect that reads the card that died, `(Card) getValue("attachedTo")`, has it as its target:
            # Sword of the Realms)
            own = re.fullmatch(r'new (\w+)\(\)', args[0].strip())
            body = custom_effects.class_body(self.source or "", own.group(1)) if own and getattr(self, "source", None) and custom_effects.declares(self.source, own.group(1)) else None
            if pointer != 'SetTargetPointer.CARD' and not (body and '(Card) getValue("attachedTo")' in body[1]):
                a['on']['no_card'] = True
            return a
        return self.wave5_triggers(cls, args, flag, out)

    def stack_filter_kind(self, arg):
        """An `ActivateAbilityTriggeredAbility`'s `FilterStackObject` field: "exhaust" or "power_up" (one predicate of
        that ability kind), else Unsupported"""
        src = getattr(self, 'source', None) or ''
        name = arg.strip()
        # any ability (a trigger handler's base, whose check says which: Herald of Anafenza's outlast)
        if name == 'StaticFilters.FILTER_SPELL_OR_ABILITY':
            return 'any'
        # (upstream's `FilterAbility` since 23 Nov sees mana abilities too, which only an exhaust mana ability would
        # match: the engine's site doesn't have them)
        if not re.search(r'(?:FilterStackObject|FilterAbility)\s+' + re.escape(name) + r'\s*=\s*new (?:FilterStackObject|FilterActivatedOrTriggeredAbility|FilterAbility)\("[^"]*"\)', src):
            raise Unsupported('ActivateAbilityTriggeredAbility filter ' + name)
        preds = re.findall(r'\b' + re.escape(name) + r'\.add\(([^;]*)\);', src)
        kinds = {'ExhaustAbilityPredicate.instance': 'exhaust', 'PowerUpAbilityPredicate.instance': 'power_up'}
        if len(preds) == 1 and preds[0].strip() in kinds:
            return kinds[preds[0].strip()]
        # (copy triggers: "an ability of an artifact" / "of equipped creature", "if it isn't a mana ability"; "an
        # ability that targets a creature or player"; the engine's site only sees abilities that aren't mana abilities)
        rest = sorted(canonical(x) for x in preds if x.strip() != 'NotManaAbilityPredicate.instance')
        more = {'ArtifactSourcePredicate.instance': 'artifact', 'KurkeshOnakkeAncientPredicate.instance': 'artifact',
'AbilitySourceAttachedPredicate.instance': 'attached',
                'new TargetsPermanentOrPlayerPredicate(StaticFilters.FILTER_PERMANENT_CREATURE,new FilterPlayer())':
                    'targets_creature_or_player'}
        if len(rest) == 1 and rest[0] in more and len(preds) <= 2:
            return more[rest[0]]
        raise Unsupported('ActivateAbilityTriggeredAbility filter ' + name)

    def wave5_triggers(self, cls, args, flag, out):
        """Trigger classes on the events and watchers of wave 5 (`COUNTERS_ADDED`, `ACTIVATED_ABILITY`, `EXPLORED`,
        `PROLIFERATED`, first attacks and life losses each turn); None if `cls` isn't one of them"""
        n = len(args)
        # "whenever you put one or more [kind] counters on a permanent of the filter": X is how many
        if cls == 'PutCounterOnPermanentTriggeredAbility' and n in (3, 5):
            counter = args[1].strip()
            if counter != 'null' and counter not in COUNTERS:
                raise Unsupported(cls + ' counter ' + counter)
            on = {'e': 'counters_put', 'filter': self.filter(args[2])}
            if counter != 'null':
                on['counter'] = COUNTERS[counter]
            return out(on, args[0], n == 5 and flag(args[4]), n == 5 and flag(args[3]))
        # a card's own `COUNTER_ADDED` / `COUNTERS_ADDED` trigger, as a trigger handler's base writes it (names for the
        # engine's triggers, not Java classes): "whenever a [kind] counter is put on a permanent of the filter" once
        # for each counter (effect, counter or null, filter, who put it[, optional]); "whenever one or more [kind]
        # counters are put on …" once each time, X how many (effect, counter or null, filter, who, first time this
        # turn[, optional]). Both point at the permanent
        if cls in ('CounterAddedAllTriggeredAbility', 'CountersAddedAllTriggeredAbility') \
                and n in ((4, 5) if cls == 'CounterAddedAllTriggeredAbility' else (5, 6, 7)):
            graveyard = False
            if cls == 'CountersAddedAllTriggeredAbility' and n in (6, 7) and args[0].strip() == 'Zone.GRAVEYARD':
                graveyard = True
                args = args[1:]
                n -= 1
            counter = args[1].strip()
            if counter != 'null' and counter not in COUNTERS or args[3].strip() not in TARGET_CONTROLLERS:
                raise Unsupported(cls + ' ' + ','.join(args[1:4]))
            batch = cls == 'CountersAddedAllTriggeredAbility'
            on = {'e': 'counters_added_all' if batch else 'counter_added_all', 'filter': self.filter(args[2]),
                  'who': TARGET_CONTROLLERS[args[3].strip()]}
            if graveyard:
                on['graveyard'] = True
            if counter != 'null':
                on['counter'] = COUNTERS[counter]
            if batch and flag(args[4]):
                on['first_time'] = True
            return out(on, args[0], n == (6 if batch else 5) and flag(args[-1]), True)
        # a card's own `BECOMES_RENOWNED` trigger (effect, filter[, optional]), pointing at the permanent
        if cls == 'BecomesRenownedAllTriggeredAbility' and n in (2, 3):
            return out({'e': 'becomes_renowned_all', 'filter': self.filter(args[1])}, args[0], n == 3 and flag(args[2]),
                       True)
        # "when {this} becomes renowned" (`BecomesRenownedSourceTriggeredAbility(effect, optional)`): the source's
        # own `BECOMES_RENOWNED`
        if cls == 'BecomesRenownedSourceTriggeredAbility' and n == 2 and args[1] in ('true', 'false'):
            return out({'e': 'becomes_renowned_all', 'filter': [{'p': 'not', 'x': {'p': 'another'}}]}, args[0],
                       flag(args[1]))
        # "whenever a spell or ability you control counters a spell" (`COUNTERED`, effect[, optional]: Baral)
        if cls == 'SpellCounteredControllerTriggeredAbility' and n in (1, 2):
            return out({'e': 'spell_countered_you'}, args[0], n == 2 and flag(args[1]))
        # a card's own `GAVE_GIFT` trigger (effect[, optional]): "whenever you give a gift" (Jolly Gerbils)
        if cls == 'GaveGiftTriggeredAbility' and n in (1, 2):
            return out({'e': 'gave_gift'}, args[0], n == 2 and flag(args[1]))
        # a card's own `CREATED_TOKEN` trigger (effect, filter, whose token[, optional]), pointing at the token
        if cls == 'TokenCreatedTriggeredAbility' and n in (3, 4):
            if args[2].strip() not in TARGET_CONTROLLERS:
                raise Unsupported(cls + ' ' + args[2])
            return out({'e': 'token_created', 'filter': self.filter(args[1]), 'who': TARGET_CONTROLLERS[args[2].strip()]},
                       args[0], n == 4 and flag(args[3]), True)
        # "whenever you activate an exhaust ability" (from the battlefield; from the graveyard isn't in)
        if cls == 'ActivateAbilityTriggeredAbility' and n == 3 and args[2].strip() == 'SetTargetPointer.NONE':
            return out({'e': 'ability_activated', 'kind': self.stack_filter_kind(args[1])}, args[0])
        # "…, copy that ability" (`SetTargetPointer.SPELL`: the trigger points at the ability activated)
        if cls == 'ActivateAbilityTriggeredAbility' and n == 3 and args[2].strip() == 'SetTargetPointer.SPELL':
            return copies_abilities(out({'e': 'ability_activated', 'kind': self.stack_filter_kind(args[1]),
                                         'pointer': True}, args[0]))
        # Fabrication Module: "whenever you get one or more {E}, put a +1/+1 counter on target creature you control"
        # (`COUNTERS_ADDED` of energy on you; the target is added after)
        if cls == 'FabricationModuleTriggeredAbility' and n == 0:
            return out({'e': 'you_get_energy'}, 'new AddCountersTargetEffect(CounterType.P1P1.createInstance())')
        # Frenzied Raider: "whenever you activate a boast ability, put a +1/+1 counter on {this}" (`ACTIVATED_ABILITY`
        # of a `BoastAbility`)
        if cls == 'FrenziedRaiderTriggeredAbility' and n == 0:
            return out({'e': 'ability_activated', 'kind': 'boast'},
                       'new AddCountersSourceEffect(CounterType.P1P1.createInstance())')
        # Runic Armasaur: "whenever an opponent activates an ability of a creature or land that isn't a mana ability"
        if cls == 'RunicArmasaurTriggeredAbility' and n == 0:
            return out({'e': 'ability_activated', 'kind': 'creature_or_land', 'opponent': True},
                       'new DrawCardSourceControllerEffect(1)', True)
        # Crackdown Construct: "whenever you activate an ability of an artifact or creature that isn't a mana ability"
        if cls == 'CrackdownConstructTriggeredAbility' and n == 0:
            return out({'e': 'ability_activated', 'kind': 'artifact_or_creature'},
                       'new BoostSourceEffect(1, 1, Duration.EndOfTurn)')
        # Immolation Shaman: "whenever an opponent activates an ability of an artifact, creature, or land that isn't
        # a mana ability, … deals 1 damage to that player" (pointing at the player)
        if cls == 'ImmolationShamanTriggeredAbility' and n == 0:
            a = out({'e': 'ability_activated', 'kind': 'artifact_creature_or_land', 'opponent': True},
                    'new DamageTargetEffect(1)')
            a['set_target_pointer_player'] = True
            return a
        # Titanbones, Towering Heart: "when you discard this card" (`DISCARDED_CARD` of the card itself, `Zone.ALL`),
        # the one part of an "or" trigger, which the discarded card itself triggers (Bartered Cow's)
        if cls == 'TitanbonesToweringHeartTriggeredAbility' and n == 0:
            return out({'e': 'or', 'ts': [{'e': 'discards', 'who': 'you', 'filter': [{'p': 'not', 'x': {'p': 'another'}}]}]},
                       'new GainLifeEffect(3)')
        # Renegade Krasis: "whenever this evolves" (`EVOLVED_CREATURE` of its source)
        if cls == 'RenegadeKrasisTriggeredAbility' and n == 0:
            return out({'e': 'evolved'}, 'new AddCountersAllEffect(CounterType.P1P1.createInstance(1), '
                                         'StaticFilters.FILTER_OTHER_CONTROLLED_CREATURE_P1P1)')
        # Harsh Mentor: Immolation Shaman's trigger "…on the battlefield, if it isn't a mana ability, … deals 2 damage
        # to that player"
        if cls == 'HarshMentorTriggeredAbility' and n == 0:
            a = out({'e': 'ability_activated', 'kind': 'artifact_creature_or_land', 'opponent': True},
                    'new DamageTargetEffect(2)')
            a['set_target_pointer_player'] = True
            return a
        # "whenever you activate a loyalty ability [of a <subtype> planeswalker]"
        if cls == 'ActivatePlaneswalkerLoyaltyAbilityTriggeredAbility' and n in (2, 3) \
                and args[-1].strip() in ('SetTargetPointer.NONE', 'SetTargetPointer.SPELL'):
            on = {'e': 'loyalty_activated'}
            if args[-1].strip() == 'SetTargetPointer.SPELL':
                on['pointer'] = True
            if n == 3:
                m = re.fullmatch(r'SubType\.(\w+)', args[1].strip())
                if not m or m.group(1) not in subtype_names():
                    raise Unsupported(cls + ' ' + args[1])
                on['subtype'] = subtype_names()[m.group(1)]
            return copies_abilities(out(on, args[0])) if on.get('pointer') else out(on, args[0])
        # a card's own "one or more" `ZONE_CHANGE_BATCH` trigger, as a trigger handler's base writes it (a name for
        # the engine's trigger, not a Java class): (effect, from zone or null, to zone or null, filter,
        # TargetController, cards[, optional]); `cards` reads `game.getCard` (no tokens), else the permanent
        if cls == 'ZoneChangeBatchTriggeredAbility' and n in (6, 7):
            zones = {'null': ''}
            zones.update(('Zone.' + z.upper(), z) for z in ('library', 'hand', 'battlefield', 'graveyard', 'stack'))
            zones['Zone.EXILED'] = 'exile'
            if args[1] not in zones or args[2] not in zones or args[4] not in TARGET_CONTROLLERS:
                raise Unsupported(cls + ' ' + ','.join(args[1:5]))
            on = {'e': 'zone_batch', 'from': zones[args[1]], 'to': zones[args[2]], 'filter': self.filter(args[3]),
                  'who': TARGET_CONTROLLERS[args[4]], 'cards': flag(args[5])}
            return out(on, args[0], n == 7 and flag(args[6]))
        # a card's own `EXPLOITED_CREATURE` trigger on any exploiter, as a trigger handler's base writes it (a name
        # for the engine's trigger, not a Java class): (effect[, optional]); the handler's check reads both creatures
        if cls == 'ExploitedCreatureAnyTriggeredAbility' and n in (1, 2):
            return out({'e': 'exploits_any'}, args[0], n == 2 and flag(args[1]))
        # "whenever {this} or enchanted creature attacks", as a trigger handler's base writes it (a name for the
        # engine's trigger, not a Java class): (effect[, optional]), a player pointer at the defending player
        if cls == 'AttacksThisOrAttachedTriggeredAbility' and n in (1, 2):
            a = out({'e': 'attacks_this_or_attached'}, args[0], n == 2 and flag(args[1]))
            a['set_target_pointer_player'] = True
            return a
        # "whenever one or more creatures attack you", as a trigger handler's base writes it (a name for the
        # engine's trigger, not a Java class): (effect[, optional]), a pointer at the creatures attacking you
        if cls == 'AttacksYouTriggeredAbility' and n in (1, 2):
            return out({'e': 'attacks_you'}, args[0], n == 2 and flag(args[1]))
        # a card's own `DAMAGED_PLAYER` trigger, as a trigger handler's base writes it (a name for the engine's
        # trigger, not a Java class): (effect[, optional]); the handler's check reads the source
        if cls == 'DamagedPlayerTriggeredAbility' and n in (1, 2):
            return out({'e': 'damaged_player'}, args[0], n == 2 and flag(args[1]))
        if cls == 'DealtCombatDamageToSourceTriggeredAbility' and n == 2:
            return out({'e': 'dealt_combat_damage'}, args[0], flag(args[1]))
        if cls == 'SpellControlledDealsDamageTriggeredAbility' and n == 4 and args[0] == 'Zone.BATTLEFIELD':
            return out({'e': 'spell_deals_damage', 'filter': self.filter(args[2])}, args[1], flag(args[3]))
        if cls == 'DealsCombatDamageEquippedTriggeredAbility' and n in (1, 2):
            return out({'e': 'attached_deals_damage', 'only_combat': True}, args[0], n == 2 and flag(args[1]))
        if cls == 'DealsDamageAttachedTriggeredAbility' and n == 3 and args[0] == 'Zone.BATTLEFIELD':
            return out({'e': 'attached_deals_damage'}, args[1], flag(args[2]))
        # "whenever a permanent of the filter is dealt damage" (effect, filter, pointer, optional), once for each
        # permanent's batch
        if cls == 'DealtDamageAnyTriggeredAbility' and n == 4:
            at = {'SetTargetPointer.PERMANENT': 'permanent', 'SetTargetPointer.PLAYER': 'player',
                  'SetTargetPointer.NONE': 'none'}.get(args[2])
            if at is None:
                raise Unsupported(cls + ' pointer ' + args[2])
            return out({'e': 'dealt_damage_any', 'filter': self.filter(args[1]), 'at': at}, args[0], flag(args[3]))
        # "whenever you're dealt combat damage" (a card's own `DAMAGED_BATCH_FOR_ONE_PLAYER` class, as its base)
        if cls == 'YouDealtCombatDamageTriggeredAbility' and n == 1:
            return out({'e': 'you_dealt_combat_damage'}, args[0])
        # a permanent of the filter transforms (a card's own `TRANSFORMED` trigger class, as its handler's base):
        # (effect, filter[, setTargetPointer]); the attached permanent's (effect[, optional])
        if cls == 'TransformsAllTriggeredAbility' and n in (2, 3):
            a = out({'e': 'transforms_any', 'filter': self.filter(args[1])}, args[0])
            if n == 3 and flag(args[2]):
                a['set_target_pointer'] = True
            return a
        if cls == 'TransformsAttachedTriggeredAbility' and n in (1, 2):
            return out({'e': 'transforms_any', 'attached': True}, args[0], n == 2 and flag(args[1]))
        # "whenever one or more permanents of the filter become tapped", once a batch
        if cls == 'BecomesTappedOneOrMoreTriggeredAbility' and n == 4 and args[0] == 'Zone.BATTLEFIELD':
            return out({'e': 'becomes_tapped_batch', 'filter': self.filter(args[3])}, args[1], flag(args[2]))
        # "whenever one or more permanents of the filter leave the battlefield without dying"
        if cls == 'OneOrMoreLeaveWithoutDyingTriggeredAbility' and n == 2:
            on = {'e': 'zone_batch', 'from': 'battlefield', 'filter': self.filter(args[1]), 'not_dying': True}
            return out(on, args[0])
        # "whenever one or more creatures of the filter die": once a batch
        if cls == 'DiesOneOrMoreTriggeredAbility' and (n == 3 or (n == 4 and args[3].strip() == 'false')):
            return out({'e': 'dies_all', 'filter': self.filter(args[1]), 'batch': True}, args[0], flag(args[2]))
        if cls == 'LeavesBattlefieldAllTriggeredAbility' and n == 2:
            return out({'e': 'leaves_all', 'filter': self.filter(args[1])}, args[0])
        # "whenever one or more permanents of the filter you control enter": once a batch
        if cls == 'EntersBattlefieldOneOrMoreTriggeredAbility' and n in (3, 4) \
                and args[2].strip() == 'TargetController.YOU':
            return out({'e': 'enters_all', 'filter': self.filter(args[1]) + [YOU], 'batch': True}, args[0],
                       n == 4 and flag(args[3]))
        if cls == 'CommittedCrimeTriggeredAbility' and n == 2:
            return out({'e': 'committed_crime'}, args[0], flag(args[1]))
        # (Zone.GRAVEYARD, effect, optional): a card in its owner's graveyard (Forsaken Miner)
        if cls == 'CommittedCrimeTriggeredAbility' and n == 3 and args[0].strip() == 'Zone.GRAVEYARD':
            return out({'e': 'committed_crime', 'graveyard': True}, args[1], flag(args[2]))
        if cls in ('SurveilTriggeredAbility', 'ScryTriggeredAbility') and n in (1, 2):
            # (Zone.GRAVEYARD, effect): from its card in its owner's graveyard (Blood Operative)
            if n == 2 and cls == 'SurveilTriggeredAbility' and args[0].strip() == 'Zone.GRAVEYARD':
                return out({'e': 'you_surveil_or_scry', 'surveil': True, 'graveyard': True}, args[1])
            if n == 2 and cls == 'SurveilTriggeredAbility':
                raise Unsupported(cls + ' ' + args[0])
            return out({'e': 'you_surveil_or_scry', 'surveil': cls == 'SurveilTriggeredAbility'}, args[0],
                       n == 2 and flag(args[1]))
        if cls == 'CreatureExploresTriggeredAbility' and n == 1:
            return out({'e': 'explores'}, args[0])
        if cls == 'ProliferatedControllerTriggeredAbility' and n in (1, 2):
            return out({'e': 'you_proliferate'}, args[0], n == 2 and flag(args[1]))
        # (Zone.GRAVEYARD, effect, optional): a card in its owner's graveyard (Voidwing Hybrid)
        if cls == 'ProliferatedControllerTriggeredAbility' and n == 3 and args[0].strip() == 'Zone.GRAVEYARD':
            return out({'e': 'you_proliferate', 'graveyard': True}, args[1], flag(args[2]))
        if cls == 'AttacksFirstTimeTriggeredAbility' and n == 2:
            return out({'e': 'attacks_first_time'}, args[0], flag(args[1]))
        # "whenever you (an opponent) lose life for the first time each turn"
        if cls == 'LoseLifeFirstTimeEachTurnTriggeredAbility' and n in (1, 4):
            who = 'you' if n == 1 else self.value('target_controller', args[1])
            if who not in ('you', 'opponent'):
                raise Unsupported(cls + ' ' + args[1])
            return out({'e': 'loses_life', 'who': who, 'first_time': True}, args[0], n == 4 and flag(args[2]),
                       n == 4 and flag(args[3]))
        return None

    def assign(self, var, expr):
        """`Effect effect = new X(…)`: what kind of thing the right side is decides how it's read"""
        self.sources = getattr(self, 'sources', {})
        self.sources[var] = expr
        self.failed = getattr(self, 'failed', set()) - {var}
        try:
            self._assign(var, expr)
        except Unsupported:
            self.vars.pop(var, None)
            # its later uses fail only because of this; the report names this one (PLAYMAT_ALL_ERRORS)
            self.failed = getattr(self, 'failed', set()) | {var}
            raise

    def _assign(self, var, expr):
        if re.search(r'\.(?:withInterveningIf|withTriggerCondition)\((?:\w+(?:\.[A-Z_a-z]\w*)?|new \w+Condition\([^()]*\))\)\s*$', self.strip_setters(expr)):
            self.vars[var] = self.ability(expr)
            return
        if re.fullmatch(r'ProtectionAbility\.from\((ObjectColor\.(?:WHITE|BLUE|BLACK|RED|GREEN)(?:,ObjectColor\.\w+)*)\)', canonical(expr.strip())):
            self.vars[var] = self.ability(expr)
            return
        # a text (`String ruleText = "…"`), only ever given to a text setter (Coral Colony's `.setText(ruleText)`)
        if re.fullmatch(r'"[^"\\]*"(?:\s*\+\s*"[^"\\]*")*', expr.strip()):
            return
        # a `DynamicValue` constant (`DynamicValue xValue = GetXValue.instance`): read where it's used
        if re.fullmatch(r'[A-Z]\w*(?:Count|Value)\.[A-Z_a-z]\w*', expr.strip()):
            self.values[var] = expr.strip()
            return
        # a card's own `DynamicValue` class with a value handler, whatever its name (`DynamicValue paradoxicalOutcomeValue
        # = new ParadoxicalOutcomeNumber(false)`): read where it's used
        m = re.fullmatch(r'new (\w+)\(.*\)', expr.strip(), re.S)
        if m and card_handlers.own_kind(self, m.group(1)) == 'value':
            self.values[var] = expr
            return
        obj = self.new_expr(expr)
        if isinstance(obj, dict):
            self.vars[var] = obj
            return
        cls = obj[0]
        # a `CreatureToken` local (`CreatureToken token = new CreatureToken(…).withColor("G")`): read where it's used
        if cls == 'CreatureToken':
            return
        # `AddManaInAnyCombinationEffect` local: resolved where the mana ability uses it (Selvala, Heart of the Wilds)
        if cls == 'AddManaInAnyCombinationEffect':
            return
        # a `DynamicValue` (`AuraAttachedCount count = new AuraAttachedCount(2)`): read where it's used
        if re.search(r'(Count|Value)$', cls):
            self.values[var] = expr
            return
        # a local condition (`IsPhaseCondition condition = new IsPhaseCondition(…)`, Closing Statement): read where
        # it's used, as a declared one is
        if cls.endswith('Condition') and isinstance(getattr(self, 'conditions', None), dict):
            self.conditions[var] = expr.strip()
            return
        # `CompoundAbility` local (`CompoundAbility abilities = new CompoundAbility(...)`): read where granted
        if cls == 'CompoundAbility':
            self.vars[var] = {'class': 'CompoundAbility', 'parts': [a.strip() for a in obj[1] if a.strip()]}
            return
        # an `Effects` local made with its effects (Kardur's Vicious Return's chapter III)
        if cls == 'Effects':
            self.vars[var] = {'class': 'Effects', 'effects': [self.effect(a) for a in obj[1] if a.strip()]}
            return
        if cls == 'Mode':
            args = self.new_expr(expr)[1]
            self.vars[var] = {'class': 'Mode', 'effects': [self.effect(a) for a in args], 'targets': []}
        elif cls in EFFECTS or cls.endswith('Effect') or cls in ('DealtDamageToCreatureBySourceDies', 'AddContinuousEffectToGame', 'CantAttackIfDefenderControlsPermanent'):
            self.vars[var] = self.effect(expr)
        elif cls.endswith('Cost'):
            self.vars[var] = self.cost(expr)
        elif cls == 'TargetCardInLibrary':
            self.vars[var] = {'library_target': self.library_target(expr)}
        elif cls in TARGET_CLASSES or cls in PLAYER_TARGETS or cls == 'TargetPermanentOrPlayer':
            self.vars[var] = self.target(expr)
        else:
            self.vars[var] = self.ability(expr)

    def expand_effects(self, expr):
        """Expand a `GainAbility*Effect(CompoundAbility, ...)` (inline or local var) or a `ConditionalContinuousEffect`
        wrapping one into a list of effects; otherwise `[self.effect(expr)]`."""
        stripped = self.strip_setters(canonical(expr.strip()))
        if (g := re.fullmatch(r'new (GainAbility(?:Controlled|All|Source|Attached|Target)Effect)\((.*)\)', stripped, re.S)):
            inner = split_args(g.group(2))
            if inner:
                first = inner[0].strip()
                parts = None
                if first.startswith('new CompoundAbility(') and first.endswith(')'):
                    parts = split_args(first[len('new CompoundAbility('):-1])
                elif first in self.vars and self.vars[first].get('class') == 'CompoundAbility':
                    parts = self.vars[first]['parts']
                if parts and not parts[0].strip().startswith('"'):
                    return [self.effect('new %s(%s)' % (g.group(1), ','.join([p.strip()] + inner[1:]))) for p in parts]
        if (c := re.fullmatch(r'new ConditionalContinuousEffect\((.*)\)', stripped, re.S)):
            c_args = split_args(c.group(1))
            if len(c_args) in (2, 3) and (
                    'CompoundAbility' in c_args[0]
                    or any(re.search(r'\b' + re.escape(v) + r'\b', c_args[0])
                           for v, val in self.vars.items()
                           if isinstance(val, dict) and val.get('class') == 'CompoundAbility')):
                expanded = self.expand_effects(c_args[0])
                if len(expanded) > 1 or 'CompoundAbility' in c_args[0]:
                    cond = self.condition(c_args[1])
                    return [{'class': 'ConditionalContinuousEffect', 'effect': e, 'condition': cond} for e in expanded]
        return [self.effect(expr)]


# spells whose effects work across their targets in ways the statements can't say: their spell, by card name
# card-declared `CopyApplier`s, read by hand: what `apply` does to the blueprint (`CopyApplierDef`)
COPY_APPLIERS = {
    # it isn't legendary; unless it copies a copy, +1/+1 counter if a creature, loyalty counter if a planeswalker
    'SparkDoubleCopyApplier': {
        'remove_supertypes': ['LEGENDARY'],
        'counters': [{'counter': {'name': '+1/+1', 'amount': 1}, 'if_type': 'CREATURE',
                      'rule': 'with an additional +1/+1 counter on it'},
                     {'counter': {'name': 'loyalty', 'amount': 1}, 'if_type': 'PLANESWALKER',
                      'rule': 'with an additional loyalty counter on it'}]},
    # legendary and snow; unless it copies a copy, a creature has changeling and two +1/+1 counters
    'MoritteOfTheFrostCopyApplier': {
        'add_supertypes': ['LEGENDARY', 'SNOW'],
        'creature_abilities': [{'class': 'ChangelingAbility'}],
        'counters': [{'counter': {'name': '+1/+1', 'amount': 2}, 'if_type': 'CREATURE'}]},
    # unless it copies a copy, X +1/+1 counters (the X it was cast with)
    'AlteredEgoCopyApplier': {'counters': [{'counter': {'name': '+1/+1', 'amount': 0}, 'x': True}]},
    # unless it copies a copy, a shield counter if you control the copied creature
    'UndercoverOperativeApplier': {
        'counters': [{'counter': {'name': 'shield', 'amount': 1}, 'if_controlled': True,
                      'rule': 'with a shield counter on it'}]},
}

SPELL_OVERRIDES = {
    'Dark Salvation': lambda: {
        'effects': [{'class': 'DarkSalvationEffect', 'token': token('ZombieToken')}],
        'targets': [{'class': 'TargetPlayer'}, {'class': 'TargetPermanent', 'filter': [CREATURE], 'min': 0, 'max': 1}]},
}


def copies_spells_only(card):
    """`CopyTargetStackObjectEffect`, read as the engine's spell copy: only where what it copies is a spell (a
    `TargetSpell`, or the spell a cast trigger points at), not an ability"""
    def has_copy(effects):
        for e in effects or []:
            if not isinstance(e, dict):
                continue
            if e.get('class') == 'CopyTargetSpellEffect':
                return True
            if has_copy([e.get('effect')]) or has_copy(e.get('also')) or has_copy(e.get('effects')):
                return True
        return False

    def mark_abilities(effects):
        for e in effects or []:
            if not isinstance(e, dict):
                continue
            if e.get('class') == 'CopyTargetSpellEffect':
                e['abilities'] = True
            mark_abilities([e.get('effect')])
            mark_abilities(e.get('also'))
            mark_abilities(e.get('effects'))

    def walk(x, checked=False):
        if isinstance(x, list):
            for y in x:
                walk(y, checked)
            return
        if not isinstance(x, dict):
            return
        # (a handler's own effects under an ability already checked against that ability's targets: Gogo's)
        if checked and 'targets' not in x:
            for v in x.values():
                walk(v, checked)
            return
        # an ability, a spell or a mode: its effects with its targets
        if isinstance(x.get('effects'), list) and has_copy(x['effects']):
            checked = True
            targets = x.get('targets') or []
            spell_trigger = x.get('set_target_pointer') and (x.get('on') or {}).get('e') == 'spell_cast'
            # (an "activate an ability" trigger pointing at that ability: `copies_abilities` marked its copy)
            if (x.get('on') or {}).get('pointer') and (x.get('on') or {}).get('e') in ('ability_activated',
                                                                                       'loyalty_activated'):
                spell_trigger = True
            # a spell or an ability (`TargetStackObject`): the engine copies whichever it is
            if len(targets) == 1 and targets[0].get('class') == 'TargetStackObject':
                mark_abilities(x['effects'])
            elif not (targets and all(t.get('class') == 'TargetSpell' for t in targets)) and not spell_trigger:
                raise Unsupported('copy of a stack object that may not be a spell')
        for v in x.values():
            walk(v, checked)
    walk(card)


# set while a card that didn't translate is tried again with its constants written in (`inline_constants`)
INLINE_CONSTANTS = False


def inline_constants(source):
    """A card's `static final String X = "…";` constants written in where they are used (Exava's `rule`), and a
    `NamePredicate` of a filter's own message as that text (Vraska's Scorn)"""
    for m in list(re.finditer(r'\n\s*(?:private |public |protected )?static final String (\w+)\s*=\s*((?:"(?:[^"\\]|\\.)*"\s*\+?\s*)+);', source)):
        name, text = m.group(1), m.group(2)
        decl = m.group(0)
        rest = source.replace(decl, '\n', 1)
        rest = re.sub(r'(?<![\w."])' + name + r'(?![\w"])', lambda _: text.strip(), rest)
        source = rest
    for m in re.finditer(r'\bFilter\w* (\w+)\s*=\s*new Filter\w*(?:<>)?\("((?:[^"\\]|\\.)*)"\)', source):
        source = source.replace('new NamePredicate(' + m.group(1) + '.getMessage())', 'new NamePredicate("' + m.group(2) + '")')
    return source


def translate(card_name, subtypes, facts):
    if card_name not in facts:
        raise Unsupported('no card facts')
    java_abilities = facts[card_name]
    if card_name in BASIC_LANDS:
        return {'name': card_name, 'types': ['LAND'], 'supertypes': ['BASIC'], 'subtypes': [card_name],
                'colors': [], 'abilities': [{'class': 'PlayLandAbility'}, {'class': BASIC_LANDS[card_name]}]}
    cls = class_name(card_name)
    path = os.path.join(SETS, cls[0].lower(), cls + '.java')
    if not os.path.exists(path) and ' // ' in card_name:
        # a split card (a Room) is named after both halves
        cls = ''.join(class_name(n) for n in card_name.split(' // '))
        path = os.path.join(SETS, cls[0].lower(), cls + '.java')
    if not os.path.exists(path) and card_name in set_card_classes():
        # a name the rule above doesn't spell (Raph & Mikey's "And", +2 Mace's "Plus2"): the sets' own class
        cls = set_card_classes()[card_name]
        path = os.path.join(SETS, cls[0].lower(), cls + '.java')
    if not os.path.exists(path):
        raise Unsupported('no card class ' + cls)
    source = open(path).read()
    class_m = re.search(r'public (?:final )?class (\w+)\s+extends \w+', source)
    if class_m:
        cls = class_m.group(1)
    global _STATIC_SUBTYPES
    _STATIC_SUBTYPES = set(re.findall(r'import static mage\.constants\.SubType\.([A-Z_]+);', source))
    if INLINE_CONSTANTS:
        source = inline_constants(source)
    if 'extends ModalDoubleFacedCard' in class_m.group(0):
        return modal_double_faced(card_name, subtypes, facts, cls, source)
    if 'extends TransformingDoubleFacedCard' in class_m.group(0):
        return transforming_double_faced(card_name, subtypes, facts, cls, source)
    if 'extends RoomCard' in class_m.group(0):
        return room_card(card_name, subtypes, facts, cls, source)
    if 'extends SplitCard' in class_m.group(0) \
            and re.search(r'SpellAbilityType\.SPLIT(?:_AFTERMATH|_FUSED)?\s*\)', source):
        return aftermath_card(card_name, subtypes, facts, cls, source)
    meld_card = 'extends MeldCard' in class_m.group(0)
    if not meld_card and re.search(r'extends (?!CardImpl\b|AdventureCard\b|OmenCard\b|PrepareCard\b|LevelerCard\b)\w+', class_m.group(0)):
        if 'SpellAbilityType.SPLIT_FUSED' in source:
            raise Unsupported('fused split card')
        raise Unsupported('card class is not a CardImpl')
    t = Translator(declared_filters(source, subtypes), card_conditions(source), subtypes, card_values(source))
    # each filter's own text (`new FilterCard("a Plains or Swamp card from your hand")`)
    t.filter_texts = {m.group(1): m.group(2) for m in re.finditer(r'\bFilter\w* (\w+)\s*=\s*new Filter\w*(?:<>)?\("((?:[^"\\]|\\.)*)"', source)}
    t.source = source
    t.card_name = card_name
    # filters the constructor declares for itself (`FilterX filter = new FilterX(…); filter.add(…);`)
    body = constructor_body(source, cls)
    local_filters = set()
    for f in re.finditer(r'\n\s*(?:final )?(Filter\w+) (\w+)\s*=\s*new (Filter\w+)\((.*?)\);', body, re.S):
        adds = [canonical(p) for p in re.findall(r'\b' + f.group(2) + r'\.add\((.*?)\);', body, re.S)]
        try:
            t.filters[f.group(2)] = filter_object(f.group(3), split_args(canonical(f.group(4))), adds, subtypes)
            local_filters.add(f.group(2))
        except Unsupported:
            pass
    card = {'name': card_name}
    if meld_card:
        # a meld card is never in a deck: it's what two cards meld into (`MeldEffect`)
        card['meld_card'] = True
    added, spell, modes = [], {'effects': [], 'targets': []}, []
    # an adventurer card's adventure: its spell is `getSpellCard().getSpellAbility()`
    adventure, aspell, amodes = None, {'effects': [], 'targets': []}, []
    errors = []
    for st in statements(body):
        def one(st):
            nonlocal adventure
            if (n := re.fullmatch(r'(?:final )?Filter\w+ (\w+)=new Filter.*', st) or re.fullmatch(r'(\w+)\.add\(.*\)', st)) \
                    and n.group(1) in local_filters:
                return
            m = re.fullmatch(r'super\(ownerId,setInfo,new CardType\[\]\{([^}]*)\},new CardType\[\]\{([^}]*)\},'
                             r'"(.*?)","(.*?)","(.*?)"\)', st)
            if m:
                card['types'] = [x.strip().split('.')[-1] for x in m.group(1).split(',') if x.strip()]
                card['cost'] = m.group(3)
                adventure = {'name': m.group(4), 'cost': m.group(5),
                             'types': [x.strip().split('.')[-1] for x in m.group(2).split(',') if x.strip()]}
                return
            # a preparation card (`PrepareCard`): its prepare spell, kept as the card's `prepare`
            m = re.fullmatch(r'super\(ownerId,setInfo,new CardType\[\]\{([^}]*)\},"(.*?)","(.*?)",'
                             r'(?:new CardType\[\]\{([^}]*)\}|(CardType\.\w+)),"(.*?)"\)', st)
            if m:
                card['types'] = [x.strip().split('.')[-1] for x in m.group(1).split(',') if x.strip()]
                card['cost'] = m.group(2)
                adventure = {'name': m.group(3), 'cost': m.group(6), 'prepare': True,
                             'types': [x.strip().split('.')[-1] for x in (m.group(4) or m.group(5)).split(',') if x.strip()]}
                return
            if st == 'this.finalizeAdventure()':
                return
            if st == 'this.finalizeOmen()':
                adventure['omen'] = True
                return
            if card_name in SPELL_OVERRIDES and ('getSpellAbility()' in st or re.match(r'(Effect\s+)?effect\b', st)):
                return
            if st.startswith('this.getSpellCard().getSpellAbility()'):
                card_statement(t, st.replace('this.getSpellCard().getSpellAbility()', 'this.getSpellAbility()', 1),
                               {}, [], aspell, amodes, subtypes)
                return
            card_statement(t, st, card, added, spell, modes, subtypes)
        if ALL_ERRORS:
            failed = set(getattr(t, 'failed', ()))
            try:
                one(st)
            except Unsupported as e:
                # a statement that uses a local whose own statement failed: that failure is the blocker
                if not any(re.search(r'(?<![\w.])' + v + r'\b', st) for v in failed):
                    errors.append(str(e))
            continue
        one(st)
    if errors:
        raise Unsupported(' ;; '.join(errors))
    if 'types' not in card:
        raise Unsupported('no card types')
    if card_name in SPELL_OVERRIDES:
        spell.update(SPELL_OVERRIDES[card_name]())
    card['abilities'] = in_java_order(java_abilities, flatten_composite_costs(added))
    # jump-start: cast from the graveyard for its own mana cost
    for a in card['abilities']:
        if a.get('class') == 'FlashbackAbility' and a.get('cost') is JUMP_START:
            a['cost'] = card.get('cost', '')
    rule = next((f['rule'] for f in java_abilities if f['class'] == 'SpellAbility'), '')
    # spree: one or more modes, each with its own cost
    if any(a['class'] == 'SpreeAbility' for a in card['abilities']):
        if not modes or 'first_mode_cost' not in spell or not all('cost' in m for m in modes):
            raise Unsupported('spree without mode costs')
        spell['min_modes'], spell['max_modes'] = 1, len(modes) + 1
    elif any(a['class'] == 'TieredAbility' for a in card['abilities']):
        # tiered: choose one, with its cost
        if not modes or 'first_mode_cost' not in spell or not all('cost' in m for m in modes):
            raise Unsupported('tiered without mode costs')
    elif 'first_mode_cost' in spell or any('cost' in m for m in modes):
        raise Unsupported('mode costs without spree')
    for a in card['abilities']:
        if a.get('class') in ('SneakAbility', 'AwakenAbility', 'WebSlingingAbility') and 'spell_effects' in a:
            made = a.pop('modes')
            if made and made != len(modes):
                raise Unsupported(a['class'] + ' between the modes')
            # made before the modes were: a spell of none of them (Karai's Technique's sneak)
            if made == 0 and modes:
                a['no_modes'] = True
            # (all of it there already: nothing to leave out)
            if (a['spell_effects'], a['spell_targets']) == (len(spell['effects']), len(spell['targets'])):
                del a['spell_effects'], a['spell_targets']
        # effects added to a mayhem ability: it copied the spell ability as it was made, so made before the spell's
        # effects it has only its own (Sandman's Quicksand); the engine casts the mayhem spell with them
        if a.get('class') == 'MayhemAbility' and ('effects' in a or a.get('targets')):
            made = source.find('new MayhemAbility(')
            spell_add = source.find('getSpellAbility().add')
            if a.get('targets') or not a['effects'] or 0 <= spell_add < made:
                raise Unsupported('MayhemAbility with effects of its own')
            a.pop('targets', None)
    if modes:
        # "choose one": the spell ability's own effects and targets are its first mode
        first = {'effects': spell['effects'], 'targets': spell['targets']}
        if 'first_mode_cost' in spell:
            first['cost'] = spell['first_mode_cost']
        if 'first_mode_paw_print' in spell:
            first['paw_print'] = spell['first_mode_paw_print']
        card['spell'] = {'modes': [first] + modes, 'rule': rule}
        for k in ('min_modes', 'max_modes', 'more_modes', 'max_paw_prints', 'repeat_modes', 'costs'):
            if k in spell:
                card['spell'][k] = spell[k]
    elif spell['effects'] or spell['targets'] or spell.get('costs'):
        card['spell'] = dict(spell, rule=rule)
    if 'spell' in card:
        fill_when_you_do(card['spell'], rule)
    if adventure is not None:
        if amodes:
            raise Unsupported('modal adventure')
        arule = next((f['rule'] for f in java_abilities
                      if f['class'] in ('AdventureCardSpellAbility', 'OmenCardSpellAbility', 'PrepareCardSpellAbility')), '')
        adventure['spell'] = dict(aspell, rule=arule)
        if adventure.pop('prepare', False):
            card['prepare'] = adventure
        else:
            card['adventure'] = adventure
    elif 'AdventureCardSpellAbility' in [f['class'] for f in java_abilities]:
        raise Unsupported('adventure without its spell')
    return card


def aftermath_card(card_name, subtypes, facts, cls, source):
    """A split card (`SplitCard`, `SPLIT`) or an aftermath one (`SPLIT_AFTERMATH`): its halves (`room`, left then
    right) are each a spell; a split card's are cast from hand (as a Room's), an aftermath card's left from hand and
    its right only from the graveyard, then exiled (`aftermath`); in other zones the card has both halves' types and
    mana cost. A fused split card's (`SPLIT_FUSED`) halves may also be cast together from hand (`fused`)"""
    halves = EXTRA.get(card_name, {}).get('halves')
    if not halves or len(halves) != 2:
        raise Unsupported('split card without its halves\' facts')
    t = Translator(declared_filters(source, subtypes), card_conditions(source), subtypes, card_values(source))
    t.source, t.card_name = source, card_name
    # a split card (`SpellAbilityType.SPLIT`): either half is cast from hand, the way a Room's are
    card = {'name': card_name, 'abilities': []}
    if 'SpellAbilityType.SPLIT_AFTERMATH' in source:
        card['aftermath'] = True
    if 'SpellAbilityType.SPLIT_FUSED' in source:
        card['fused'] = True
    faces = [{'name': halves[0]['name']}, {'name': halves[1]['name']}]
    spells = [{'effects': [], 'targets': []}, {'effects': [], 'targets': []}]
    modes = [[], []]
    types = lambda g: [x.strip().split('.')[-1] for x in g.split(',') if x.strip()]
    for st in statements(constructor_body(source, cls)):
        m = re.fullmatch(r'super\(ownerId,setInfo,new CardType\[\]\{([^}]*)\},(?:new CardType\[\]\{([^}]*)\},)?'
                         r'"(.*?)","(.*?)",SpellAbilityType\.SPLIT(?:_AFTERMATH|_FUSED)?\)', st)
        if m:
            faces[0]['types'], faces[1]['types'] = types(m.group(1)), types(m.group(2) or m.group(1))
            faces[0]['cost'], faces[1]['cost'] = m.group(3), m.group(4)
            continue
        if re.fullmatch(r'(?:this\.)?getRightHalfCard\(\)\.addAbility\(new AftermathAbility\(\)(?:\.setRuleAtTheTop\(true\))?\)', st):
            continue
        m = re.fullmatch(r'(?:this\.)?get(Left|Right)HalfCard\(\)\.(getSpellAbility\(\)\..*)', st)
        if m:
            k = m.group(1) == 'Right'
            card_statement(t, 'this.' + m.group(2), faces[k], [], spells[k], modes[k], subtypes)
            continue
        # (a local effect's text: the halves' rules are Java's)
        m = re.fullmatch(r'(\w+)\.setText\("(?:[^"\\]|\\.)*"\)', st)
        if m and m.group(1) in t.vars:
            continue
        # a local the halves use (`Target target = new TargetArtifactPermanent()`)
        if re.fullmatch(r'Ability \w+', st):
            continue
        m = re.fullmatch(r'(?:final )?\w+ (\w+)=(.*)', st) or re.fullmatch(r'(\w+)=(new .*)', st)
        if m:
            t.assign(m.group(1), m.group(2))
            continue
        raise Unsupported('split card statement ' + st)
    if 'types' not in faces[0] or modes[0] or modes[1]:
        raise Unsupported('split card without its halves')
    # fused: each half a plain spell (its targets and effects become a mode of the fused spell)
    if card.get('fused') and any(set(sp) - {'effects', 'targets'} for sp in spells):
        raise Unsupported('fused split card half with ' + ', '.join(sorted(set().union(*spells) - {'effects', 'targets'})))
    for face, spell, half in zip(faces, spells, halves):
        face['abilities'] = [{'class': 'SpellAbility'}]
        rule = next((a['rule'] for a in half['abilities'] if a['class'] in ('SpellAbility', 'AftermathSpellAbility')), '')
        face['spell'] = dict(spell, rule=rule)
    card['types'] = list(dict.fromkeys(faces[0]['types'] + faces[1]['types']))
    card['cost'] = faces[0]['cost'] + faces[1]['cost']
    card['room'] = faces
    return card


def room_card(card_name, subtypes, facts, cls, source):
    """A Room (`RoomCard`): an enchantment whose halves are each cast as a spell (its `room`, left then right) and
    unlock as doors on the battlefield; the card's own abilities are its spell, the door unlocked on entering and the
    Room's static ability"""
    java_abilities = facts[card_name]
    halves = EXTRA.get(card_name, {}).get('halves')
    if not halves or len(halves) != 2:
        raise Unsupported('room without its halves\' facts')
    t = Translator(declared_filters(source, subtypes), card_conditions(source), subtypes, card_values(source))
    t.source, t.card_name = source, card_name
    card = {'name': card_name, 'types': ['ENCHANTMENT'], 'subtypes': ['Room']}
    added = [[], []]
    costs = None
    for st in statements(constructor_body(source, cls)):
        m = re.fullmatch(r'super\(ownerId,setInfo,"(.*?)","(.*?)"\)', st)
        if m:
            costs = m.group(1, 2)
            continue
        m = re.fullmatch(r'this\.get(Left|Right)HalfCard\(\)\.(addAbility\(.*\))', st)
        if m:
            if not ability_statement(t, 'this.' + m.group(2), added[m.group(1) == 'Right']):
                raise Unsupported('room statement ' + st)
            continue
        if not ability_statement(t, st, []):
            raise Unsupported('room statement ' + st)
    if costs is None or [f['class'] for f in java_abilities] != ['SpellAbility', 'EntersBattlefieldAbility', 'RoomAbility']:
        raise Unsupported('room without its costs')
    # the card's mana cost is both halves' (`SplitCard`)
    card['cost'] = costs[0] + costs[1]
    card['abilities'] = [{'class': 'SpellAbility'}, {'class': 'RoomEnterUnlockAbility'},
                         {'class': 'RoomAbility', 'rule': java_abilities[2]['rule']}]
    card['room'] = []
    for half, cost, side in zip(halves, costs, added):
        card['room'].append({'name': half['name'], 'cost': cost, 'types': ['ENCHANTMENT'], 'subtypes': ['Room'],
                             'abilities': in_java_order(half['abilities'], side)})
    return card


def transforming_double_faced(card_name, subtypes, facts, cls, source):
    """A transforming double-faced card (`TransformingDoubleFacedCard`): the front is the card, the back what it
    transforms into (`transform_back`); Java lists the front's abilities (its spell ability first), then the back's"""
    java_abilities = facts[card_name]
    t = Translator(declared_filters(source, subtypes), card_conditions(source), subtypes, card_values(source))
    t.source, t.card_name = source, card_name
    front, back = {'name': card_name}, {}
    added = [[], []]
    types = lambda g: [x.strip().split('.')[-1] for x in g.split(',') if x.strip()]
    subs = lambda g: [subtypes[x.strip().split('.')[-1]] for x in g.split(',') if x.strip()]
    sup = r'(?:new SuperType\[\]\{([^}]*)\},)?'
    for st in statements(constructor_body(source, cls)):
        m = re.fullmatch(r'super\(ownerId,setInfo,' + sup + r'new CardType\[\]\{([^}]*)\},new SubType\[\]\{([^}]*)\},"(.*?)",'
                         r'"(.*?)",' + sup + r'new CardType\[\]\{([^}]*)\},new SubType\[\]\{([^}]*)\},"([WUBRG]*)"\)', st)
        if m:
            for face, (su, ty, sb) in ((front, m.group(1, 2, 3)), (back, m.group(6, 7, 8))):
                face['types'] = types(ty)
                face['subtypes'] = subs(sb)
                if su and types(su):
                    face['supertypes'] = types(su)
            front['cost'] = m.group(4)
            back['name'] = m.group(5)
            # a transformed permanent's mana value is its front's
            back['cost'] = m.group(4)
            back['colors'] = list(m.group(9))
            continue
        m = re.fullmatch(r'this\.getLeftHalfCard\(\)\.setStartingDefense\((\d+)\)', st)
        if m:
            front['defense'] = int(m.group(1))
            continue
        # a back face's color indicator (Hades, Sorcerer of Eld is blue and black)
        m = re.fullmatch(r'this\.getRightHalfCard\(\)\.getColor\(\)\.set(White|Blue|Black|Red|Green)\(true\)', st)
        if m:
            letter = COLOR_LETTERS[m.group(1)]
            back['colors'] = [c for c in 'WUBRG' if c in back.get('colors', []) or c == letter]
            continue
        # a face's supertype added (Matzalantli's legendary back)
        m = re.fullmatch(r'this\.get(Left|Right)HalfCard\(\)\.addSuperType\(SuperType\.(\w+)\)', st)
        if m:
            face = back if m.group(1) == 'Right' else front
            if m.group(2) not in face.setdefault('supertypes', []):
                face['supertypes'].append(m.group(2))
            continue
        m = re.fullmatch(r'this\.get(Left|Right)HalfCard\(\)\.setPT\((-?\d+),(-?\d+)\)', st)
        if m:
            face = back if m.group(1) == 'Right' else front
            face['power'], face['toughness'] = int(m.group(2)), int(m.group(3))
            continue
        # a sorcery or Aura front (Esper Origins, Journey to Eternity): its spell's effects and targets
        # (or an Aura back's, cast with disturb: Ancestor's Embrace's "enchant creature")
        m = re.fullmatch(r'this\.get(Left|Right)HalfCard\(\)\.(getSpellAbility\(\)\.add(?:Effect|Target)\(.*\))', st)
        if m:
            face = back if m.group(1) == 'Right' else front
            face.setdefault('spell', {'effects': [], 'targets': [],
                                      'rule': '' if face is back else java_abilities[0].get('rule', '')})
            modes = []
            card_statement(t, 'this.' + m.group(2), face, [], face['spell'], modes, subtypes)
            if modes:
                raise Unsupported('transforming double-faced card statement ' + st)
            continue
        m = re.fullmatch(r'this\.get(Left|Right)HalfCard\(\)\.setStartingLoyalty\((\d+)\)', st)
        if m:
            (back if m.group(1) == 'Right' else front)['loyalty'] = int(m.group(2))
            continue
        m = re.fullmatch(r'this\.get(Left|Right)HalfCard\(\)\.(addAbility\(.*\))', st)
        if m:
            # (a face given as the card: `new FlashbackAbility(this.getLeftHalfCard(), …)`)
            body = m.group(2).replace('this.getLeftHalfCard()', 'this').replace('this.getRightHalfCard()', 'this')
            into = added[m.group(1) == 'Right']
            before = len(into)
            if not ability_statement(t, 'this.' + body, into):
                raise Unsupported('transforming double-faced card statement ' + st)
            # disturb copies the back's spell ability as it is when it's made (Twinblade Geist's comes before its
            # back's "enchant creature" target, so its Twinblade Invocation is cast with no target)
            for a in into[before:]:
                if a.get('class') == 'DisturbAbility':
                    a['back_targets'] = len(back.get('spell', {}).get('targets', []))
                    a['back_effects'] = len(back.get('spell', {}).get('effects', []))
            continue
        # a watcher is the engine's own bookkeeping
        if re.fullmatch(r'\w+\.addWatcher\(new \w+Watcher\((?:true|false)?\)\)', st):
            continue
        if re.fullmatch(r'(?:this\.get(?:Left|Right)HalfCard\(\)\.getSpellAbility\(\)|\w+)\.setIdentifier\(MageIdentifier\.\w+\)', st):
            continue
        # a Saga front: its lore counter and chapters are the front's abilities
        saga = re.search(r'new SagaAbility\((?:this\.)?get(Left|Right)HalfCard\(\)\)|\.addChapterEffect\((?:this\.)?get(Left|Right)HalfCard\(\),', st)
        side = added[(saga.group(1) or saga.group(2)) == 'Right'] if saga else []
        if not ability_statement(t, st, side):
            raise Unsupported('transforming double-faced card statement ' + st)
    if 'types' not in front or not java_abilities or java_abilities[0]['class'] not in ('SpellAbility', 'PlayLandAbility'):
        raise Unsupported('transforming double-faced card without its faces')
    split = 1 + len(added[0])
    front['abilities'] = in_java_order(java_abilities[:split], added[0])
    back['abilities'] = in_java_order(java_abilities[split:], added[1])
    for a in front['abilities']:
        if a.get('class') == 'DisturbAbility' and 'back_targets' in a:
            if (a['back_targets'], a['back_effects']) == (len(back.get('spell', {}).get('targets', [])),
                                                          len(back.get('spell', {}).get('effects', []))):
                del a['back_targets'], a['back_effects']
            # an Aura back without its target (Twinblade Invocation): Java casts it and, as it resolves, puts the
            # game back to before the cast, which the engine doesn't do
            elif 'Aura' in back.get('subtypes', []):
                raise Unsupported("disturb made before its Aura back's target")
    front['transform_back'] = back
    return front


def modal_double_faced(card_name, subtypes, facts, cls, source):
    """A modal double-faced card: a land front with a land back (the pathways), a spell or creature front with a land
    back (the Zendikar Rising spell lands), or two faces that are each cast (Kaldheim's gods, the Strixhaven deans).
    Each face is a card of its own; the card's abilities are the front's, then the back's (from its play-land or its
    second spell ability on)"""
    java_abilities = facts[card_name]
    t = Translator(declared_filters(source, subtypes), card_conditions(source), subtypes, card_values(source))
    t.source, t.card_name = source, card_name
    t.filter_texts = {m.group(1): m.group(2) for m in re.finditer(r'\bFilter\w* (\w+)\s*=\s*new Filter\w*(?:<>)?\("((?:[^"\\]|\\.)*)"', source)}
    t.source = source
    faces = [{'name': card_name}, {}]
    added = [[], []]
    spells = [{'effects': [], 'targets': []}, {'effects': [], 'targets': []}]
    modes = [[], []]
    types = lambda g: [x.strip().split('.')[-1] for x in g.split(',') if x.strip()]
    sup = r'(?:new SuperType\[\]\{([^}]*)\},)?'
    errors = []

    def one(st):
        m = re.fullmatch(r'super\(ownerId,setInfo,' + sup + r'new CardType\[\]\{([^}]*)\},new SubType\[\]\{([^}]*)\},"(.*?)","(.*?)",'
                         + sup + r'new CardType\[\]\{([^}]*)\},new SubType\[\]\{([^}]*)\},"(.*?)"\)', st)
        if m:
            faces[1]['name'] = m.group(5)
            for face, (su, ty, sb, cost) in ((faces[0], m.group(1, 2, 3, 4)), (faces[1], m.group(6, 7, 8, 9))):
                face['types'], face['cost'] = types(ty), cost
                if su and types(su):
                    face['supertypes'] = types(su)
                for x in types(sb):
                    if x not in subtypes:
                        raise Unsupported('subtype ' + x)
                    face.setdefault('subtypes', []).append(subtypes[x])
            if (faces[0]['types'] == ['LAND']) != (faces[0]['cost'] == '') or (faces[1]['types'] == ['LAND']) != (faces[1]['cost'] == '') \
                    or (faces[0]['types'] == ['LAND'] and faces[1]['types'] != ['LAND']):
                raise Unsupported('modal double-faced card faces')
            return
        m = re.fullmatch(r'this\.get(Left|Right)HalfCard\(\)\.setPT\((?:new MageInt\()?(-?\d+)\)?,(?:new MageInt\()?(-?\d+)\)?\)', st)
        if m:
            face = faces[m.group(1) == 'Right']
            face['power'], face['toughness'] = int(m.group(2)), int(m.group(3))
            return
        # a planeswalker face's loyalty (Rowan, Scholar of Sparks and Will, Scholar of Frost)
        m = re.fullmatch(r'this\.get(Left|Right)HalfCard\(\)\.setStartingLoyalty\((\d+)\)', st)
        if m:
            faces[m.group(1) == 'Right']['loyalty'] = int(m.group(2))
            return
        # a face's spell: its effects, targets and modes
        m = re.fullmatch(r'this\.get(Left|Right)HalfCard\(\)\.(getSpellAbility\(\)\..*)', st)
        if m:
            k = m.group(1) == 'Right'
            card_statement(t, 'this.' + m.group(2), faces[k], [], spells[k], modes[k], subtypes)
            return
        m = re.fullmatch(r'this\.get(Left|Right)HalfCard\(\)\.(addAbility\(.*\))', st)
        if m and ability_statement(t, 'this.' + m.group(2).replace('this.getLeftHalfCard()', 'this').replace('this.getRightHalfCard()', 'this'),
                                   added[m.group(1) == 'Right']):
            return
        if ability_statement(t, st, added[0]):
            return
        raise Unsupported('modal double-faced card statement ' + st)

    for st in statements(constructor_body(source, cls)):
        if ALL_ERRORS:
            try:
                one(st)
            except Unsupported as e:
                errors.append(str(e))
            continue
        one(st)
    if errors:
        raise Unsupported(' ;; '.join(errors))
    if 'types' not in faces[0]:
        raise Unsupported('modal double-faced card without its faces')
    if faces[1]['types'] == ['LAND']:
        split = [i for i, f in enumerate(java_abilities) if f['class'] == 'PlayLandAbility']
        if faces[0]['types'] != ['LAND']:
            split = [0] + split
    else:
        split = [i for i, f in enumerate(java_abilities) if f['class'] == 'SpellAbility']
    if len(split) != 2:
        raise Unsupported('modal double-faced card abilities')
    for k, face in enumerate(faces):
        if face['types'] == ['LAND']:
            continue
        if java_abilities[split[k] if k else 0]['class'] != 'SpellAbility':
            raise Unsupported('modal double-faced card without its spell')
        rule = java_abilities[split[k] if k else 0].get('rule', '')
        spell = spells[k]
        if modes[k]:
            # "choose one": the spell ability's own effects and targets are its first mode (as `translate` does)
            first = {'effects': spell['effects'], 'targets': spell['targets']}
            if 'first_mode_cost' in spell:
                first['cost'] = spell['first_mode_cost']
            face['spell'] = {'modes': [first] + modes[k], 'rule': rule}
            for key in ('min_modes', 'max_modes', 'more_modes', 'costs'):
                if key in spell:
                    face['spell'][key] = spell[key]
        elif spell['effects'] or spell['targets'] or spell.get('costs'):
            face['spell'] = dict(spell, rule=rule)
        if 'spell' in face:
            fill_when_you_do(face['spell'], rule)
    faces[0]['abilities'] = in_java_order(java_abilities[:split[1]], added[0])
    faces[1]['abilities'] = in_java_order(java_abilities[split[1]:], added[1])
    faces[0]['back'] = faces[1]
    return faces[0]


def card_statement(t, st, card, added, spell, modes, subtypes):
    """One statement of a card's constructor"""
    st = re.sub(r'^(subtype|supertype|power|toughness)\b', r'this.\1', st)
    # (`this. toughness = …`: Charforger's stray space)
    st = re.sub(r'^this\.\s+', 'this.', st)
    # `addSubType(SubType.X)` adds to the same list (Faerie Mastermind)
    st = re.sub(r'^(?:this\.)?addSubType\((.*)\)$', r'this.subtype.add(\1)', st)
    if True:
        m = re.fullmatch(r'super\(ownerId,setInfo,new CardType\[\]\{([^}]*)\},(".*?"|null)\)', st)
        if m:
            card['types'] = [x.strip().split('.')[-1] for x in m.group(1).split(',') if x.strip()]
            card['cost'] = '' if m.group(2) == 'null' else m.group(2)[1:-1]
            return
        m = re.fullmatch(r'this\.subtype\.add\((.*)\)', st)
        if m:
            for x in split_args(m.group(1)):
                key = x.split('.')[-1]
                if key not in subtypes:
                    raise Unsupported('subtype ' + x)
                card.setdefault('subtypes', []).append(subtypes[key])
            return
        # a cost's rule text (`cost.setText(…)`) is display
        m = re.fullmatch(r'(\w+)\.setText\(.*\)', st, re.S)
        if m and isinstance(t.vars.get(m.group(1)), dict) and t.vars[m.group(1)].get('class', '').endswith('Cost'):
            return
        # an array of abilities a token copy gains (`Ability[] extra = new Ability[2]; extra[0] = …`), read where
        # `addAdditionalAbilities(extra)` names it
        m = re.fullmatch(r'Ability\[\](\w+)=new Ability\[(\d+)\]', st)
        if m:
            t.arrays = getattr(t, 'arrays', {})
            t.arrays[m.group(1)] = [None] * int(m.group(2))
            return
        m = re.fullmatch(r'(\w+)\[(\d+)\]=(.*)', st, re.S)
        if m and m.group(1) in getattr(t, 'arrays', {}) and int(m.group(2)) < len(t.arrays[m.group(1)]):
            t.arrays[m.group(1)][int(m.group(2))] = m.group(3)
            return
        # a setter on a local token copy effect (`effect.setBecomesArtifact(true)`): as if chained on its `new`
        m = re.fullmatch(r'(\w+)\.((?:set|with|add)\w+)\((.*)\)', st, re.S)
        if m and m.group(2) != 'setText' and re.match(r'new CreateTokenCopyTargetEffect\(',
                                                      getattr(t, 'sources', {}).get(m.group(1), '')):
            t.assign(m.group(1), t.sources[m.group(1)] + '.%s(%s)' % (m.group(2), m.group(3)))
            return
        m = re.fullmatch(r'this\.supertype\.add\((.*)\)', st)
        if m:
            card.setdefault('supertypes', []).extend(x.split('.')[-1] for x in split_args(m.group(1)))
            return
        m = re.fullmatch(r'this\.addSuperType\(SuperType\.(\w+)\)', st)
        if m:
            st_name = m.group(1)
            if st_name not in card.setdefault('supertypes', []):
                card['supertypes'].append(st_name)
            return
        # a meld card's colors (it has no mana cost to give them), or a card's whose cost has no colored symbols
        # (Sphinx of the Guildpact, "{7}" and all colors)
        m = re.fullmatch(r'this\.color\.set(White|Blue|Black|Red|Green)\(true\)', st)
        if m and (card.get('meld_card') or ('cost' in card and not re.search(r'[WUBRG]', card['cost']))):
            color = {'White': 'W', 'Blue': 'U', 'Black': 'B', 'Red': 'R', 'Green': 'G'}[m.group(1)]
            card['colors'] = [c for c in 'WUBRG' if c in card.get('colors', []) + [color]]
            return
        # a meld card's partner (`meldsWithClazz`, which `MeldEffect` checks) and what they meld into (display only)
        m = re.fullmatch(r'this\.melds(With|To)Clazz=mage\.cards\.\w\.(\w+)\.class', st)
        if m:
            if m.group(1) == 'With':
                named = [n for n in FACTS if class_name(n) == m.group(2)]
                if len(named) != 1:
                    raise Unsupported('melds with ' + m.group(2))
                card['melds_with'] = named[0]
            return
        m = re.fullmatch(r'this\.setStartingLoyalty\((\d+)\)', st)
        if m:
            card['loyalty'] = int(m.group(1))
            return
        # changeling: every creature type, in every zone
        if re.fullmatch(r'this\.addAbility\(new ChangelingAbility\((?:true)?\)\)', st):
            card['all_creature_types'] = True
            added.append({'class': 'ChangelingAbility'})
            return
        # devoid: the card has no colors
        if re.fullmatch(r'this\.addAbility\(new DevoidAbility\(this\.color\)\)', st):
            card['colors'] = []
            added.append({'class': 'DevoidAbility'})
            return
        # a color its mana cost already gives (Diregraf Ghoul's `color.setBlack(true)`)
        m = re.fullmatch(r'this\.color\.set(White|Blue|Black|Red|Green)\(true\)', st)
        if m and COLOR_LETTERS[m.group(1)] in card.get('cost', ''):
            return
        # the frame's colors are only the card's look
        if re.fullmatch(r'this\.frameColor=new ObjectColor\("[WUBRG]*"\)', st):
            return
        m = re.fullmatch(r'this\.(power|toughness)=new MageInt\((-?\d+)\)', st)
        if m:
            card[m.group(1)] = int(m.group(2))
            return
        # support N on an instant or sorcery kept in a variable (Nissa's Judgment): `SupportEffect`'s constructor
        # adds the spell's "up to N target creatures" as it's made, before the targets the card adds after it
        m = re.fullmatch(r'(?:final )?(?:\w+ )?(\w+)=new SupportEffect\(this,(\d+),false\)', st)
        if m and set(card.get('types', [])) & {'INSTANT', 'SORCERY'}:
            t.vars[m.group(1)] = {'class': 'AddCountersTargetEffect', 'counter': {'name': '+1/+1', 'amount': 1}}
            spell['targets'].append({'class': 'TargetPermanent', 'filter': [CREATURE], 'min': 0, 'max': int(m.group(2))})
            return
        before = len(added)
        if ability_statement(t, st, added):
            # sneak and awaken copy the spell ability as it is when they're made: what the card adds to it after
            # isn't theirs (Leonardo's Technique's sneak has no effects or targets)
            for a in added[before:]:
                if a.get('class') in ('SneakAbility', 'AwakenAbility', 'WebSlingingAbility'):
                    a['spell_effects'], a['spell_targets'] = len(spell['effects']), len(spell['targets'])
                    a['modes'] = len(modes)
            return
        st = re.sub(r'^getSpellAbility\(\)', 'this.getSpellAbility()', st)
        # hints and flavor words are display; a watcher is the engine's own bookkeeping
        while (m := re.match(r'this\.getSpellAbility\(\)\.(?:addHint|addWatcher|withFirstModeFlavorWord|setAbilityWord)\(', st)):
            depth, q, esc, end = 0, False, False, -1
            for i in range(m.end() - 1, len(st)):
                c = st[i]
                if esc:
                    esc = False
                elif q and c == '\\':
                    esc = True
                elif c == '"':
                    q = not q
                elif q:
                    continue
                elif c == '(':
                    depth += 1
                elif c == ')':
                    depth -= 1
                    if depth == 0:
                        end = i + 1
                        break
            if end == -1:
                break
            if end == len(st):
                return
            if st[end] != '.':
                break
            st = 'this.getSpellAbility()' + st[end:]
        st = re.sub(r'^this\.getSpellAbility\(\)\.get(Effect|Target)s\(\)\.add\(', r'this.getSpellAbility().add\1(', st)
        # support N on an instant or sorcery: a +1/+1 counter on each of up to N target creatures (`SupportEffect`
        # adds the spell's target as it's made)
        m = re.fullmatch(r'this\.getSpellAbility\(\)\.addEffect\(new SupportEffect\(this,(\d+),(true|false)\)\)', st)
        if m and set(card.get('types', [])) & {'INSTANT', 'SORCERY'}:
            spell['effects'].append({'class': 'AddCountersTargetEffect', 'counter': {'name': '+1/+1', 'amount': 1}})
            spell['targets'].append({'class': 'TargetPermanent', 'filter': [CREATURE], 'min': 0, 'max': int(m.group(1))})
            return
        # Ice Out: {1} less if it's bargained (the text, then its cost adjuster); Hamlet Glutton and Johann's Stopgap:
        # {2} less
        if re.fullmatch(r'this\.getSpellAbility\(\)\.addEffect\(new InfoEffect\("this spell costs \{[12]\} less to cast if it\'s bargained"\)\)', st):
            return
        m = re.fullmatch(r'this\.getSpellAbility\(\)\.setCostAdjuster\((IceOut|HamletGlutton|JohannsStopgap)Adjuster\.instance\)', st)
        if m:
            bargain = [a for a in added if a.get('class') == 'BargainAbility']
            if len(bargain) != 1:
                raise Unsupported(m.group(1) + 'Adjuster without bargain')
            bargain[0]['discount'] = 1 if m.group(1) == 'IceOut' else 2
            return
        # deck-building rules (Hare Apparent) do nothing in a game
        if re.fullmatch(r'this\.getSpellAbility\(\)\.addEffect\(new InfoEffect\("a deck can have any number of cards named [^"]*"\)\)', st):
            return
        m = re.fullmatch(r'this\.getSpellAbility\(\)\.addEffect\((.*)\)', st)
        if m:
            spell['effects'].extend(t.expand_effects(m.group(1)))
            return
        m = re.fullmatch(r'this\.getSpellAbility\(\)\.withFirstModeCost\((.*)\)', st)
        if m:
            spell['first_mode_cost'] = mode_cost(m.group(1))
            return
        m = re.fullmatch(r'this\.getSpellAbility\(\)\.addMode\((.*)\)', st)
        if m:
            modes.append(mode_expr(t, m.group(1)))
            return
        m = re.fullmatch(r'this\.getSpellAbility\(\)\.getModes\(\)\.set(Min|Max)Modes\((\d+|Integer\.MAX_VALUE)\)', st)
        if m:
            val = 99 if m.group(2) == 'Integer.MAX_VALUE' else int(m.group(2))
            spell['min_modes' if m.group(1) == 'Min' else 'max_modes'] = val
            return
        m = re.fullmatch(r'this\.getSpellAbility\(\)\.getModes\(\)\.setMaxPawPrints\((\d+)\)', st)
        if m:
            spell['max_paw_prints'] = int(m.group(1))
            return
        m = re.fullmatch(r'this\.getSpellAbility\(\)\.getModes\(\)\.setMayChooseSameModeMoreThanOnce\((true|false)\)', st)
        if m:
            if m.group(1) == 'true':
                spell['repeat_modes'] = True
            return
        m = re.fullmatch(r'this\.getSpellAbility\(\)\.getModes\(\)\.getMode\(\)\.withPawPrintValue\((\d+)\)', st)
        if m:
            spell['first_mode_paw_print'] = int(m.group(1))
            return
        # the modes' texts (a "choose" text that only says what the min and max modes do, or what the more
        # condition does; a mode's flavor word; a spell's flavor word)
        if re.fullmatch(r'this\.getSpellAbility\(\)\.(?:withFlavorWord\("[^"]*"\)|getModes\(\)\.(?:setChooseText\((?:"[^"]*"\s*\+?\s*)+\)|getMode\(\)\.withFlavorWord\("[^"]*"\)))', st):
            return
        # "choose one. If <condition>, you may choose both (one or more) instead": up to `n` modes while it holds
        m = re.fullmatch(r'this\.getSpellAbility\(\)\.getModes\(\)\.setMoreCondition\((\d+),(.*)\)', st)
        if m:
            spell['more_modes'] = (int(m.group(1)), t.value('condition', m.group(2).strip()))
            return
        m = re.fullmatch(r'this\.getSpellAbility\(\)\.addCost\((.*)\)', st)
        if m:
            spell.setdefault('costs', []).append(t.cost(m.group(1)))
            return
        m = re.fullmatch(r'this\.getSpellAbility\(\)\.addTarget\((.*)\)', st)
        if m:
            spell['targets'].append(t.target(m.group(1)))
            return
        # a card's own target adjuster with a target handler (`Handler::target` named `Outer.XAdjuster`): its base
        # target, with the handler as a predicate, in place of the spell's targets
        m = re.fullmatch(r'this\.getSpellAbility\(\)\.setTargetAdjuster\(new ForEachPlayerTargetsAdjuster\((true|false),(true|false)\)\)', st)
        if m and len(spell.get('targets', [])) == 1:
            owner_pred = 'owner' if m.group(1) == 'true' else 'controller'
            whos = ['opponent'] if m.group(2) == 'true' else ['you', 'opponent']
            bp = spell['targets'][0]
            spell['targets'] = [dict(bp, filter=[dict(p) for p in bp.get('filter', [])] + [{'p': owner_pred, 'who': who}])
                                for who in whos]
            if len(whos) == 2:
                wrap_cls = {'ReturnFromGraveyardToBattlefieldTargetEffect', 'AddCardSubTypeTargetEffect',
                            'DestroyTargetEffect', 'ExileUntilSourceLeavesEffect', 'GainControlTargetEffect',
                            'UntapTargetEffect', 'GainAbilityTargetEffect', 'TapTargetEffect', 'GoadTargetEffect'}
                spell['effects'] = [{'class': 'EachTargetEffect', 'effect': e} if e.get('class') in wrap_cls else e
                                    for e in spell.get('effects', [])]
            return
        m = re.fullmatch(r'this\.getSpellAbility\(\)\.setTargetAdjuster\((?:(\w+)\.instance|new (\w+)\(\))\)', st)
        if m and card_handlers.own_kind(t, m.group(1) or m.group(2)) == 'target' \
                and (adj := card_handlers.target(t, m.group(1) or m.group(2), [])) is not None:
            spell['targets'] = [adj]
            return
        # kicked, the spell's target is another (`ConditionalTargetAdjuster(KickedCondition.ONCE, blueprint, kicked)`)
        m = re.fullmatch(r'this\.getSpellAbility\(\)\.setTargetAdjuster\(new ConditionalTargetAdjuster\((?:KickedCondition\.)?ONCE,(.*)\)\)', st)
        if m and len(a := split_args(m.group(1))) in (1, 2) and a[0].strip() not in ('true', 'false'):
            if len(a) == 1 and len(spell['targets']) <= 1:
                spell['kicked_targets'] = ([dict(x) for x in spell['targets']], [t.target(a[0])])
                return
            if len(a) == 2:
                spell['kicked_targets'] = ([t.target(a[0])], [t.target(a[1])])
                return
        m = re.fullmatch(r'this\.getSpellAbility\(\)\.setTargetAdjuster\(new ConditionalTargetAdjuster\(GiftWasPromisedCondition\.TRUE,(.*)\)\)', st)
        if m and len(a := split_args(m.group(1))) == 2 and a[0].strip() not in ('true', 'false'):
            spell['gift_targets'] = ([t.target(a[0])], [t.target(a[1])])
            return
        # the other forms: (condition, replacement) replaces the spell's first target; (condition, keep, replacement)
        # adds the replacement, keeping it when `keep`; (condition, blueprint, replacement) as above. Conditions read
        # as kicked (kicker, teamwork, bargain, blight) or a promised gift.
        m = re.fullmatch(r'this\.getSpellAbility\(\)\.setTargetAdjuster\(new ConditionalTargetAdjuster\((\w+\.\w+),(.*)\)\)', st)
        key = None
        if m:
            key = 'gift_targets' if m.group(1) == 'GiftWasPromisedCondition.TRUE' else \
                'kicked_targets' if CONDITIONS.get(m.group(1)) == {'c': 'kicked'} else None
        if key and not spell.get(key) and len(spell['targets']) <= 1:
            a = [x.strip() for x in split_args(m.group(2))]
            blueprint = [dict(x) for x in spell['targets'][:1]]
            if len(a) == 1:
                spell[key] = (blueprint, [t.target(a[0])])
                return
            if len(a) == 2 and a[0] in ('true', 'false'):
                spell[key] = (blueprint, (blueprint if a[0] == 'true' else []) + [t.target(a[1])])
                return
            if len(a) == 2:
                spell[key] = ([t.target(a[0])], [t.target(a[1])])
                return
        # Shatterskull Smashing: X divided among up to two creatures and/or planeswalkers, twice X if X is 6 or more
        # (its adjuster's amount is a value handler)
        if st == 'this.getSpellAbility().setTargetAdjuster(ShatterskullSmashingAdjuster.instance)' and not spell['targets'] \
                and (amount := card_handlers.value(t, 'ShatterskullSmashingAdjuster.instance')) is not None:
            spell['targets'].append({'class': 'TargetPermanent', 'filter': [{'p': 'or', 'xs': [CREATURE, type_pred('PLANESWALKER')]}],
                                     'min': 0, 'max': 2, 'distribute': amount})
            return
        # Agadeem's Awakening: any number of target creature cards from your graveyard that each have a different
        # mana value X or less (`AgadeemsAwakeningTarget`)
        if st == 'this.getSpellAbility().setTargetAdjuster(AgadeemsAwakeningAdjuster.instance)' and not spell['targets']:
            spell['targets'].append({'class': 'TargetCardInGraveyard', 'filter': [
                {'p': 'owner', 'who': 'you'}, CREATURE, {'p': 'mana_value_x', 'cmp': 'OR_LESS'},
                {'p': 'mana_value_unlike_chosen'}], 'min': 0, 'max': 2 ** 31 - 1})
            return
        # Heliod's Intervention: its destroy mode takes X target artifacts and/or enchantments (the adjuster's
        # `TargetPermanent(X, …)`, for the mode with `DestroyTargetEffect` only)
        if st == 'this.getSpellAbility().setTargetAdjuster(HeliodsInterventionAdjuster.instance)' and not spell['targets'] \
                and len(spell.get('effects', [])) == 1 and spell['effects'][0].get('class') == 'DestroyTargetEffect':
            tg = t.target('new TargetPermanent(StaticFilters.FILTER_PERMANENT_ARTIFACT_OR_ENCHANTMENT)')
            tg['x_count'] = True
            spell['targets'].append(tg)
            return
        # "with power (toughness) X or less": the spell's last target
        m = re.fullmatch(r'this\.getSpellAbility\(\)\.setTargetAdjuster\(new (Power|Toughness)TargetAdjuster\(ComparisonType\.(OR_LESS|OR_GREATER|EQUAL_TO|FEWER_THAN)\)\)', st)
        if m and spell['targets'] and spell['targets'][-1].get('class') == 'TargetPermanent':
            spell['targets'][-1].setdefault('filter', []).append({'p': m.group(1).lower() + '_x', 'cmp': m.group(2)})
            return
        # "with mana value X or less": the spell's last target
        # Kozilek's Command: its creature target's mana value is at most X, its graveyard target up to X cards
        if st == 'this.getSpellAbility().setTargetAdjuster(KozileksCommandAdjuster.instance)':
            for mode in [spell] + modes:
                for tg in mode.get('targets', []):
                    if tg['class'] == 'TargetPermanent':
                        tg.setdefault('filter', []).append({'p': 'mana_value_x', 'cmp': 'OR_LESS'})
                    if tg['class'] == 'TargetCardInGraveyard':
                        tg['max_x'] = True
            return
        m = re.fullmatch(r'this\.getSpellAbility\(\)\.setTargetAdjuster\(new XManaValueTargetAdjuster\((?:ComparisonType\.(OR_LESS|EQUAL_TO|FEWER_THAN))?\)\)', st)
        if m and spell['targets']:
            spell['targets'] = [spell['targets'][-1]]
            spell['targets'][0].setdefault('filter', []).append({'p': 'mana_value_x', 'cmp': m.group(1) or 'EQUAL_TO'})
            return
        # "X target creatures": the spell's permanent target takes X targets (up to X when it may choose none)
        if st == 'this.getSpellAbility().setTargetAdjuster(new XTargetsCountAdjuster())' and spell['targets'] \
                and spell['targets'][-1].get('class') in ('TargetPermanent', 'TargetAnyTarget', 'TargetCardInGraveyard') \
                and not {'distribute', 'max_x', 'single'} & set(spell['targets'][-1]):
            spell['targets'][-1]['x_count'] = True
            return
        # "that many target creatures" (`TargetsCountAdjuster(value)`) on the spell's one target
        m = re.fullmatch(r'this\.getSpellAbility\(\)\.setTargetAdjuster\(new TargetsCountAdjuster\((.*)\)\)', st)
        if m and len(spell['targets']) == 1 and not modes \
                and spell['targets'][0].get('class') in ('TargetPermanent', 'TargetAnyTarget', 'TargetCardInGraveyard') \
                and not {'distribute', 'max_x', 'single', 'x_count'} & set(spell['targets'][0]):
            spell['targets'][0]['count'] = t.amount(m.group(1))
            return
        # "for each opponent, up to one target … that player controls": in a duel, one target an opponent controls
        if st == 'this.getSpellAbility().setTargetAdjuster(new ForEachPlayerTargetsAdjuster(false,true))' \
                and len(spell['targets']) == 1 and not modes and spell['targets'][0].get('class') == 'TargetPermanent':
            spell['targets'][0]['filter'] = [dict(p) for p in spell['targets'][0]['filter']] + [dict(OPPONENT)]
            return
        # "you may exile any number of <filter> from your hand. This spell costs {2} less for each": its info static,
        # and the adjuster
        m = re.fullmatch(r'ExileCardsFromHandAdjuster\.addAdjusterAndMessage\(this,(\w+)\)', st)
        if m:
            added.append({'class': 'ExileCardsFromHandAdjusterAbility', 'java': 'SimpleStaticAbility',
                          'filter': t.filter(m.group(1))})
            return
        # overload: the spell's target and effects, and a second spell ability for the overload cost whose effects
        # apply to each permanent the target could have chosen (`OverloadedEffect`, no targets)
        m = re.fullmatch(r'OverloadAbility\.implementOverloadAbility\(this,(.*)\)', st)
        if m and len(a := split_args(m.group(1))) >= 3:
            target = t.target(a[1])
            if target.get('class') == 'TargetPlayer' and set(target) <= {'class', 'min', 'max'}:
                effs = [t.effect(e) for e in a[2:]]
                if all(e.get('class') == 'DiscardTargetEffect' and isinstance(e.get('amount'), int) for e in effs):
                    spell['effects'].extend(effs)
                    spell['targets'].append(target)
                    each = [{'class': 'DiscardEachPlayerEffect', 'amount': e['amount'], 'who': 'any'} for e in effs]
                    added.append({'class': 'OverloadAbility', 'java': 'OverloadAbility', 'cost': t.cost(a[0])['cost'],
                                  'effects': each})
                    return
            if target.get('class') != 'TargetPermanent' or set(target) - {'class', 'filter'}:
                raise Unsupported('statement ' + st)
            each = []
            for e in a[2:]:
                effect = t.effect(e)
                spell['effects'].append(effect)
                each.append(overloaded(effect, target['filter'], st))
            spell['targets'].append(target)
            added.append({'class': 'OverloadAbility', 'java': 'OverloadAbility', 'cost': t.cost(a[0])['cost'],
                          'effects': each})
            return
        # an effect's outcome only steers the Java AI; rule visibility only hides reminder text; appendToRule only adds text
        if re.fullmatch(r'\w+\.setOutcome\(Outcome\.\w+\)', st):
            return
        if re.fullmatch(r'\w+\.setRuleVisible\((?:true|false)\)', st):
            return
        if re.fullmatch(r'this\.getSpellAbility\(\)\.appendToRule\(".*"\)', st):
            return
        if re.fullmatch(r'(?:this\.getSpellAbility\(\)|\w+)\.setIdentifier\(MageIdentifier\.\w+\)', st):
            return
        raise Unsupported('statement ' + st)



def copies_abilities(ability):
    """A trigger pointing at an activated ability: its `CopyStackObjectEffect` (`CopyTargetSpellEffect`) copies that
    ability (`abilities`), wherever it is among the effects (`DoIfCostPaid`'s)"""
    def walk(x):
        if isinstance(x, dict):
            if x.get('class') == 'CopyTargetSpellEffect':
                x['abilities'] = True
            for v in x.values():
                walk(v)
        elif isinstance(x, list):
            for v in x:
                walk(v)
    walk(ability.get('effects', []))
    return ability


def static_type_changes(card):
    """`AddCardTypeSourceEffect` for as long as the source stays is a resolving effect only: the engine changes the
    permanent as it resolves, and no static ability makes "it's an artifact creature as long as …" yet"""
    def walk(x, static):
        if isinstance(x, dict):
            static = static or x.get('class') == 'SimpleStaticAbility'
            # a Vehicle that's an artifact creature as long as a condition holds (War Balloon, Midnight Mangler): its
            # printed power and toughness, kept types, as a station level's creature effect is
            e = x.get('effect')
            if static and x.get('class') == 'ConditionalContinuousEffect' and isinstance(e, dict) \
                    and e.get('class') == 'AddCardTypeSourceEffect' and e.get('duration') == 'WhileOnBattlefield' \
                    and sorted(e.get('types', [])) == ['ARTIFACT', 'CREATURE'] and 'Vehicle' in card.get('subtypes', []) \
                    and isinstance(card.get('power'), int) and isinstance(card.get('toughness'), int):
                x['effect'] = {'class': 'BecomesCreatureSourceEffect', 'retain': True, 'duration': 'WhileOnBattlefield',
                               'token': {'name': '', 'types': ['CREATURE'], 'subtypes': [], 'colors': [],
                                         'power': card['power'], 'toughness': card['toughness'], 'abilities': []}}
            if static and x.get('class') == 'AddCardTypeSourceEffect' and x.get('duration') == 'WhileOnBattlefield':
                raise Unsupported('static AddCardTypeSourceEffect')
            for v in x.values():
                walk(v, static)
        elif isinstance(x, list):
            for v in x:
                walk(v, static)
    walk(card, False)


def overloaded(effect, filter, st):
    """An overloaded spell's effect: the target one applied to each permanent of the target's filter"""
    cls = effect['class']
    if cls == 'DestroyTargetEffect' and set(effect) == {'class'}:
        return {'class': 'DestroyAllEffect', 'filter': filter}
    if cls == 'ReturnToHandTargetEffect' and set(effect) == {'class'}:
        return {'class': 'ReturnToHandFromBattlefieldAllEffect', 'filter': filter}
    if cls == 'DamageTargetEffect' and set(effect) == {'class', 'amount'}:
        return {'class': 'DamageAllEffect', 'amount': effect['amount'], 'filter': filter}
    # any other: the target effect once, its targets every permanent the target could choose (`OverloadedEffect`)
    if (cls.endswith('TargetEffect') and cls not in OVERLOAD_NOT) or cls == 'CardEffect':
        return {'class': 'OverloadedEffect', 'effect': effect, 'filter': filter}
    raise Unsupported('statement ' + st)


# target effects that don't act on each of their first target's objects
OVERLOAD_NOT = {'FightTargetsEffect', 'DamageWithPowerFromOneToAnotherTargetEffect'}


def mode_expr(t, arg):
    """`new Mode(effect).addEffect(effect).addTarget(target)` or a `Mode` variable -> {effects, targets}"""
    arg = arg.strip()
    chained, more = [], []
    # spree and tiered: the mode's additional cost (a flavor word is only text)
    # (and a mode's tag, which only names it)
    while (n := re.fullmatch(r'(.*)\.(?:withFlavorWord|setModeTag)\("[^"]*"\)', arg, re.S)):
        arg = n.group(1).strip()
    cost = None
    paw_print = None
    if (n := re.fullmatch(r'(.*)\.withPawPrintValue\((\d+)\)', arg, re.S)):
        arg, paw_print = n.group(1).strip(), int(n.group(2))
    if (n := re.fullmatch(r'(.*)\.withCost\((.*)\)', arg, re.S)) and split_args(n.group(2)) == [n.group(2).strip()]:
        arg, cost = n.group(1).strip(), mode_cost(n.group(2))
    while True:
        n = re.fullmatch(r'(new Mode\(.*\))\s*\.add(Target|Effect)\((.*)\)', arg, re.S)
        # (the mode's own `addEffect`, not one inside its effect: Lord Skitter's Butcher's
        # `new Mode(new DoIfCostPaid(…).addEffect(…))`)
        if not n or split_args(n.group(3)) != [n.group(3).strip()] or not closed(n.group(1)):
            break
        arg = n.group(1)
        if n.group(2) == 'Target':
            chained = [t.target(n.group(3))] + chained
        else:
            more = [t.effect(n.group(3))] + more
    if arg in t.vars:
        mode = t.vars[arg]
    else:
        cls, args = t.new_expr(arg)
        if cls != 'Mode':
            raise Unsupported('mode ' + arg)
        mode = {'class': 'Mode', 'effects': [t.effect(a) for a in args], 'targets': []}
    out = {'effects': mode.get('effects', []) + more, 'targets': mode.get('targets', []) + chained}
    if cost:
        out['cost'] = cost
    if paw_print:
        out['paw_print'] = paw_print
    return out


def mode_cost(arg):
    """a spree mode's mana cost: `new GenericManaCost(n)` or `new ManaCostsImpl<>("{…}")`"""
    arg = arg.strip()
    if (m := re.fullmatch(r'new GenericManaCost\((\d+)\)', arg)):
        return '{' + m.group(1) + '}'
    if (m := re.fullmatch(r'new ManaCostsImpl<>\("((?:\{[^"]*\})+)"\)', arg)):
        return m.group(1)
    raise Unsupported('mode cost ' + arg)


CHAPTERS = {'I': 1, 'II': 2, 'III': 3, 'IV': 4, 'V': 5, 'VI': 6}


def ability_statement(t, st, added):
    # a watcher whose bookkeeping the engine keeps itself (`Game::watch` and the turn counters),
    # or a card-local watcher class whose card's own Rust handler tracks its state
    m = re.fullmatch(r'\w+\.addWatcher\(new (\w+Watcher)\((?:true|false)?\)\)', st)
    if m and (m.group(1) in KEPT_WATCHERS
              or re.search(r'\bclass ' + re.escape(m.group(1)) + r'\s+extends\s+Watcher\b', getattr(t, 'source', '') or '')):
        return True
    # `Condition condition = new …Condition(…)`: a local the abilities name
    # (typed as its own class too: Woodborn Behemoth's `PermanentsOnTheBattlefieldCondition c = …`)
    m = re.fullmatch(r'(?:final )?\w*Condition (\w+)=(new \w+Condition\(.*\)|\w+Condition\.\w+)', st, re.S)
    if m:
        t.conditions[m.group(1)] = m.group(2)
        return True
    # `ManaCostsImpl c = new ManaCostsImpl<>("{X}{G}")`, then X's least value set in a loop (Lair of the Hydra)
    m = re.fullmatch(r'ManaCostsImpl(?:<\w*>)? (\w+)=new ManaCostsImpl<>\(("[^"]*")\)', st)
    if m:
        t.vars[m.group(1)] = {'class': 'ManaCost', 'cost': m.group(2)[1:-1]}
        return True
    # `CardUtil.castStream(ability.getCosts(), VariableManaCost.class).forEach(cost -> cost.setMinX(n))` on an
    # activated ability already built (Gogo): its {X} is in `getManaCosts`, not `getCosts`, so nothing changes and X
    # can be announced as 0 (the effect then does nothing)
    m = re.fullmatch(r'CardUtil\.castStream\((\w+)\.getCosts\(\),VariableManaCost\.class\)\.forEach\(cost ->\s*cost\.setMinX\((\d+)\)\)', st)
    if m and t.vars.get(m.group(1), {}).get('class') == 'SimpleActivatedAbility':
        return True
    m = re.fullmatch(r'VariableCost (\w+)=(\w+)\.getManaCostsToPay\(\)\.getVariableCosts\(\)\.get\(0\)', st)
    if m and isinstance(t.vars.get(m.group(2)), dict):
        t.vars[m.group(1)] = {'variable_cost_of': m.group(2)}
        return True
    m = re.fullmatch(r'if\((\w+) instanceof VariableManaCost\)\{\(\(VariableManaCost\)\1\)\.setColorFilter\((\w+)\);\}(.*)', st, re.S)
    if m and (av := t.vars.get(m.group(1), {}).get('variable_cost_of')) and av in t.vars:
        cm = re.search(r'\b' + re.escape(m.group(2)) + r'\.set(White|Blue|Black|Red|Green)\(true\)',
                       getattr(t, 'source', '') or '')
        if cm:
            holder = t.vars[av]
            holder['cost'] = [
                ({'class': 'ColoredXCost', 'color': COLOR_LETTERS[cm.group(1)]}
                 if c == {'class': 'ManaCost', 'cost': '{X}'} else c)
                for c in holder.get('cost', [])
            ]
            rest = m.group(3).strip().rstrip(';')
            return ability_statement(t, rest, added) if rest else True
    m = re.fullmatch(r'for\(Object cost : (\w+)\)\{if\(cost instanceof VariableManaCost\)\{\(\(VariableManaCost\)cost\)\.setMinX\((\d+)\);\s*break;\}\}(.*)', st, re.S)
    if m and m.group(1) in t.vars:
        t.min_x = int(m.group(2))
        rest = m.group(3).strip().rstrip(';')
        return ability_statement(t, rest, added) if rest else True
    # `effect.addOtherwiseEffect(new X())` on a local `DoIfCostPaid`: done if it isn't paid (Egon, God of Death's
    # "If you can't, sacrifice {this} and draw a card")
    m = re.fullmatch(r'(\w+)\.addOtherwiseEffect\((new .*)\)', st, re.S)
    if m and isinstance(t.vars.get(m.group(1)), dict) and t.vars[m.group(1)].get('class') == 'DoIfCostPaid':
        t.vars[m.group(1)].setdefault('otherwise', []).append(t.effect(m.group(2)))
        return True
    """A constructor statement that builds or adds an ability (cards and tokens alike); False if it isn't one"""
    # a Saga: its lore counter as it enters (added to the card first), then a chapter ability per chapter
    # (`SagaAbility(this, maxChapter[, readAhead])`: read ahead enters with the lore counters chosen)
    m = re.fullmatch(r'SagaAbility (\w+)=new SagaAbility\((?:this|(?:this\.)?get(?:Left|Right)HalfCard\(\))(?:,SagaChapter\.CHAPTER_(\w+)(?:,(true|false))?)?\)', st)
    if m:
        t.vars[m.group(1)] = {'class': 'SagaAbility', 'java': 'SagaAbility', 'max': 0}
        if m.group(3) == 'true':
            added.append({'class': 'EntersBattlefieldAbility', 'java': 'EntersBattlefieldAbility',
                          'effects': [{'class': 'SagaReadAheadEffect', 'max': CHAPTERS[m.group(2)]}]})
            added.append({'class': 'ReadAheadAbility'})
            return True
        added.append({'class': 'EntersBattlefieldAbility', 'java': 'EntersBattlefieldAbility',
                      'effects': [{'class': 'AddCountersSourceEffect', 'counter': {'name': 'lore', 'amount': 1}}]})
        return True
    m = re.fullmatch(r'(\w+)\.addChapterEffect\((?:this|(?:this\.)?get(?:Left|Right)HalfCard\(\)),(.*)\)', st)
    if m and t.vars.get(m.group(1), {}).get('class') == 'SagaAbility':
        args = split_args(m.group(2))
        chapters = []
        while args and (c := re.fullmatch(r'(?:SagaChapter\.)?CHAPTER_(\w+)', args[0].strip())):
            chapters.append(CHAPTERS[c.group(1)])
            args = args[1:]
        if len(chapters) == 1:
            chapters.append(chapters[0])
        if len(chapters) != 2 or not args:
            raise Unsupported('statement ' + st)
        targets = []
        # `chapter -> { chapter.addEffect(…); chapter.addTarget(…); chapter.withFlavorWord("…"); }`: the chapter's
        # effects and targets (a flavor word is only its text)
        lam = re.fullmatch(r'(\w+)\s*->\s*\{(.*)\}', args[-1].strip(), re.S) if len(args) == 1 else None
        if lam:
            effects = []
            for part in split_statements(lam.group(2)):
                c = re.fullmatch(re.escape(lam.group(1)) + r'\.(addEffect|addTarget|withFlavorWord|addHint|setTargetAdjuster|getEffects)\((.*)\)', part.strip(), re.S)
                if not c or not balanced(part.strip()):
                    # allow ability.getEffects().setTargetPointer(new EachTargetPointer())
                    if re.fullmatch(re.escape(lam.group(1)) + r'\.getEffects\(\)\.setTargetPointer\(new EachTargetPointer\(\)\)', part.strip()):
                        each_ptr = True
                        continue
                    raise Unsupported('statement ' + st)
                if c.group(1) == 'addEffect':
                    effects.append(t.effect(c.group(2)))
                elif c.group(1) == 'addTarget':
                    targets.append(t.target(c.group(2)))
                elif c.group(1) == 'setTargetAdjuster':
                    am = re.fullmatch(r'new ForEachPlayerTargetsAdjuster\((true|false),(true|false)\)', c.group(2).strip())
                    if not am or len(targets) != 1:
                        raise Unsupported('statement ' + st)
                    owner_pred = 'owner' if am.group(1) == 'true' else 'controller'
                    whos = ['opponent'] if am.group(2) == 'true' else ['you', 'opponent']
                    bp = targets[0]
                    targets = [dict(bp, filter=[dict(p) for p in bp.get('filter', [])] + [{'p': owner_pred, 'who': who}])
                               for who in whos]
                    if len(whos) == 2:
                        wrap_cls = {'ReturnFromGraveyardToBattlefieldTargetEffect', 'AddCardSubTypeTargetEffect',
                                    'DestroyTargetEffect', 'ExileUntilSourceLeavesEffect', 'GainControlTargetEffect',
                                    'UntapTargetEffect', 'GainAbilityTargetEffect', 'TapTargetEffect', 'GoadTargetEffect'}
                        effects = [{'class': 'EachTargetEffect', 'effect': e} if e.get('class') in wrap_cls else e
                                   for e in effects]
            args = []
        if args and args[-1].strip().startswith('new Target'):
            targets = [t.target(args[-1])]
            args = args[:-1]
        # `new Effects(a, b)`, or an `Effects` local: each effect
        if len(args) == 1 and (e := re.fullmatch(r'new Effects\((.*)\)', args[0].strip(), re.S)):
            args = split_args(e.group(1))
        if lam:
            pass
        elif len(args) == 1 and t.vars.get(args[0].strip(), {}).get('class') == 'Effects':
            effects = list(t.vars[args[0].strip()]['effects'])
        else:
            effects = [t.effect(a) for a in args]
        for n in range(chapters[0], chapters[1] + 1):
            added.append({'class': 'TriggeredAbility', 'java': 'ChapterTriggeredAbility', 'on': {'e': 'chapter', 'n': n},
                          'effects': effects, 'targets': targets})
        t.vars[m.group(1)]['max'] = max(t.vars[m.group(1)]['max'], chapters[1])
        return True
    # a die-roll table's row (`effect.addTableEntry(1, 9, new DrawCardSourceControllerEffect(1))`)
    m = re.fullmatch(r'(\w+)\.addTableEntry\((.*)\)', st, re.S)
    if m and isinstance(t.vars.get(m.group(1)), dict) and t.vars[m.group(1)].get('class') == 'RollDieWithResultTableEffect':
        args = split_args(m.group(2))
        bound = {'Integer.MAX_VALUE': str(2 ** 31 - 1)}
        lo, hi = (bound.get(a.strip(), a.strip()) for a in args[:2])
        if len(args) < 3 or not lo.isdigit() or not hi.isdigit():
            raise Unsupported('die table entry ' + st)
        t.vars[m.group(1)]['table'].append({'min': int(lo), 'max': int(hi),
                                            'effects': [t.effect(a) for a in args[2:]]})
        return True
    # an `Effects` local a Saga's chapter takes (`effects.add(…)` adds to it)
    m = re.fullmatch(r'Effects (\w+)=new Effects\(\)', st)
    if m:
        t.vars[m.group(1)] = {'class': 'Effects', 'effects': []}
        return True
    m = re.fullmatch(r'(\w+)\.add\((.*)\)', st, re.S)
    if m and isinstance(t.vars.get(m.group(1)), dict) and t.vars[m.group(1)].get('class') == 'Effects':
        t.vars[m.group(1)]['effects'].append(t.effect(m.group(2)))
        return True
    if re.fullmatch(r'Ability \w+', st):
        return True
    m = re.fullmatch(r'(?:final )?\w+ (\w+)=(.*)', st) or re.fullmatch(r'(\w+)=(new .*)', st)
    if m:
        t.assign(m.group(1), m.group(2))
        return True
    # `ability.setTiming(TimingRule.SORCERY)` on an ability variable, as the expression form reads it
    m = re.fullmatch(r'(\w+)\.setTiming\(TimingRule\.SORCERY\)', st)
    if m and isinstance(t.vars.get(m.group(1)), dict) \
            and t.vars[m.group(1)].get('class') in ('GraveyardActivatedAbility', 'LimitedTimesPerTurnActivatedAbility'):
        t.vars[m.group(1)]['sorcery'] = True
        return True
    # a card's own target adjuster with a target handler (`Handler::target` named `Outer.XAdjuster`): its base
    # target, with the handler as a predicate, in place of the ability's targets
    m = re.fullmatch(r'(\w+)\.setTargetAdjuster\((?:(\w+)\.instance|new (\w+)\(\))\)', st)
    if m and isinstance(t.vars.get(m.group(1)), dict) \
            and card_handlers.own_kind(t, m.group(2) or m.group(3)) == 'target' \
            and (adj := card_handlers.target(t, m.group(2) or m.group(3), [])) is not None:
        t.vars[m.group(1)]['targets'] = [adj]
        # an adjuster that points the effects at the new target (`setTargetPointer(new FirstTargetPointer())`):
        # not at what the trigger saw
        if re.search(r'enum ' + (m.group(2) or m.group(3)) + r'\b[^}]*?setTargetPointer\(new FirstTargetPointer\(\)\)',
                     getattr(t, 'source', '') or '', re.S):
            t.vars[m.group(1)].pop('set_target_pointer', None)
            t.vars[m.group(1)].pop('set_target_pointer_player', None)
        return True
    # a -X loyalty ability's "target … with mana value X" (`XManaValueTargetAdjuster`): X the ability's own
    m = re.fullmatch(r'(\w+)\.setTargetAdjuster\(new XManaValueTargetAdjuster\(\)\)', st)
    if m and m.group(1) in t.vars and t.vars[m.group(1)].get('class') == 'LoyaltyAbility' \
            and t.vars[m.group(1)]['cost'] == [{'class': 'PayVariableLoyaltyCost'}] \
            and len(t.vars[m.group(1)].get('targets', [])) == 1 \
            and t.vars[m.group(1)]['targets'][0]['class'] in ('TargetPermanent', 'TargetCardInGraveyard'):
        target = t.vars[m.group(1)]['targets'][0]
        target['filter'] = [dict(p) for p in target.get('filter', [])] + [{'p': 'mana_value_x', 'cmp': 'EQUAL_TO'}]
        return True
    # "for each opponent, up to one target … that player controls": in a duel, one target an opponent controls
    m = re.fullmatch(r'(\w+)\.setTargetAdjuster\(new ForEachPlayerTargetsAdjuster\(false,true\)\)', st)
    if m and m.group(1) in t.vars and len(t.vars[m.group(1)].get('targets', [])) == 1 \
            and t.vars[m.group(1)]['targets'][0]['class'] == 'TargetPermanent':
        target = t.vars[m.group(1)]['targets'][0]
        target['filter'] = [dict(p) for p in target['filter']] + [dict(OPPONENT)]
        # the adjuster names each target "<filter's message> (controlled by B)", which shows where the effect's text
        # is made from its target (Hapatra, the Desert Fang); a text that says "that player controls" is fixed
        # (`that_player_names` decides once the rule is known)
        t.vars[m.group(1)]['for_each_player_target'] = True
        return True
    # "for each opponent, up to one target … card from that player's graveyard" (owned): in a duel, the one target
    # card in an opponent's graveyard it already is (Sepulchral Primordial)
    m = re.fullmatch(r'(\w+)\.setTargetAdjuster\(new ForEachPlayerTargetsAdjuster\(true,true\)\)', st)
    if m and m.group(1) in t.vars and len(t.vars[m.group(1)].get('targets', [])) == 1 \
            and t.vars[m.group(1)]['targets'][0]['class'] == 'TargetCardInGraveyard' \
            and {'p': 'owner', 'who': 'opponent'} in t.vars[m.group(1)]['targets'][0].get('filter', []):
        return True
    # the framework adjusters on an ability's one target: "with mana value X or less" (`XManaValueTargetAdjuster`, and
    # `ManaValueTargetAdjuster` with the damage a trigger saw), "with power X or less", "X targets" or "that many
    # targets" (`TargetsCountAdjuster`)
    m = re.fullmatch(r'(\w+)\.setTargetAdjuster\(new (?:XManaValueTargetAdjuster\((?:ComparisonType\.(\w+))?\)'
                     r'|ManaValueTargetAdjuster\(new EffectKeyValue\("damage"\),ComparisonType\.(\w+)\))\)', st)
    if m and isinstance(v := t.vars.get(m.group(1)), dict) and len(v.get('targets', [])) == 1 \
            and 'filter' in v['targets'][0]:
        target = v['targets'][0]
        target['filter'] = [dict(p) for p in target['filter']] + [
            {'p': 'mana_value_x', 'cmp': m.group(2) or m.group(3) or 'EQUAL_TO', 'ability': True}]
        return True
    m = re.fullmatch(r'(\w+)\.setTargetAdjuster\(new (Power|Toughness)TargetAdjuster\((?:GetXValue\.instance,)?ComparisonType\.(\w+)\)\)', st)
    if m and isinstance(v := t.vars.get(m.group(1)), dict) and len(v.get('targets', [])) == 1 \
            and v['targets'][0].get('class') == 'TargetPermanent':
        target = v['targets'][0]
        target['filter'] = [dict(p) for p in target['filter']] + [{'p': m.group(2).lower() + '_x', 'cmp': m.group(3)}]
        return True
    m = re.fullmatch(r'(\w+)\.setTargetAdjuster\(new (?:XTargetsCountAdjuster\(\)|TargetsCountAdjuster\((.*)\))\)', st)
    if m and isinstance(v := t.vars.get(m.group(1)), dict) and len(v.get('targets', [])) == 1 \
            and v['targets'][0].get('class') in ('TargetPermanent', 'TargetAnyTarget', 'TargetCardInGraveyard') \
            and not {'distribute', 'max_x', 'single', 'x_count'} & set(v['targets'][0]):
        v['targets'][0]['count'] = t.amount(m.group(2)) if m.group(2) else {'v': 'x'}
        return True
    # an activated ability's "target card with mana value X" (`ManaValueTargetAdjuster(GetXValue.instance, …)`)
    m = re.fullmatch(r'(\w+)\.setTargetAdjuster\(new ManaValueTargetAdjuster\(GetXValue\.instance,ComparisonType\.(EQUAL_TO|OR_LESS)\)\)', st)
    if m and m.group(1) in t.vars and len(t.vars[m.group(1)].get('targets', [])) == 1:
        target = t.vars[m.group(1)]['targets'][0]
        target['filter'] = [dict(p) for p in target.get('filter', [])] + [{'p': 'mana_value_x', 'cmp': m.group(2), 'ability': True}]
        return True
    # "target planeswalker that player controls" (the damaged player): in a duel, an opponent's
    m = re.fullmatch(r'(\w+)\.setTargetAdjuster\(new ThatPlayerControlsTargetAdjuster\(\)\)', st)
    # a "when you do" one sees no player (its pointer is the outer trigger's, which sets none: Leatherhead), so Java
    # leaves it no target
    if m and isinstance(t.vars.get(m.group(1)), dict) and t.vars[m.group(1)].get('class') == 'Reflexive':
        raise Unsupported('ThatPlayerControlsTargetAdjuster on a reflexive ability')
    if m and m.group(1) in t.vars and len(t.vars[m.group(1)].get('targets', [])) == 1 \
            and t.vars[m.group(1)]['targets'][0]['class'] == 'TargetPermanent':
        target = t.vars[m.group(1)]['targets'][0]
        target['filter'] = [dict(p) for p in target['filter']] + [dict(OPPONENT)]
        t.vars[m.group(1)]['set_target_pointer'] = False
        t.vars[m.group(1)].pop('set_target_pointer_player', None)
        # the adjuster renames the target, which shows only where the effect's text names it; a card's own effect
        # with a fixed `staticText` (Etrata, the Silencer) or an effect `.setText("... target ... that/defending player controls")`
        # (Alela, Cunning Conqueror; Commando Raid) never does
        src = getattr(t, 'source', '') or ''
        effects = t.vars[m.group(1)].get('effects', [])
        has_static = bool(effects and all(e.get('handler') and re.search(
            r'\nclass ' + re.escape(e['handler'].split('.')[-1]) + r'\b(?:(?!\nclass ).)*?this\.staticText = "',
            src, re.S) for e in effects))
        has_set_text = bool(re.search(
            r'\.setText\("(?:(?!\\").)*target [^"]*(?:that|defending) player controls',
            src))
        if not has_static and not has_set_text:
            t.vars[m.group(1)]['that_player_controls'] = True
        return True
    # `ForEachPlayerTargetsAdjuster(owner, onlyOpponents)`: one copy of the blueprint target per player (2-player: you, opponent)
    m = re.fullmatch(r'(\w+)\.setTargetAdjuster\(new ForEachPlayerTargetsAdjuster\((true|false),(true|false)\)\)', st)
    if m and isinstance(v := t.vars.get(m.group(1)), dict) and len(v.get('targets', [])) == 1:
        owner_pred = 'owner' if m.group(2) == 'true' else 'controller'
        whos = ['opponent'] if m.group(3) == 'true' else ['you', 'opponent']
        bp = v['targets'][0]
        v['targets'] = [dict(bp, filter=[dict(p) for p in bp.get('filter', [])] + [{'p': owner_pred, 'who': who}])
                        for who in whos]
        if len(whos) == 2:
            wrap_cls = {'ReturnFromGraveyardToBattlefieldTargetEffect', 'AddCardSubTypeTargetEffect',
                        'DestroyTargetEffect', 'ExileUntilSourceLeavesEffect', 'GainControlTargetEffect',
                        'UntapTargetEffect', 'GainAbilityTargetEffect', 'TapTargetEffect', 'GoadTargetEffect'}
            v['effects'] = [{'class': 'EachTargetEffect', 'effect': e} if e.get('class') in wrap_cls else e
                            for e in v.get('effects', [])]
        return True
    # "target card from that player's graveyard": in a duel, the opponent's graveyard
    m = re.fullmatch(r'(\w+)\.setTargetAdjuster\(new ThatPlayerControlsTargetAdjuster\(true\)\)', st)
    if m and m.group(1) in t.vars and len(t.vars[m.group(1)].get('targets', [])) == 1 \
            and t.vars[m.group(1)]['targets'][0]['class'] == 'TargetCardInGraveyard':
        target = t.vars[m.group(1)]['targets'][0]
        target['filter'] = [dict(p) for p in target['filter']] + [{'p': 'owner', 'who': 'opponent'}]
        t.vars[m.group(1)]['set_target_pointer'] = False
        # the target is renamed "<filter's message> (owned by B)", shown where the effect's text names it (Shark
        # Shredder, Killer Clone's "creature card from that player's graveyard")
        # (an effect with its own text never shows it: Tinybones, the Pickpocket's `setText`)
        if not re.search(r'\.setText\(|staticText', getattr(t, 'source', '') or ''):
            t.vars[m.group(1)]['that_player_controls'] = True
            t.vars[m.group(1)]['that_player_owned'] = True
        return True
    m = re.fullmatch(r'(\w+)\.withInterveningIf\((.*)\)', st)
    if m and m.group(1) in t.vars and t.vars[m.group(1)].get('class') == 'TriggeredAbility':
        t.vars[m.group(1)]['condition'] = t.value('condition', m.group(2).strip())
        return True
    # a trigger that looks back at the battlefield as it was (dies triggers here always do)
    m = re.fullmatch(r'(\w+)\.setLeavesTheBattlefieldTrigger\(true\)', st)
    if m and m.group(1) in t.vars and t.vars[m.group(1)].get('class') == 'TriggeredAbility':
        return True
    # untap every target's permanents (Nissa, Genesis Mage's creatures and lands)
    m = re.fullmatch(r'(\w+)\.setTargetPointer\(new EachTargetPointer\(\)\)', st)
    if m and isinstance(t.vars.get(m.group(1)), dict) and t.vars[m.group(1)].get('class') == 'UntapTargetEffect':
        t.vars[m.group(1)]['class'] = 'UntapEachTargetEffect'
        return True
    if m and isinstance(t.vars.get(m.group(1)), dict) and t.vars[m.group(1)].get('class') == 'ReturnToHandTargetEffect':
        t.vars[m.group(1)]['class'] = 'ReturnToHandEachTargetEffect'
        return True
    # each target player mills (the engine's mill already takes every player of the first target)
    if m and isinstance(t.vars.get(m.group(1)), dict) and t.vars[m.group(1)].get('class') == 'MillCardsTargetEffect':
        return True
    # a card's own effect class written as a handler reads every target itself (`cx.legal`)
    if m and isinstance(t.vars.get(m.group(1)), dict) and t.vars[m.group(1)].get('class') == 'CardEffect' \
            and '.' in t.vars[m.group(1)].get('handler', ''):
        return True
    # an effect on the ability's second or third target (Grip of Desolation's land, Manticore's damage)
    m = re.fullmatch(r'(\w+)\.setTargetPointer\(new (First|Second|Third)TargetPointer\(\)\)', st)
    if m and isinstance(t.vars.get(m.group(1)), dict) and 'class' in t.vars[m.group(1)]:
        if m.group(2) != 'First':
            v = t.vars[m.group(1)]
            inner = dict(v)
            v.clear()
            v.update({'class': 'TargetPointerEffect', 'target': {'Second': 1, 'Third': 2}[m.group(2)],
                      'effect': inner})
        return True
    m = re.fullmatch(r'(\w+)\.setTargetPointer\(.*\)', st)
    if m and isinstance(t.vars.get(m.group(1)), dict) and 'class' in t.vars[m.group(1)] \
            and t.vars[m.group(1)].get('class', '').endswith('Effect'):
        raise Unsupported('target pointer ' + st)
    # a target's tag (the group `AnotherTargetPredicate` checks)
    m = re.fullmatch(r'(\w+)\.setTargetTag\(\d+\)', st)
    if m and isinstance(t.vars.get(m.group(1)), dict) and t.vars[m.group(1)].get('class', '').startswith('Target'):
        return True
    # a trigger's phrase is only its text, which comes from Java's own rule (Bloodstone Goblin)
    m = re.fullmatch(r'(\w+)\.setTriggerPhrase\("[^"]*"\)', st)
    if m and isinstance(t.vars.get(m.group(1)), dict) and t.vars[m.group(1)].get('class') == 'TriggeredAbility':
        return True
    # (a dependency only orders Java's layer system; the engine reads each effect where it's asked)
    m = re.fullmatch(r'(\w+)\.(?:set(?:Outcome|Text|TargetPointer|RuleAtTheTop|AbilityWord|RuleVisible)|addHint|concatBy|withFlavorWord|withTargetDescription|withFirstModeFlavorWord'
                     r'|getModes\(\)\.getMode\(\)\.withFlavorWord|getEffects\(\)\.get\(\d+\)\.setText|getDependedToTypes\(\)\.add|addDependedToType|setDependedToType)\(.*\)', st)
    if m and m.group(1) in t.vars:
        return True
    # (a mana ability's undo is the human client's rollback of a payment: nothing the game rules see; Ether)
    m = re.fullmatch(r'(\w+)\.setUndoPossible\(false\)', st)
    if m and m.group(1) in t.vars:
        return True
    # backup: an ability the card has and the backup target gains (`BackupAbility.addAbility`; with `true`, only
    # the target: a second backup of the card's)
    m = re.fullmatch(r'(\w+)\.addAbility\((.*?)(,true)?\)', st, re.S)
    if m and isinstance(v := t.vars.get(m.group(1)), dict) and v.get('java') == 'BackupAbility':
        into = [] if m.group(3) else added
        before = len(into)
        if not ability_statement(t, 'this.addAbility(' + m.group(2) + ')', into):
            raise Unsupported('statement ' + st)
        v['effects'][0]['abilities'].extend(into[before:])
        return True
    # works face down: a turned-face-up trigger already does; an "as this is turned face up" static
    m = re.fullmatch(r'(\w+)\.setWorksFaceDown\(true\)', st)
    if m and isinstance(v := t.vars.get(m.group(1)), dict) and (
            v.get('on', {}).get('e', '').startswith(('turned_face_up', 'enters_or_turned_face_up'))
            or v.get('class') == 'SimpleStaticAbility'
            and [e.get('class') for e in v.get('effects', [])] == ['AsTurnedFaceUpEffect']):
        return True
    # an activated ability's "costs {1} less to activate for each …" (`COST_ADJUSTERS`): a cost of its own the engine
    # reads as it works out the mana cost
    m = re.fullmatch(r'(\w+)\.setCostAdjuster\(ImprintedManaValueXCostAdjuster\.instance\)', st)
    if m and isinstance(t.vars.get(m.group(1)), dict) and isinstance(t.vars[m.group(1)].get('cost'), list):
        t.vars[m.group(1)]['cost'].append({'class': 'ImprintedManaValueXCost'})
        return True
    m = re.fullmatch(r'(\w+)\.setCostAdjuster\((\w+)\.instance\)', st)
    if m and m.group(2) in COST_ADJUSTERS and isinstance(t.vars.get(m.group(1)), dict) \
            and isinstance(t.vars[m.group(1)].get('cost'), list) and t.vars[m.group(1)].get('class') != 'EquipAbility':
        t.vars[m.group(1)]['cost'].append(t.cost_adjuster(m.group(2)))
        return True
    m = re.fullmatch(r'(\w+)\.setCostAdjuster\(GhostfireBladeAdjuster\.instance\)', st)
    if m and m.group(1) in t.vars and t.vars[m.group(1)].get('class') == 'EquipAbility':
        t.vars[m.group(1)]['colorless_discount'] = 2
        return True
    m = re.fullmatch(r'(\w+)\.setCostAdjuster\(PlateArmorAdjuster\.instance\)', st)
    if m and m.group(1) in t.vars and t.vars[m.group(1)].get('class') == 'EquipAbility':
        t.vars[m.group(1)]['equipment_discount'] = True
        return True
    # (the equip ability's text for its cost adjuster)
    m = re.fullmatch(r'(\w+)\.setCostReduceText\("[^"]*"\)', st)
    if m and m.group(1) in t.vars and t.vars[m.group(1)].get('class') == 'EquipAbility':
        return True
    m = re.fullmatch(r'(\w+)\.setCostAdjuster\(LegendaryCreatureCostAdjuster\.instance\)', st)
    if m and m.group(1) in t.vars and t.vars[m.group(1)].get('class') == 'ChannelAbility':
        t.vars[m.group(1)]['legendary_discount'] = True
        return True
    # a rules text the ability's cost adjuster does
    m = re.fullmatch(r'(\w+)\.addEffect\(new InfoEffect\("This ability costs \{1\} less to activate for each '
                     r'legendary creature you control"\)\)', st)
    if m and m.group(1) in t.vars and t.vars[m.group(1)].get('class') == 'ChannelAbility':
        return True
    # Elven Passage's second half, which ElvenPassageEffect does too
    m = re.fullmatch(r'(\w+)\.addEffect\(new ElvenPassageUntapLandEffect\(\)\)', st)
    if m and m.group(1) in t.vars:
        return True
    # `ability.appendToRule("…")` on a "you may cast this card from your graveyard" ability: more of its rule text, and
    # `ability.addSubAbility(a)`: a, listed after it (Hundred-Battle Veteran's "if you do, it enters with a finality
    # counter on it", an `EntersBattlefieldAbility` with `CastFromGraveyardSourceCondition`)
    m = re.fullmatch(r'(\w+)\.appendToRule\("([^"]*)"\)', st)
    if m and t.vars.get(m.group(1), {}).get('java') == 'MayCastFromGraveyardSourceAbility':
        t.vars[m.group(1)]['rule'] += m.group(2)
        return True
    m = re.fullmatch(r'(\w+)\.addSubAbility\((.*)\)', st, re.S)
    if m and t.vars.get(m.group(1), {}).get('java') == 'MayCastFromGraveyardSourceAbility':
        t.vars[m.group(1)].setdefault('sub_abilities', []).append(t.ability(m.group(2)))
        return True
    # `ability.setTriggersLimitEachTurn(n)` on a local trigger: it triggers at most n times each turn (Nanoform
    # Sentinel)
    m = re.fullmatch(r'(\w+)\.setTriggersLimitEachTurn\((\d+)\)', st)
    if m and t.vars.get(m.group(1), {}).get('class') == 'TriggeredAbility' and 'limit_per_turn' not in t.vars[m.group(1)] \
            and not t.vars[m.group(1)].get('on', {}).get('batch'):
        t.vars[m.group(1)]['limit_per_turn'] = int(m.group(2))
        return True
    # an equip ability's "activate only once each turn" (Leather Armor)
    m = re.fullmatch(r'(\w+)\.setMaxActivationsPerTurn\((\d+)\)', st)
    if m and t.vars.get(m.group(1), {}).get('class') == 'EquipAbility':
        t.vars[m.group(1)]['limit'] = int(m.group(2))
        return True
    # `ability.setMaxActivationsPerTurn(n)` on an activated ability: activated only n times each turn (Beledros)
    m = re.fullmatch(r'(\w+)\.setMaxActivationsPerTurn\((\d+)\)', st)
    if m and t.vars.get(m.group(1), {}).get('class') == 'SimpleActivatedAbility' and not t.vars[m.group(1)].get('min_x'):
        t.vars[m.group(1)]['class'] = 'LimitedTimesPerTurnActivatedAbility'
        t.vars[m.group(1)]['limit'] = int(m.group(2))
        t.vars[m.group(1)].setdefault('java', 'SimpleActivatedAbility')
        return True
    # a modal triggered ability: "choose one" of its effects and targets, or a mode's
    m = re.fullmatch(r'(\w+)\.addMode\((.*)\)', st)
    if m and m.group(1) in t.vars and t.vars[m.group(1)].get('class') in (
            'TriggeredAbility', 'SimpleActivatedAbility', 'ActivateAsSorceryActivatedAbility',
            'ReflexiveTriggeredAbility', 'HauntAbility'):
        mode = mode_expr(t, m.group(2))
        if 'cost' in mode:
            raise Unsupported('statement ' + st)
        t.vars[m.group(1)].setdefault('modes', []).append(mode)
        return True
    # how many modes a modal triggered or activated ability chooses ("choose up to one", "choose two"), and "choose
    # one that hasn't been chosen [this turn]"; a mode's tag and the "modes already used" hint are only text
    m = re.fullmatch(r'(\w+)\.getModes\(\)\.(setMinModes|setMaxModes|setLimitUsageByOnce|setMayChooseNone)\((\d+|Integer\.MAX_VALUE|true|false)\)', st)
    if m and m.group(1) in t.vars and t.vars[m.group(1)].get('class') in (
            'TriggeredAbility', 'SimpleActivatedAbility', 'ActivateAsSorceryActivatedAbility',
            'ReflexiveTriggeredAbility'):
        count = t.vars[m.group(1)].setdefault('mode_count', {'min': 1, 'max': 1})
        key, v = m.group(2), m.group(3)
        if key == 'setMinModes':
            count['min'] = int(v)
        elif key == 'setMaxModes':
            count['max'] = 99 if v == 'Integer.MAX_VALUE' else int(v)
        elif key == 'setLimitUsageByOnce':
            count['once'] = 'turn' if v == 'true' else 'game'
        elif v == 'true':
            count['none'] = True
        return True
    # a modal ability's "choose" text (display text; any extra mode rules like setMoreCondition/setRandom are parsed separately)
    m = re.fullmatch(r'(\w+)\.getModes\(\)\.setChooseText\((?:"[^"]*"\s*\+?\s*)+\)', st)
    if m and m.group(1) in t.vars and t.vars[m.group(1)].get('class') in (
            'TriggeredAbility', 'SimpleActivatedAbility', 'ActivateAsSorceryActivatedAbility',
            'ReflexiveTriggeredAbility'):
        return True
    m = re.fullmatch(r'(\w+)\.setModeTag\("[^"]*"\)', st)
    if m and isinstance(t.vars.get(m.group(1)), dict) and t.vars[m.group(1)].get('class') in (
            'TriggeredAbility', 'SimpleActivatedAbility', 'Mode'):
        return True
    # a mana ability built with a mana cost: tapping is one more cost; "if any of that mana is spent on a creature
    # spell, it gains haste until end of turn" (Arena of Glory)
    m = re.fullmatch(r'(\w+)\.add(Effect|Cost)\((.*)\)', st)
    if m and t.vars.get(m.group(1), {}).get('class') in ('ColoredManaAbility', 'AnyColorManaAbility', 'ColorlessManaAbility',
                                                         'DynamicManaAbility', 'ManaAbility', 'ConditionalManaAbility') \
            and t.vars[m.group(1)].get('no_tap'):
        holder = t.vars[m.group(1)]
        if m.group(2) == 'Cost' and m.group(3).strip() == 'new TapSourceCost()':
            holder['no_tap'] = False
            return True
        if m.group(2) == 'Effect' and m.group(3).replace(' ', '') == 'newManaSpentOnSpellGainsAbilityEffect(' \
                'StaticFilters.FILTER_SPELL_CREATURE,newGainAbilityTargetEffect(HasteAbility.getInstance(),' \
                'Duration.EndOfTurn,null,true),true)':
            holder['creature_spell_haste'] = True
            return True
    m = re.fullmatch(r'(\w+)\.addKickerCost\("([^"]+)"\)', st)
    if m and t.vars.get(m.group(1), {}).get('class') == 'KickerAbility':
        t.vars[m.group(1)].setdefault('extra_costs', []).append(m.group(2))
        return True
    # `((EntersBattlefieldEffect) ability.getEffects().get(0)).addEffect(e)` (Volvers): another effect on enter
    m = re.fullmatch(r'\(\(EntersBattlefieldEffect\)(\w+)\.getEffects\(\)\.get\(0\)\)\.addEffect\((.*)\)', st, re.S)
    if m and t.vars.get(m.group(1), {}).get('class') == 'EntersBattlefieldAbility':
        t.vars[m.group(1)].setdefault('effects', []).extend(t.expand_effects(m.group(2)))
        return True
    m = re.fullmatch(r'(\w+)\.add(Effect|Target|Cost)\((.*)\)', st)
    if m and m.group(1) in t.vars and 'class' in t.vars[m.group(1)]:
        holder = t.vars[m.group(1)]
        mana = holder['class'] in ('WhiteManaAbility', 'BlueManaAbility', 'BlackManaAbility', 'RedManaAbility',
                                   'GreenManaAbility', 'ColorlessManaAbility')
        if holder['class'] in KEYWORDS and m.group(2) != 'Effect' and not (mana and m.group(2) == 'Cost'):
            raise Unsupported(holder['class'] + ' with another ' + m.group(2).lower())
        if m.group(2) == 'Effect' and holder['class'] == 'EntersBattlefieldTappedAbility':
            # "… and doesn't untap during your untap step" (Traxos): the only effect the engine reads there
            e = t.effect(m.group(3))
            if e.get('class') != 'DontUntapInControllersUntapStepSourceEffect':
                raise Unsupported('EntersBattlefieldTappedAbility with ' + e.get('class', '?'))
            holder.setdefault('effects', []).append(e)
        elif m.group(2) == 'Effect' and (cm := re.fullmatch(r'new (\w+)\(\)', m.group(3).strip())) \
                and cm.group(1) in CUSTOM_STATIC_EFFECTS and holder.get('class') == 'SimpleStaticAbility':
            # a card's own continuous effect that is the engine's statics together (Stasis Field)
            holder.setdefault('effects', []).extend(CUSTOM_STATIC_EFFECTS[cm.group(1)]())
        elif m.group(2) == 'Effect' and holder['class'] == 'CantBlockAbility':
            # "can't block and can't be blocked" (Tormented Soul): the pseudo-ability reads no effects, so it is a
            # static with both
            e = t.effect(m.group(3))
            if e.get('class') != 'GainAbilitySourceEffect' or e.get('duration') != 'WhileOnBattlefield':
                raise Unsupported('CantBlockAbility with ' + e.get('class', '?'))
            effects = holder.get('effects') or [{'class': 'GainAbilitySourceEffect', 'ability': {'class': 'CantBlockAbility'},
                                                 'duration': 'WhileOnBattlefield'}]
            holder.clear()
            holder.update({'class': 'SimpleStaticAbility', 'java': 'CantBlockAbility', 'effects': effects + [e]})
        elif m.group(2) == 'Effect' and holder['class'] in (
                'WhiteManaAbility', 'BlueManaAbility', 'BlackManaAbility', 'RedManaAbility',
                'GreenManaAbility', 'ColorlessManaAbility', 'ColoredManaAbility') \
                and not holder.get('no_tap') and not holder.get('effects') \
                and (dm := re.fullmatch(
                    r'new CreateDelayedTriggeredAbilityEffect\(\s*new ManaSpentDelayedTriggeredAbility\((.*)\)\s*\)',
                    canonical(m.group(3).strip()), re.S)):
            dargs = split_args(dm.group(1))
            if len(dargs) == 2 and balanced('x(' + dm.group(1) + ')'):
                cmap = {'WhiteManaAbility': 'W', 'BlueManaAbility': 'U', 'BlackManaAbility': 'B',
                        'RedManaAbility': 'R', 'GreenManaAbility': 'G', 'ColorlessManaAbility': None}
                col = holder['color'] if holder['class'] == 'ColoredManaAbility' else cmap[holder['class']]
                amt = holder.get('amount', 1)
                cost_list = holder.get('cost', [])
                orig_java = holder.get('java', holder['class'])
                eff = t.effect(dargs[0].strip())
                filt = t.filter(dargs[1].strip())
                fmsg = t.filter_message(dargs[1].strip())
                holder.clear()
                holder.update({
                    'class': 'ManaAbilityWithRider', 'java': orig_java,
                    **({'color': col} if col else {}), 'amount': amt,
                    **({'cost': cost_list} if cost_list else {}),
                    'filter': filt, 'effects': [eff],
                    'trigger_rule': f'When you spend this mana to cast {fmsg}, resolve its effect.',
                })
                return True
        elif m.group(2) == 'Effect' and holder['class'] in (
                'WhiteManaAbility', 'BlueManaAbility', 'BlackManaAbility', 'RedManaAbility',
                'GreenManaAbility', 'ColorlessManaAbility', 'ColoredManaAbility') \
                and not holder.get('no_tap') and not holder.get('effects') \
                and (gm := re.fullmatch(
                    r'new ManaSpentOnSpellGainsAbilityEffect\((.*)\)',
                    canonical(m.group(3).strip()), re.S)):
            gargs = split_args(gm.group(1))
            if len(gargs) in (2, 3) and (len(gargs) == 2 or gargs[2].strip() in ('true', 'false')) \
                    and (ge := re.fullmatch(
                        r'new GainAbilityTargetEffect\(([^,]+),(Duration\.(?:EndOfTurn|Custom)),null,true\)',
                        canonical(gargs[1].strip()))):
                cmap = {'WhiteManaAbility': 'W', 'BlueManaAbility': 'U', 'BlackManaAbility': 'B',
                        'RedManaAbility': 'R', 'GreenManaAbility': 'G', 'ColorlessManaAbility': None}
                col = holder['color'] if holder['class'] == 'ColoredManaAbility' else cmap[holder['class']]
                amt = holder.get('amount', 1)
                cost_list = holder.get('cost', [])
                filt = t.filter(gargs[0].strip())
                ab = t.ability(ge.group(1).strip())
                ab.pop('java', None)
                holder.clear()
                holder.update({
                    'class': 'ManaAbilityWithRider', 'java': 'SimpleManaAbility',
                    **({'color': col} if col else {}), 'amount': amt,
                    **({'cost': cost_list} if cost_list else {}),
                    'filter': filt, 'grant': ab,
                    'grant_eot': ge.group(2) == 'Duration.EndOfTurn',
                })
                return True
        elif m.group(2) == 'Effect':
            # `doIfCostPaid.addEffect(e)`: e too, if it's paid
            if holder.get('class') == 'DoIfCostPaid':
                holder.setdefault('also', []).append(t.effect(m.group(3)))
            else:
                holder.setdefault('effects', []).extend(t.expand_effects(m.group(3)))
                if holder.get('class') == 'EndOfCombatDelayed':
                    tm = re.search(r'\.setText\("([^"]*)"\)', m.group(3))
                    if tm:
                        holder['rule'] = (holder.get('rule', '') + ' ' + tm.group(1)).strip()
        elif m.group(2) == 'Target':
            holder.setdefault('targets', []).append(t.target(m.group(3)))
        elif holder['class'] in ('AlternativeCostSourceAbility', 'FlashbackAbility') or (
                holder['class'] == 'BuybackAbility' and not holder.get('cost')):
            c = t.cost(m.group(3))
            if holder['class'] == 'FlashbackAbility' and c.get('class') == 'ManaCost':
                holder['cost'] = (holder.get('cost') or '') + c['cost']
            else:
                holder.setdefault('costs', []).append(c)
        else:
            if not isinstance(holder.setdefault('cost', []), list):
                # a keyword's own mana cost (flashback "{2}{R}") with another cost added
                raise Unsupported(holder['class'] + ' with another cost')
            holder['cost'].append(t.cost(m.group(3)))
        return True
    # `ability.setMayActivate(TargetController.X)` (standalone or chained in `addAbility`)
    m = re.fullmatch(r'(\w+)\.setMayActivate\(TargetController\.(\w+)\)', st)
    if m and m.group(1) in t.vars and t.vars[m.group(1)].get('class') in (
            'SimpleActivatedAbility', 'ActivateAsSorceryActivatedAbility', 'LimitedTimesPerTurnActivatedAbility'):
        t.vars[m.group(1)]['may_activate'] = m.group(2)
        return True
    m = re.fullmatch(r'(?:this\.)?addAbility\((\w+)\.setMayActivate\(TargetController\.(\w+)\)\)', st)
    if m and m.group(1) in t.vars and t.vars[m.group(1)].get('class') in (
            'SimpleActivatedAbility', 'ActivateAsSorceryActivatedAbility', 'LimitedTimesPerTurnActivatedAbility'):
        t.vars[m.group(1)]['may_activate'] = m.group(2)
        st = 'this.addAbility(' + m.group(1) + ')'
    # `addAbility(ability.withCanBeCopied(false))`: "this ability can't be copied"
    m = re.fullmatch(r'(?:this\.)?addAbility\((\w+)\.withCanBeCopied\(false\)\)', st)
    if m and t.vars.get(m.group(1), {}).get('class') == 'SimpleActivatedAbility':
        t.vars[m.group(1)]['cant_be_copied'] = True
        st = 'this.addAbility(' + m.group(1) + ')'
    m = re.fullmatch(r'(?:this\.)?addAbility\((.*)\)', st)
    if m:
        args = split_args(m.group(1))
        # `addAbility(ability, new SomeWatcher())`: the watcher is the engine's own bookkeeping
        if len(args) == 2 and re.fullmatch(r'new \w+Watcher\((ability\.getOriginalId\(\)|true|false)?\)', args[1].strip()):
            args = args[:1]
        # (`PreventDamageAndRemoveCountersWatcher`: its handler keeps that, `Game::counter_removed_batch`)
        if len(args) == 2 and args[1].strip() == 'PreventDamageAndRemoveCountersEffect.createWatcher()':
            args = args[:1]
        # splice onto Arcane or instant/sorcery: mana cost or general Cost
        if (e := re.fullmatch(r'new SpliceAbility\(SpliceAbility\.(ARCANE|INSTANT_OR_SORCERY),(.*)\)', ','.join(args).strip(), re.S)):
            st = 'Arcane' if e.group(1) == 'ARCANE' else 'InstantOrSorcery'
            c_raw = e.group(2).strip()
            if (cm := re.fullmatch(r'"(\{[^"]*\})"', c_raw)):
                added.append({'class': 'SpliceAbility', 'java': 'SpliceAbility', 'subtype': st, 'cost': cm.group(1)})
            else:
                added.append({'class': 'SpliceAbility', 'java': 'SpliceAbility', 'subtype': st, 'cost': '',
                              'extra_cost': t.cost(c_raw)})
            return True
        # morph, megamorph and disguise: the face-down spell ability, then its face-down static (listed on its own)
        if (e := re.fullmatch(r'new (Morph|Disguise)Ability\(this,(.*?)(,true)?\)', ','.join(args).strip(), re.S)):
            cost = e.group(2).strip()
            if (c := re.fullmatch(r'new ManaCostsImpl<>\("(\{[^"]*\})"\)', cost)):
                costs = [{'class': 'ManaCost', 'cost': c.group(1)}]
            else:
                costs = [t.cost(cost)]
            added.append({'class': 'MorphAbility', 'java': e.group(1) + 'Ability', 'costs': costs,
                          'megamorph': bool(e.group(3)), 'disguise': e.group(1) == 'Disguise'})
            added.append({'class': 'FaceDownAbility', 'java': 'SimpleStaticAbility'})
            return True
        # evolve: a trigger on a creature of yours entering with greater power or toughness
        if ','.join(args).strip() == 'new EvolveAbility()':
            added.append({'class': 'TriggeredAbility', 'java': 'EvolveAbility', 'on': {'e': 'evolve'},
                          'effects': [{'class': 'EvolveEffect'}]})
            return True
        # evoke: the alternative cost, then its "when this enters, if evoked, sacrifice it" trigger
        # suspend: the special action, then its upkeep and last-counter triggers (a creature's haste isn't done yet)
        if (e := re.fullmatch(r'new SuspendAbility\((\d+|Integer\.MAX_VALUE),(new ManaCostsImpl<>\("\{[^"]*\}"\)|new GenericManaCost\(\d+\)|new ColoredManaCost\(ColoredManaSymbol\.[WUBRGC]\)),this(?:,(?:true|false))?\)', ','.join(args).strip())):
            raw_cost = e.group(2)
            if (cm := re.fullmatch(r'new ManaCostsImpl<>\("(\{[^"]*\})"\)', raw_cost)):
                scost = cm.group(1)
            elif (cm := re.fullmatch(r'new GenericManaCost\((\d+)\)', raw_cost)):
                scost = '{' + cm.group(1) + '}'
            else:
                scost = '{' + re.search(r'ColoredManaSymbol\.([WUBRGC])', raw_cost).group(1) + '}'
            stime = 0 if e.group(1) == 'Integer.MAX_VALUE' else int(e.group(1))
            added.append({'class': 'SuspendAbility', 'java': 'SuspendAbility', 'time': stime, 'cost': scost})
            added.append({'class': 'TriggeredAbility', 'java': 'SuspendUpkeepAbility', 'optional': False,
                          'on': {'e': 'step_begins', 'step': 'upkeep', 'who': 'you', 'suspended': True},
                          'effects': [{'class': 'SuspendRemoveTimeCounterEffect'}]})
            added.append({'class': 'TriggeredAbility', 'java': 'SuspendPlayCardAbility', 'optional': False,
                          'on': {'e': 'suspend_last_counter'}, 'effects': [{'class': 'SuspendPlayCardEffect'}]})
            return True
        if (e := re.fullmatch(r'new ChampionAbility\(this(?:,(SubType\.\w+(?:,SubType\.\w+)?))?\)', canonical(','.join(args)))):
            if e.group(1):
                raw_sts = e.group(1).split(',')
                sts = []
                for r in raw_sts:
                    k = r.split('.')[-1]
                    if k not in t.subtypes:
                        raise Unsupported('subtype ' + r)
                    sts.append({'p': 'subtype', 's': t.subtypes[k]})
                filt = (sts if len(sts) == 1 else [{'p': 'or', 'xs': sts}]) + [YOU, {'p': 'another'}]
            else:
                filt = [CREATURE, YOU, {'p': 'another'}]
            added.append({
                'class': 'SimpleStaticAbility',
                'java': 'ChampionAbility',
                'effects': [],
            })
            added.append({
                'class': 'TriggeredAbility',
                'java': 'EntersBattlefieldTriggeredAbility',
                'on': {'e': 'enters'},
                'optional': False,
                'effects': [{
                    'class': 'DoIfCostPaid',
                    'cost': [{'class': 'ExileTargetCost', 'filter': filt}],
                    'otherwise': [{'class': 'SacrificeSourceEffect'}],
                    'rollback': False,
                }],
            })
            added.append({
                'class': 'TriggeredAbility',
                'java': 'LeavesBattlefieldTriggeredAbility',
                'on': {'e': 'leaves_battlefield'},
                'optional': False,
                'set_target_pointer': False,
                'effects': [{'class': 'ReturnFromExileForSourceEffect', 'zone': 'battlefield'}],
            })
            return True
        if (e := re.fullmatch(r'new RepairAbility\((\d+)\)', canonical(','.join(args)))):
            cnt = int(e.group(1))
            added.append({
                'class': 'TriggeredAbility',
                'java': 'RepairAbility',
                'on': {'e': 'dies'},
                'optional': False,
                'effects': [{'class': 'AddRepairCountersEffect', 'amount': cnt}],
                'rule': f"Repair {cnt} <i>(When this creature dies, put {cnt} repair counters on it. At the beginning of your upkeep, remove a repair counter. Whenever the last is removed, you may cast it from graveyard until end of turn.)</i>",
            })
            added.append({
                'class': 'TriggeredAbility',
                'java': 'BeginningOfUpkeepTriggeredAbility',
                'on': {'e': 'step_begins', 'step': 'upkeep', 'who': 'you', 'graveyard': True},
                'optional': False,
                'effects': [{'class': 'RepairRemoveCounterEffect'}],
                'rule': 'At the beginning of your upkeep, remove a repair counter from {this}.',
            })
            added.append({
                'class': 'TriggeredAbility',
                'java': 'RepairCastFromGraveyardTriggeredAbility',
                'on': {'e': 'repair_last_counter'},
                'optional': False,
                'effects': [{'class': 'RepairCastFromGraveyardEffect'}],
                'rule': 'Whenever the last repair counter is removed, you may cast {this} from your graveyard until end of turn',
            })
            return True
        # dash: an alternative cost; cast that way, it gains haste and returns to hand at the next end step
        if (e := re.fullmatch(r'new DashAbility\(("\{[^"]*\}")\)', ','.join(args).strip())):
            added.append({'class': 'EvokeAbility', 'java': 'DashAbility', 'cost': e.group(1)[1:-1], 'keyword': 'Dash'})
            # its "as it enters" part, listed on its own (the engine does it as the dashed creature enters)
            added.append({'class': 'BlitzEntersAbility', 'java': 'EntersBattlefieldAbility'})
            return True
        # conspire: optional tap two creatures sharing a color with the spell, then cast trigger copies it
        if re.fullmatch(r'new ConspireAbility\((?:ConspireAbility\.ConspireTargets\.(?:NONE|ONE|MORE))?\)', ','.join(args).strip()):
            added.append({'class': 'ConspireAbility', 'java': 'ConspireAbility'})
            added.append({'class': 'TriggeredAbility', 'java': 'ConspireTriggeredAbility', 'optional': False,
                          'on': {'e': 'cast_this', 'conspired': True}, 'effects': [{'class': 'CopySourceSpellEffect'}],
                          'rule': 'When you pay the conspire costs, copy it and you may choose a new target for the copy.'})
            return True
        # replicate: its cost, then the cast trigger that copies the spell
        if (e := re.fullmatch(r'new ReplicateAbility\((.*)\)', ','.join(args).strip(), re.S)) and balanced(e.group(0)):
            arg = e.group(1).strip()
            if re.fullmatch(r'"(\{[^"]*\})"', arg):
                added.append({'class': 'ReplicateAbility', 'java': 'ReplicateAbility', 'cost': arg[1:-1]})
            else:
                added.append({'class': 'ReplicateAbility', 'java': 'ReplicateAbility', 'cost': '', 'costs': [t.cost(arg)]})
            added.append({'class': 'TriggeredAbility', 'java': 'ReplicateTriggeredAbility', 'optional': False,
                          'on': {'e': 'cast_this', 'replicated': True}, 'effects': [{'class': 'ReplicateCopyEffect'}],
                          'rule': 'Replicate <i>(When you cast this spell, copy it for each time you paid its replicate '
                                  'cost. You may choose new targets for the copies.)</i>'})
            return True
        # River of Tears: "{T}: Add {U}. If <condition>, add {B} instead"
        if (e := re.fullmatch(r'new ConditionalManaAbility\(Zone\.BATTLEFIELD,new ConditionalManaEffect\(new BasicManaEffect\(Mana\.(\w+)Mana\(1\)\),new BasicManaEffect\(Mana\.(\w+)Mana\(1\)\),(\w+\.instance),("[^"]*")\),new TapSourceCost\(\)\)', ','.join(args).strip())):
            colors = {'White': 'W', 'Blue': 'U', 'Black': 'B', 'Red': 'R', 'Green': 'G'}
            if e.group(1) in colors and e.group(2) in colors:
                added.append({'class': 'ConditionalColorManaAbility', 'java': 'ConditionalManaAbility',
                              'color': colors[e.group(1)], 'otherwise': colors[e.group(2)],
                              'condition': t.condition(e.group(3)), 'rule': e.group(4)[1:-1]})
                return True
        if (e := re.fullmatch(r'new EvokeAbility\((new ExileFromHandCost\(.*\))\)', ','.join(args).strip())):
            added.append({'class': 'EvokeAbility', 'java': 'EvokeAbility', 'cost': '', 'costs': [t.cost(e.group(1))]})
            added.append({'class': 'TriggeredAbility', 'java': 'EntersBattlefieldTriggeredAbility',
                          'on': {'e': 'enters'}, 'condition': {'c': 'evoked'},
                          'effects': [{'class': 'SacrificeSourceEffect'}]})
            return True
        # impending N: an alternative cost (`AlternativeSourceCostsImpl`), then its sub-abilities: it enters with N time
        # counters, isn't a creature while it has one, and loses one at the beginning of your end step (all only if it
        # was cast for its impending cost; that trigger keeps coming after the last counter, `ImpendingCondition`)
        if (e := re.fullmatch(r'new VanishingAbility\((\d+)\)', ','.join(args).strip())):
            k = int(e.group(1))
            if k > 0:
                added.append({'class': 'EntersBattlefieldAbility', 'java': 'VanishingAbility', 'effects': [
                    {'class': 'AddCountersSourceEffect', 'counter': {'name': 'time', 'amount': k}}]})
            added.append({'class': 'TriggeredAbility',
                          'java': 'BeginningOfUpkeepTriggeredAbility' if k > 0 else 'VanishingAbility', 'optional': False,
                          'on': {'e': 'step_begins', 'step': 'upkeep', 'who': 'you'},
                          'condition': {'c': 'value', 'of': {'v': 'source_counters', 'counter': 'time'},
                                        'cmp': 'OR_GREATER', 'n': 1},
                          'effects': [{'class': 'RemoveCounterSourceEffect', 'counter': {'name': 'time', 'amount': 1}}],
                          'rule': 'At the beginning of your upkeep, if {this} has a time counter on it, remove a time counter from it.'})
            added.append({'class': 'TriggeredAbility', 'java': 'VanishingTriggeredAbility', 'optional': False,
                          'on': {'e': 'last_time_counter_removed'},
                          'effects': [{'class': 'SacrificeSourceEffect'}],
                          'rule': 'When the last time counter is removed from {this}, sacrifice it.'})
            return True
        if (e := re.fullmatch(r'new FadingAbility\((\d+),this(?:,(?:true|false))?\)', ','.join(args).strip())):
            k = int(e.group(1))
            if k > 0:
                added.append({'class': 'EntersBattlefieldAbility', 'java': 'FadingAbility', 'effects': [
                    {'class': 'AddCountersSourceEffect', 'counter': {'name': 'fade', 'amount': k}}]})
            added.append({'class': 'TriggeredAbility',
                          'java': 'BeginningOfUpkeepTriggeredAbility' if k > 0 else 'FadingAbility', 'optional': False,
                          'on': {'e': 'step_begins', 'step': 'upkeep', 'who': 'you'},
                          'effects': [{'class': 'FadingUpkeepEffect'}],
                          'rule': 'At the beginning of your upkeep, remove a fade counter from {this}. If you can\'t, sacrifice it.'})
            return True
        if (e := re.fullmatch(r'new ModularAbility\(this,(\d+)(?:,(true|false))?\)', ','.join(args).strip())):
            k = int(e.group(1))
            sunburst = e.group(2) == 'true'
            if sunburst:
                added.append({'class': 'SunburstAbility', 'java': 'SunburstAbility'})
                rule = ('Modular&mdash;Sunburst <i>(This enters the battlefield with a +1/+1 counter on it for each '
                        'color of mana spent to cast it. When it dies, you may put its +1/+1 counters on target artifact creature.)</i>')
            else:
                if k > 0:
                    added.append({'class': 'EntersBattlefieldAbility', 'java': 'ModularStaticAbility', 'effects': [
                        {'class': 'AddCountersSourceEffect', 'counter': {'name': '+1/+1', 'amount': k}}]})
                words = {1: 'a +1/+1 counter', 2: 'two +1/+1 counters', 3: 'three +1/+1 counters',
                         4: 'four +1/+1 counters', 5: 'five +1/+1 counters', 6: 'six +1/+1 counters'}.get(
                    k, f'{k} +1/+1 counters')
                rule = (f'Modular {k} <i>(This creature enters the battlefield with {words} on it. '
                        'When it dies, you may put its +1/+1 counters on target artifact creature.)</i>')
            added.append({'class': 'TriggeredAbility', 'java': 'ModularAbility', 'optional': True,
                          'on': {'e': 'modular_dies'},
                          'targets': [{'class': 'TargetPermanent', 'filter': [
                              {'p': 'type', 't': 'ARTIFACT'}, {'p': 'type', 't': 'CREATURE'}], 'min': 1, 'max': 1}],
                          'effects': [{'class': 'ModularEffect'}],
                          'rule': rule})
            return True
        if (e := re.fullmatch(r'new AnnihilatorAbility\((\d+)\)', ','.join(args).strip())):
            k = int(e.group(1))
            words = {1: 'a permanent', 2: 'two permanents', 3: 'three permanents', 4: 'four permanents',
                     5: 'five permanents', 6: 'six permanents'}.get(k, f'{k} permanents')
            added.append({'class': 'TriggeredAbility', 'java': 'AnnihilatorAbility', 'optional': False,
                          'on': {'e': 'attacks'}, 'set_target_pointer_player': True,
                          'effects': [{'class': 'SacrificeEffect', 'filter': [], 'amount': k}],
                          'rule': f'Annihilator {k} <i>(Whenever this creature attacks, defending player sacrifices {words}.)</i>'})
            return True
        if re.fullmatch(r'new MeleeAbility\(\)', ','.join(args).strip()):
            added.append({'class': 'TriggeredAbility', 'java': 'MeleeAbility', 'optional': False,
                          'on': {'e': 'attacks'},
                          'effects': [{'class': 'BoostSourceEffect',
                                       'power': {'v': 'attacked_this_combat_opponents_count'},
                                       'toughness': {'v': 'attacked_this_combat_opponents_count'},
                                       'duration': 'EndOfTurn'}],
                          'rule': 'melee <i>(Whenever this creature attacks, it gets +1/+1 until end of turn for each opponent you attacked this combat.)</i>'})
            return True
        if re.fullmatch(r'new SoulbondAbility\(\)', ','.join(args).strip()):
            added.append({'class': 'TriggeredAbility', 'java': 'SoulbondAbility', 'optional': True,
                          'on': {'e': 'enters'}, 'condition': {'c': 'soulbond_self_can_pair'},
                          'effects': [{'class': 'SoulbondEntersSelfEffect'}],
                          'rule': 'Soulbond <i>(You may pair this creature with another unpaired creature when either enters the battlefield. They remain paired for as long as you control both of them.)</i>'})
            added.append({'class': 'TriggeredAbility', 'java': 'SoulbondEntersOtherAbility', 'optional': True,
                          'on': {'e': 'enters_all', 'filter': [CREATURE, {'p': 'controller', 'who': 'you'}, {'p': 'another'}, {'p': 'paired', 'v': False}]},
                          'condition': {'c': 'soulbond_other_can_pair'},
                          'set_target_pointer': True,
                          'effects': [{'class': 'SoulbondEntersOtherEffect'}],
                          'rule': 'Soulbond <i>(You may pair this creature with another unpaired creature when either enters the battlefield. They remain paired for as long as you control both of them.)</i>'})
            return True
        if re.fullmatch(r'new RetraceAbility\(this\)', ','.join(args).strip()):
            added.append({'class': 'RetraceAbility', 'java': 'RetraceAbility',
                          'rule': 'Retrace <i>(You may cast this card from your graveyard by discarding a land card in addition to paying its other costs.)</i>'})
            return True
        if re.fullmatch(r'new AssistAbility\(\)', ','.join(args).strip()):
            added.append({'class': 'AssistAbility', 'java': 'AssistAbility',
                          'rule': "Assist <i>(Another player can help pay the generic mana of this spell's cost.)</i>"})
            return True
        if (e := re.fullmatch(r'new MoreThanMeetsTheEyeAbility\(this,"((?:\{[^"]*\})+)"\)', ','.join(args).strip())):
            added.append({'class': 'MoreThanMeetsTheEyeAbility', 'java': 'MoreThanMeetsTheEyeAbility',
                          'cost': e.group(1),
                          'rule': f'More Than Meets the Eye {e.group(1)} <i>(You may cast this card converted for {e.group(1)}.)</i>'})
            return True
        if (e := re.fullmatch(r'new SquadAbility\((.*)\)', ','.join(args).strip(), re.S)):
            raw = e.group(1).strip()
            if (mc := re.fullmatch(r'new ManaCostsImpl<>\("((?:\{[^"]*\})+)"\)', raw)):
                added.append({'class': 'SquadAbility', 'java': 'SquadAbility', 'cost': mc.group(1),
                              'rule': f'Squad {mc.group(1)}'})
                return True
            if (gc := re.fullmatch(r'new GenericManaCost\((\d+)\)', raw)):
                added.append({'class': 'SquadAbility', 'java': 'SquadAbility', 'cost': '{' + gc.group(1) + '}',
                              'rule': f'Squad {{{gc.group(1)}}}'})
                return True
            if raw.startswith('new '):
                added.append({'class': 'SquadAbility', 'java': 'SquadAbility', 'costs': [t.cost(raw)],
                              'rule': 'Squad'})
                return True
        if (e := re.fullmatch(r'new MultikickerAbility\("(\{[^"]*\})"\)', ','.join(args).strip())):
            added.append({'class': 'KickerAbility', 'java': 'MultikickerAbility', 'cost': e.group(1),
                          'multi': True, 'rule': f'Multikicker {e.group(1)}'})
            return True
        if re.fullmatch(r'new DethroneAbility\(\)', ','.join(args).strip()):
            added.append({'class': 'TriggeredAbility', 'java': 'DethroneAbility', 'on': {'e': 'dethrone'},
                          'optional': False,
                          'effects': [{'class': 'AddCountersSourceEffect', 'counter': {'name': '+1/+1', 'amount': 1}}],
                          'rule': 'Dethrone <i>(Whenever this creature attacks the player with the most life or tied for most life, put a +1/+1 counter on it.)</i>'})
            return True
        if (e := re.fullmatch(r'new RampageAbility\((\d+)(?:,(?:true|false))?\)', ','.join(args).strip())):
            amt = int(e.group(1))
            v = {'v': 'blocking_creatures_beyond_first', 'factor': amt}
            added.append({'class': 'TriggeredAbility', 'java': 'RampageAbility', 'on': {'e': 'becomes_blocked'},
                          'optional': False,
                          'effects': [{'class': 'BoostSourceEffect', 'power': v, 'toughness': v, 'duration': 'EndOfTurn'}],
                          'rule': f'rampage {amt}'})
            return True
        if (e := re.fullmatch(r'new GraftAbility\(this,(\d+)\)', ','.join(args).strip())):
            amt = int(e.group(1))
            added.append({'class': 'TriggeredAbility', 'java': 'GraftAbility', 'on': {'e': 'graft_enters'},
                          'optional': True, 'set_target_pointer': True,
                          'effects': [{'class': 'GraftMoveCounterEffect'}],
                          'rule': f'Graft {amt}'})
            added.append({'class': 'EntersBattlefieldAbility', 'java': 'GraftStaticAbility',
                          'effects': [{'class': 'AddCountersSourceEffect', 'counter': {'name': '+1/+1', 'amount': amt}}]})
            return True
        if re.fullmatch(r'new RavenousAbility\(\)', ','.join(args).strip()):
            added.append({'class': 'EntersBattlefieldAbility', 'java': 'RavenousAbility',
                          'effects': [{'class': 'AddCountersSourceEffect',
                                       'counter': {'name': '+1/+1', 'amount': 1}, 'amount': {'v': 'x'}}]})
            added.append({'class': 'TriggeredAbility', 'java': 'EntersBattlefieldTriggeredAbility',
                          'on': {'e': 'enters'}, 'optional': False,
                          'condition': {'c': 'cast_x_at_least', 'n': 5},
                          'effects': [{'class': 'DrawCardSourceControllerEffect', 'amount': 1}]})
            return True
        if (e := re.fullmatch(r'new ReinforceAbility\((\d+),(.*)\)', ','.join(args).strip(), re.S)):
            amt = int(e.group(1))
            c = t.cost(e.group(2).strip())
            added.append({'class': 'ChannelAbility', 'java': 'ReinforceAbility',
                          'cost': [c, {'class': 'DiscardSourceCost'}],
                          'effects': [{'class': 'AddCountersTargetEffect', 'counter': {'name': '+1/+1', 'amount': amt}}],
                          'targets': [{'class': 'TargetPermanent', 'filter': [CREATURE]}]})
            return True
        if (e := re.fullmatch(r'new TransmuteAbility\("((?:\{[^"]*\})+)"\)', ','.join(args).strip())):
            mc = e.group(1)
            added.append({'class': 'ChannelAbility', 'java': 'TransmuteAbility', 'sorcery': True,
                          'cost': [{'class': 'ManaCost', 'cost': mc}, {'class': 'DiscardSourceCost'}],
                          'effects': [{'class': 'TransmuteEffect'}]})
            return True
        if (e := re.fullmatch(r'new FreerunningAbility\("((?:\{[^"]*\})+)"\)', ','.join(args).strip())):
            mc = e.group(1)
            added.append({'class': 'AlternativeCostSourceAbility', 'java': 'FreerunningAbility',
                          'costs': [{'class': 'ManaCost', 'cost': mc}], 'condition': {'c': 'freerunning'},
                          'rule': f'Freerunning {mc}, you may pay {mc} rather than pay this spell\'s mana cost'})
            return True
        if (e := re.fullmatch(r'new ProwlAbility\("((?:\{[^"]*\})+)"\)', ','.join(args).strip())):
            mc = e.group(1)
            added.append({'class': 'AlternativeCostSourceAbility', 'java': 'ProwlAbility',
                          'costs': [{'class': 'ManaCost', 'cost': mc}], 'condition': {'c': 'prowl'},
                          'rule': f'Prowl {mc}, you may pay {mc} rather than pay this spell\'s mana cost'})
            return True
        if (e := re.fullmatch(r'new DredgeAbility\((\d+)\)', ','.join(args).strip())):
            amt = int(e.group(1))
            added.append({'class': 'DredgeAbility', 'java': 'DredgeAbility', 'amount': amt})
            return True
        if (e := re.fullmatch(r'new AmplifyAbility\(AmplifyEffect\.AmplifyFactor\.Amplify(\d+)\)', ','.join(args).strip())):
            fac = int(e.group(1))
            added.append({'class': 'AmplifyAbility', 'java': 'AmplifyAbility', 'factor': fac})
            return True
        if (e := re.fullmatch(r'DevourAbility\.devourX\(\)', ','.join(args).strip())):
            added.append({'class': 'DevourAbility', 'java': 'DevourAbility', 'factor': 2147483647,
                          'filter': [CREATURE], 'filter_msg': 'creature'})
            return True
        if (e := re.fullmatch(r'new DevourAbility\((\d+)(?:,(.*))?\)', ','.join(args).strip(), re.S)):
            factor = int(e.group(1))
            farg = e.group(2).strip() if e.group(2) else None
            filt = t.filter(farg) if farg else [CREATURE]
            fmsg = 'creature'
            if farg:
                if 'FOOD' in farg:
                    fmsg = 'Food'
                elif any(p.get('p') == 'type' and p.get('t') == 'artifact' for p in filt):
                    fmsg = 'artifact'
                elif any(p.get('p') == 'type' and p.get('t') == 'land' for p in filt):
                    fmsg = 'land'
            added.append({'class': 'DevourAbility', 'java': 'DevourAbility', 'factor': factor,
                          'filter': filt, 'filter_msg': fmsg})
            return True
        if (e := re.fullmatch(r'new ImpendingAbility\((\d+),"(\{[^"]*\})"\)', ','.join(args).strip())):
            k = int(e.group(1))
            added.append({'class': 'EvokeAbility', 'java': 'ImpendingAbility', 'cost': e.group(2),
                          'keyword': 'Impending ' + e.group(1)})
            added.append({'class': 'EntersBattlefieldAbility', 'java': 'EntersBattlefieldAbility', 'effects': [
                {'class': 'ConditionalOneShotEffect', 'condition': {'c': 'impending'},
                 'effect': {'class': 'AddCountersSourceEffect', 'counter': {'name': 'time', 'amount': k}}}]})
            added.append({'class': 'SimpleStaticAbility', 'java': 'SimpleStaticAbility',
                          'effects': [{'class': 'ImpendingTypeEffect'}]})
            added.append({'class': 'TriggeredAbility', 'java': 'BeginningOfEndStepTriggeredAbility', 'optional': False,
                          'on': {'e': 'step_begins', 'step': 'end', 'who': 'you'}, 'condition': {'c': 'impending'},
                          'effects': [{'class': 'RemoveCounterSourceEffect', 'counter': {'name': 'time', 'amount': 1}}]})
            return True
        if (e := re.fullmatch(r'new EvokeAbility\(("\{[^"]*\}")\)', ','.join(args).strip())):
            added.append({'class': 'EvokeAbility', 'java': 'EvokeAbility', 'cost': e.group(1)[1:-1]})
            added.append({'class': 'TriggeredAbility', 'java': 'EntersBattlefieldTriggeredAbility',
                          'on': {'e': 'enters'}, 'condition': {'c': 'evoked'},
                          'effects': [{'class': 'SacrificeSourceEffect'}]})
            return True
        # a Siege: its static reminder, then its "when defeated, exile it and cast it transformed" trigger
        if ','.join(args).strip() == 'new SiegeAbility()':
            added.append({'class': 'SimpleStaticAbility', 'java': 'SiegeAbility', 'effects': [], 'rule': ''})
            added.append({'class': 'TriggeredAbility', 'java': 'SiegeDefeatedTriggeredAbility',
                          'on': {'e': 'siege_defeated'}, 'optional': True,
                          'effects': [{'class': 'SiegeDefeatedEffect'}]})
            return True
        # a Case: its static marker, the initial ability, the "to solve" end step trigger and the solved ability
        if (e := re.fullmatch(r'new CaseAbility\((.*)\)', t.strip_setters(','.join(args)).strip(), re.S)):
            parts = split_args(e.group(1))
            if len(parts) != 3:
                raise Unsupported('CaseAbility ' + e.group(1))
            added.append({'class': 'SimpleStaticAbility', 'java': 'CaseAbility', 'effects': [], 'rule': ''})
            added.append(t.ability(parts[0]))
            added.append({'class': 'TriggeredAbility', 'java': 'CaseSolveAbility',
                          'on': {'e': 'step_begins', 'step': 'end', 'who': 'you'},
                          'condition': {'c': 'and', 'xs': [t.value('condition', parts[1].strip()),
                                                           {'c': 'not', 'x': {'c': 'solved'}}]},
                          'effects': [{'class': 'SolveEffect'}]})
            solved = t.ability(parts[2])
            # (a static solved ability: each of its effects conditional on being solved, Case of the Gateway Express / Locked Hothouse)
            static_solved = solved.get('class') == 'SimpleStaticAbility' and solved.get('effects') and all(
                e.get('class') in ('ConditionalContinuousEffect', 'ConditionalAsThoughEffect')
                and e.get('condition') == {'c': 'solved'}
                for e in solved['effects'])
            # (`withTriggerCondition(SolvedSourceCondition.SOLVED)`, checked only as it triggers: Case of the Shattered Pact)
            if {'c': 'solved'} not in (solved.get('condition'), solved.get('trigger_condition')) and not static_solved:
                raise Unsupported('a solved ability without the solved condition')
            added.append(solved)
            return True
        # a disturbed back face's "if this would be put into a graveyard from anywhere, exile it instead"
        if ','.join(args).strip() == 'DisturbAbility.makeBackAbility()':
            added.append({'class': 'DisturbExileAbility', 'java': 'PutIntoGraveFromAnywhereSourceAbility'})
            return True
        # reconfigure: "attach to target creature you control" and "unattach" for the cost, as a sorcery, and its
        # static (not a creature while attached)
        if (e := re.fullmatch(r'new ReconfigureAbility\("(\{[^"]*\})"\)', ','.join(args).strip())):
            cost = [{'class': 'ManaCost', 'cost': e.group(1)}]
            added.append({'class': 'ActivateAsSorceryActivatedAbility', 'java': 'ReconfigureAbility', 'cost': cost,
                          'effects': [{'class': 'ReconfigureAttachEffect'}],
                          'targets': [t.target('new TargetControlledCreaturePermanent()')]})
            added.append({'class': 'LimitedTimesPerTurnActivatedAbility', 'java': 'ReconfigureUnattachAbility',
                          'cost': [dict(c) for c in cost], 'effects': [{'class': 'ReconfigureUnattachEffect'}],
                          'limit': 4294967295, 'sorcery': True,
                          'condition': {'c': 'attached_matches', 'filter': [{'p': 'type', 't': 'CREATURE'}]}})
            added.append({'class': 'SimpleStaticAbility', 'java': 'SimpleStaticAbility',
                          'effects': [{'class': 'ReconfigureTypeEffect'}]})
            return True
        # enlist: the static ability (the engine asks as the creature attacks)
        if ','.join(args).strip() == 'new EnlistAbility()':
            added.append({'class': 'EnlistAbility'})
            return True
        # For Mirrodin!: when this Equipment enters, a 2/2 red Rebel, then this attached to it
        if ','.join(args).strip() == 'new ForMirrodinAbility()':
            a = t.ability('new EntersBattlefieldTriggeredAbility(new CreateTokenAttachSourceEffect(new RebelRedToken()))')
            a['java'] = 'ForMirrodinAbility'
            added.append(a)
            return True
        # exert: the static ability, then its "when you do" trigger
        if (e := re.fullmatch(r'new ExertAbility\((\w+|new BecomesExertSourceTriggeredAbility\(.*\))(?:,\s*(true|false))?\)', ','.join(args).strip(), re.S)):
            # (`true`: only if it hasn't been exerted this turn, Combat Celebrant)
            added.append({'class': 'ExertOnceAbility', 'java': 'ExertAbility'} if e.group(2) == 'true'
                         else {'class': 'ExertAbility'})
            # (`null`: no trigger of its own, Vizier of the True)
            if e.group(1) != 'null':
                added.append(t.ability(e.group(1)))
            return True
        added.append(t.ability(','.join(args)))
        # an ability's sub-abilities (`addSubAbility`), each listed after it
        if isinstance(added[-1], dict) and added[-1].get('sub_abilities'):
            added[-1] = dict(added[-1])
            added.extend(added[-1].pop('sub_abilities'))
        # decayed: its "when this attacks, sacrifice it at end of combat", listed on its own
        if added[-1].get('class') == 'DecayedAbility':
            added.append({'class': 'TriggeredAbility', 'java': 'AttacksTriggeredAbility', 'on': {'e': 'attacks'},
                          'effects': [{'class': 'SacrificeSourceAtEndOfCombatEffect'}], 'targets': []})
        if added[-1].get('class') == 'MadnessAbility':
            m = added[-1]
            pay = m['cost'] + (f" and {m['life']} life" if m['life'] else '')
            added.append({'class': 'TriggeredAbility', 'java': 'MadnessTriggeredAbility', 'on': {'e': 'madness_exiled'},
                          'effects': [{'class': 'MadnessCastEffect', 'cost': m['cost'], 'life': m['life']}],
                          'targets': [],
                          'rule': f'When this card is exiled this way, you may cast it by paying {pay} instead of '
                                  'putting it into your graveyard.'})
        # bestow: its `BestowTypeEffect` static (an Aura while attached), listed on its own
        if added[-1].get('class') == 'BestowAbility':
            added.append({'class': 'SimpleStaticAbility', 'java': 'SimpleStaticAbility',
                          'effects': [{'class': 'BestowTypeEffect'}], 'rule': ''})
        # prototype: its `PrototypeEffect` static, listed on its own
        if added[-1].get('class') == 'PrototypeAbility':
            added.append({'class': 'SimpleStaticAbility', 'java': 'SimpleStaticAbility', 'effects': [], 'rule': ''})
        # blitz: its "as it enters" part, listed on its own
        if added[-1].get('class') == 'BlitzAbility':
            added.append({'class': 'BlitzEntersAbility', 'java': 'EntersBattlefieldAbility'})
        # foretell: its "look at the face-down card" static, listed on its own
        if added[-1].get('class') == 'ForetellAbility':
            added.append({'class': 'SimpleStaticAbility', 'effects': [], 'rule': ''})
        # offspring: its "when this enters, if its offspring cost was paid" trigger, listed on its own
        if added[-1].get('class') == 'OffspringAbility':
            added.append({'class': 'TriggeredAbility', 'java': 'EntersBattlefieldTriggeredAbility', 'on': {'e': 'enters'},
                          'condition': {'c': 'offspring'}, 'effects': [{'class': 'OffspringEffect'}]})
        return True
    if (m := re.fullmatch(r'Abilities<Ability>\s+(\w+)\s*=\s*new AbilitiesImpl<>\((.*)\)', st, re.S)):
        t.vars[m.group(1)] = [t.ability(a.strip()) for a in split_args(m.group(2)) if a.strip()]
        return True
    if (m := re.fullmatch(r'(\w+)\.add\((.*)\)', st, re.S)) and isinstance(t.vars.get(m.group(1)), list):
        t.vars[m.group(1)].append(t.ability(m.group(2).strip()))
        return True
    if (m := re.fullmatch(r'(?:this\.)?addAbilities\(LevelerCardBuilder\.construct\((.*)\)\)', st, re.S)):
        for la in split_args(m.group(1)):
            la = la.strip()
            lm = re.fullmatch(r'new (?:LevelerCardBuilder\.)?LevelAbility\((.*)\)', la, re.S)
            if not lm:
                raise Unsupported('LevelAbility ' + la[:60])
            largs = [a.strip() for a in split_args(lm.group(1))]
            if len(largs) != 5 or not re.fullmatch(r'\d+', largs[0]) or not re.fullmatch(r'-?\d+', largs[1]) \
                    or not re.fullmatch(r'\d+', largs[3]) or not re.fullmatch(r'\d+', largs[4]):
                raise Unsupported('LevelAbility args ' + la[:60])
            l1, l2, ab_expr, pw, tg = int(largs[0]), int(largs[1]), largs[2], int(largs[3]), int(largs[4])
            ge = {'c': 'value', 'of': {'v': 'source_counters', 'counter': 'level'}, 'cmp': 'OR_GREATER', 'n': l1}
            cond = ge if l2 == -1 else {'c': 'and', 'xs': [
                ge,
                {'c': 'value', 'of': {'v': 'source_counters', 'counter': 'level'}, 'cmp': 'OR_LESS', 'n': l2},
            ]}
            if (am := re.fullmatch(r'new AbilitiesImpl<>\((.*)\)', ab_expr, re.S)):
                ab_items = [t.ability(a.strip()) for a in split_args(am.group(1)) if a.strip()]
            elif isinstance(t.vars.get(ab_expr), list):
                ab_items = t.vars[ab_expr]
            else:
                raise Unsupported('LevelAbility abilities ' + ab_expr[:60])
            for g in ab_items:
                if g.get('class') == 'SimpleStaticAbility' and g.get('effects'):
                    added.append({'class': 'SimpleStaticAbility', 'java': 'SimpleStaticAbility',
                                  'effects': [{'class': 'ConditionalContinuousEffect',
                                               'condition': cond, 'effect': eff}
                                              for eff in g['effects']]})
                else:
                    added.append({'class': 'SimpleStaticAbility', 'java': 'SimpleStaticAbility',
                                  'effects': [{'class': 'ConditionalContinuousEffect',
                                               'condition': cond,
                                               'effect': {'class': 'GainAbilitySourceEffect',
                                                          'ability': g, 'duration': 'WhileOnBattlefield'}}]})
            added.append({'class': 'SimpleStaticAbility', 'java': 'SimpleStaticAbility',
                          'effects': [{'class': 'ConditionalContinuousEffect',
                                       'condition': cond,
                                       'effect': {'class': 'SetBasePowerToughness7bSourceEffect',
                                                  'power': pw, 'toughness': tg, 'duration': 'WhileOnBattlefield'}}]})
        return True
    if re.fullmatch(r'(?:this\.)?flipCard=(?:true|false)', st) or re.fullmatch(r'(?:this\.)?flipCardName="[^"]*"', st) \
            or re.fullmatch(r'(?:this\.)?flipCardTypes\.add\(CardType\.\w+\)', st):
        return True
    if re.fullmatch(r'(?:this\.)?setMaxLevelCounters\(\d+\)', st):
        return True
    if re.fullmatch(r'\w+\.setVariableCostsMinMax\(\d+,\s*(?:\d+|Integer\.MAX_VALUE)\)', st):
        return True
    return False


WHEN_YOU_DO = '<when you do>'
# a delayed trigger's text, from its ability's: the sentence that starts with the phrase (`RULE_FROM + phrase + '>'`)
RULE_FROM = '<rule from:'
# effects of a delayed "at the beginning of the next end step" trigger, by their Java text (`getText`)
NEXT_END_STEP_TEXTS = {
    'new SacrificeSourceEffect()': 'sacrifice {this}',
    # (a threaten's "sacrifice that creature": the creating spell's target, In Thrall to the Pit)
    'new SacrificeTargetEffect("sacrifice that creature")': 'sacrifice that creature',
    # (`DestroyAllEffect`'s text is "destroy all " and the filter's message, "permanent")
    'new DestroyAllEffect(StaticFilters.FILTER_PERMANENT)': 'destroy all permanent',
}


def fill_when_you_do(x, rule):
    """A reflexive trigger without a text of its own (`DoWhenCostPaid`) shows its effects' text: what follows "when
    you do," in its ability's rule; a delayed trigger (`RULE_FROM`), its sentence of the rule"""
    if isinstance(x, dict):
        for k, v in x.items():
            if v == WHEN_YOU_DO:
                m = re.search(r'[Ww]hen you do, (.*)$', rule, re.S)
                # "when you discard a card this way, …" (Serum-Core Chimera): its sentence, without the activation
                # rider that follows it in the ability's rule
                m = m or re.search(r'[Ww]hen you discard a card this way, (.*?)(?: Activate only as a sorcery\.)?$',
                                   rule, re.S)
                if not m:
                    raise Unsupported('a reflexive trigger without a text')
                x[k] = m.group(1)
            elif isinstance(v, str) and v.startswith(RULE_FROM):
                phrase = v[len(RULE_FROM):-1]
                # (`phrase \0 pattern`: the sentence the pattern starts, after the phrase in place of its start)
                phrase, _, pattern = phrase.partition('\x00')
                m = re.search((pattern or re.escape(phrase)) + r'.*?(\.(?=\s|<|$)|$)', rule, re.S | re.I)
                if m:
                    start = re.match(pattern, m.group(0), re.I).end() if pattern else len(phrase)
                    x[k] = phrase + m.group(0)[start:]
                elif not pattern:
                    # delayed triggers whose oracle sentence puts the timing phrase at the end
                    tail = phrase.rstrip(', ')
                    m2 = re.search(r'(?:^|[.<]\s*)([^.<]*' + re.escape(tail) + r'[^.<"]*(?:\.(?=\s|<|"|$)|$))',
                                   rule, re.S | re.I)
                    if not m2:
                        raise Unsupported('a delayed trigger without a text')
                    sent = m2.group(1).strip().lstrip('"').rstrip('.')
                    # strip trailing "at the beginning of the next end step" / "your next upkeep"
                    body = re.sub(r'\s+' + re.escape(tail) + r'$', '', sent, flags=re.I).strip()
                    prefix = ''
                    if (mc := re.match(r'^(\{[^:]+\}:\s*)(.+)$', body)):
                        prefix, body = mc.group(1), mc.group(2)
                    elif (ml := re.match(r'^[+\u2212-]\d+:\s*(.+)$', body)):
                        body = ml.group(1)
                    else:
                        # strip leading "When ... dies, " / "Whenever ... dies, " / "When ... discard ..., "
                        body = re.sub(r'^(?:When|Whenever)\s+[^,]+,\s*', '', body)
                    if body:
                        body = body[0].lower() + body[1:]
                    if body == "return it to its owner's hand" and 'target creature you control' in rule.lower():
                        body = "return target creature you control to its owner's hand"
                    if [e.get('class') for e in x.get('effects', [])] == ['PhaseOutTargetEffect']:
                        body = re.sub(r'\bother (target planeswalkers)\b', r'\1', body)
                    x[k] = prefix + phrase + body + '.'
                else:
                    raise Unsupported('a delayed trigger without a text')
            else:
                fill_when_you_do(v, rule)
    elif isinstance(x, list):
        for v in x:
            fill_when_you_do(v, rule)


# the static effects the engine reads inside a `ConditionalContinuousEffect` (an anchor word's static ability)
ANCHOR_STATICS = {'GainAbilitySourceEffect', 'BoostSourceEffect', 'BoostControlledEffect', 'GainAbilityControlledEffect',
                  'GainAbilityAllEffect', 'BoostAllEffect', 'CardStatic'}


def mode_choice(arg):
    """`ModeChoice.KHANS` -> its name, "Khans" (`ModeChoice.toString`)"""
    m = re.fullmatch(r'ModeChoice\.(\w+)', arg.strip())
    names = dict(re.findall(r'^    (\w+)\("([^"]*)"\)', open(os.path.join(
        ROOT, 'Mage', 'src', 'main', 'java', 'mage', 'constants', 'ModeChoice.java')).read(), re.M))
    if not m or m.group(1) not in names:
        raise Unsupported('mode choice ' + arg)
    return names[m.group(1)]


# a jump-start's cost until the card's mana cost is known (`JumpStartAbility(this)`)
JUMP_START = object()


def flatten_composite_costs(x):
    """A `CompositeCost` in a list of costs becomes its parts, in order (one anywhere else stays, and the engine
    doesn't read it)"""
    if isinstance(x, dict):
        # "you may pay {1} and exile a card": the mana is paid first (`CompositeCost.pay`)
        if x.get('class') in ('DoIfCostPaid', 'DoWhenCostPaid') and any(
                isinstance(c, dict) and c.get('class') == 'CompositeCost' and c['costs'][0].get('class') == 'ManaCost'
                for c in x.get('cost', [])):
            x['mana_first'] = True
        if x.get('class') == 'OrCost':
            # keep CompositeCost intact inside OrCost so each branch stays a single choice
            return x
        for k, v in x.items():
            x[k] = flatten_composite_costs(v)
    elif isinstance(x, list):
        out = []
        for v in x:
            v = flatten_composite_costs(v)
            if isinstance(v, dict) and v.get('class') == 'CompositeCost':
                out += v['costs']
            else:
                out.append(v)
        return out
    return x


def in_java_order(java_abilities, added):
    """The abilities in Java's order (decision logs number them so), each matched to one the constructor added"""
    abilities = []
    for fact in java_abilities:
        if fact['class'] in IMPLICIT:
            abilities.append({'class': fact['class']})
            continue
        # a permanent's gift: `GiftAbility` adds the hidden "when this permanent enters, if the gift was promised, they
        # get it" trigger right after itself (Scrapshooter)
        if fact['class'] == 'EntersBattlefieldTriggeredAbility' and fact.get('rule_hidden') \
                and fact['rule'].startswith('When this permanent enters, if the gift was promised, ') \
                and abilities and abilities[-1].get('class') == 'GiftAbility':
            abilities.append({'class': 'TriggeredAbility', 'on': {'e': 'enters'}, 'effects': [{'class': 'GiveGiftEffect'}],
                              'optional': False, 'condition': {'c': 'gift_promised'}, 'rule': fact['rule']})
            continue
        if fact['class'] == 'HauntExileAbility' and any(a['class'] == 'HauntAbility' for a in abilities + added):
            continue
        if fact['class'] == 'SquadTriggerAbility':
            abilities.append({'class': 'TriggeredAbility', 'on': {'e': 'squad_enters'},
                              'effects': [{'class': 'SquadEffectETB'}], 'optional': False, 'rule': fact['rule']})
            continue
        match = next((a for a in added if a.get('java', a['class']) == fact['class']), None)
        if match is None:
            raise Unsupported('ability ' + fact['class'] + ' (added by another ability)')
        added.remove(match)
        if match.pop('java', None) or match['class'] in ABILITIES:
            match['rule'] = fact['rule']
        # an anchor word's ability: the gained ability's own rule ("&bull Khans &mdash; " + its rule)
        if match.pop('anchor', None):
            match['rule'] = re.sub(r'^&bull \w+ &mdash; ', '', match['rule'])
        # a station level's trigger: the gained ability's own rule (after "STATION N+<br>")
        if match.pop('station', None):
            match['rule'] = re.sub(r'^STATION \d+\+<br>', '', match['rule'])
        # max speed: the gained ability's own rule (after "Max speed &mdash; ")
        if match.pop('max_speed', None):
            match['rule'] = re.sub(r'^Max speed &mdash; ', '', match['rule'])
        if match.pop('max_speed_grant', None):
            match['effects'][0]['effect']['ability']['rule'] = re.sub(r'^Max speed &mdash; ', '', match['rule'])
        # a station level's granted ability(ies): lines after "STATION N+<br>" excluding pure keywords and P/T
        if match.pop('station_grant', None):
            body = re.sub(r'^STATION \d+\+<br>', '', match['rule'])
            granted = [e['effect']['ability'] for e in match.get('effects', [])
                       if e.get('effect', {}).get('class') == 'GainAbilitySourceEffect'
                       and e['effect']['ability'].get('class') not in KEYWORDS]
            if len(granted) == 1 and '<br>' not in body:
                granted[0]['rule'] = body
            else:
                parts = [p.strip() for p in body.split('<br>') if p.strip()
                         and not re.fullmatch(r'\d+/\d+', p.strip())
                         and (':' in p or '.' in p or ',' in p or ' ' in p)]
                if len(parts) == len(granted):
                    for g, p in zip(granted, parts):
                        g['rule'] = p
        fill_when_you_do(match, fact['rule'])
        abilities.append(match)
    if added:
        raise Unsupported('abilities Java does not list: ' + ', '.join(a['class'] for a in added))
    return abilities


def card_values(source):
    """`DynamicValue` fields (`private static final DynamicValue xValue = new …;`) -> their texts, by name"""
    return {m.group(1): canonical(m.group(2))
            for m in re.finditer(r'static final \w*(?:Value|Count) (\w+)\s*=\s*(.*?);', source, re.S)}


def card_conditions(source):
    """condition fields (`private static final Condition condition = new …;`) -> their texts, by name"""
    # (a line comment inside one is left out: Mind Meanderer's "// Jace subtype is only valid on a Planeswalker")
    return {m.group(1): canonical(re.sub(r'//[^\n"]*\n', '\n', m.group(2)))
            for m in re.finditer(r'static final \w*Condition (\w+)\s*=\s*(.*?);', source, re.S)}


def split_statements(text):
    """a block's statements, split at the semicolons outside parentheses, braces and string literals"""
    out, depth, start, quote, escaped = [], 0, 0, False, False
    for i, c in enumerate(text):
        if escaped:
            escaped = False
        elif quote and c == '\\':
            escaped = True
        elif c == '"':
            quote = not quote
        elif quote:
            continue
        elif c in '({[':
            depth += 1
        elif c in ')}]':
            depth -= 1
        elif c == ';' and depth == 0:
            out.append(text[start:i])
            start = i + 1
    out.append(text[start:])
    return [a.strip() for a in out if a.strip()]


def closed(text):
    """whether every parenthesis opened in `text` (outside quotes) closes in it"""
    depth, quoted = 0, False
    for ch in text:
        if ch == '"':
            quoted = not quoted
        elif not quoted and ch in '()':
            depth += 1 if ch == '(' else -1
            if depth < 0:
                return False
    return depth == 0


def balanced(call):
    """whether `new X(…)`'s first parenthesis closes at its end (the text is one call, not a chain)"""
    depth, quoted = 0, False
    start = call.index('(')
    for i, ch in enumerate(call[start:], start):
        if ch == '"':
            quoted = not quoted
        elif not quoted and ch == '(':
            depth += 1
        elif not quoted and ch == ')':
            depth -= 1
            if depth == 0:
                return i == len(call) - 1
    return False


def token(cls):
    """A token class from Mage/…/permanent/token: name, types, colors, subtypes, power/toughness, abilities (in the
    order and with the rule texts of its facts, `token:<class>`)"""
    path = os.path.join(TOKENS, cls + '.java')
    if not os.path.exists(path):
        raise Unsupported('no token class ' + cls)
    source = open(path).read()
    m = re.search(r'public ' + cls + r'\(\)\s*\{(.*?)\n    \}', source, re.S)
    if not m:
        raise Unsupported('token constructor ' + cls)
    # `this(0)`: the X/X constructor with X = 0 (SharkToken); the engine sets X as it creates one
    if (n := re.fullmatch(r'\s*this\((\d+)\);\s*', m.group(1))):
        m = re.search(r'public ' + cls + r'\(int (\w+)\)\s*\{(.*?)\n    \}', source, re.S)
        if not m:
            raise Unsupported('token constructor ' + cls)
        # (not a field of the same name: PurphorossInterventionToken's `this.power = new MageInt(power)`)
        m = re.match(r'(.*)', re.sub(r'(?<!\.)\b' + m.group(1) + r'\b', n.group(1), m.group(2)), re.S)
    # `this(1, 1)`: the power and toughness constructor with those values (RitualOfTheReturnedZombieToken); a handler
    # sets others as it creates one
    elif (n := re.fullmatch(r'\s*this\((\d+),\s*(\d+)\);\s*', m.group(1))):
        m = re.search(r'public ' + cls + r'\(int (\w+),\s*int (\w+)\)\s*\{(.*?)\n    \}', source, re.S)
        if not m:
            raise Unsupported('token constructor ' + cls)
        # (only where they're used as values: the parameters may be named `power` and `toughness`)
        body = re.sub(r'MageInt\(\s*' + m.group(1) + r'\s*\)', 'MageInt(' + n.group(1) + ')', m.group(3))
        m = re.match(r'(.*)', re.sub(r'MageInt\(\s*' + m.group(2) + r'\s*\)', 'MageInt(' + n.group(2) + ')', body),
                     re.S)
    # `this((String) null)`: the set-code constructor, whose code is only the image
    if re.fullmatch(r'\s*this\(\(String\)\s*null\);\s*', m.group(1)):
        m = re.search(r'public ' + cls + r'\(String \w+\)\s*\{(.*?)\n    \}', source, re.S)
        if not m:
            raise Unsupported('token constructor ' + cls)
    out = {'types': [], 'colors': [], 'subtypes': [], 'abilities': []}
    subtypes = subtype_names()
    colors = {'White': 'W', 'Blue': 'U', 'Black': 'B', 'Red': 'R', 'Green': 'G'}
    body = m.group(1)
    # a filter made in the constructor (`FilterCard filter = new FilterCard(…); filter.add(…);`: the Rekindling
    # Phoenix token's): read as a filter field, its statements left out of the body
    fsource = source
    for d in re.finditer(r'\n(\s*)(Filter\w+ (\w+)\s*=\s*new Filter\w+\(.*?\);)', body, re.S):
        fsource = fsource.replace(d.group(0), '\n' + d.group(1) + 'static final ' + d.group(2), 1)
        body = body.replace(d.group(0), '', 1)
        body = re.sub(r'\n\s*' + d.group(3) + r'\.add\((?:[^;]|;(?!\s*\n))*\);', '', body)
    t = Translator(declared_filters(fsource, subtypes), card_conditions(source), subtypes, card_values(source))
    # the token file's own classes: a handler named for them (`BelzenlokDemonToken.BelzenlokDemonTokenEffect`)
    t.source = source
    added = []
    # a cost made first and given its text (the Gold token's "Sacrifice this artifact"): written in where it's used
    for c in re.finditer(r'\n\s*Cost (\w+)\s*=\s*(new \w+\(\));\s*\n\s*\1\.setText\("[^"]*"\);', body):
        body = body.replace(c.group(0), '').replace('(' + c.group(1) + ')', '(' + c.group(2) + ')')
    for st in statements(body):
        st = re.sub(r'^this\.(?=(?:cardType|color|subtype|supertype|power|toughness|startingLoyalty)\b)', '', st)
        # (the description isn't read: SpiritXXToken's is char arithmetic, `amount + '/' + amount + "…"`,
        # ZombieStarToken's `String.valueOf(zPower) + '/' + …`)
        if (n := re.fullmatch(r"""super\("([^"]+)",(?:".*"|\d+\s*\+\s*'/'\s*\+\s*\d+\s*\+\s*".*"|"""
                              r"""String\.valueOf\(\w+\)\s*\+\s*'/'\s*\+\s*String\.valueOf\(\w+\)\s*\+\s*".*")\)""", st)):
            out['name'] = n.group(1)
        elif (n := re.fullmatch(r'(?:this\.)?cardType\.add\(CardType\.(\w+)\)', st)):
            out['types'].append(n.group(1))
        elif (n := re.fullmatch(r'color\.set(\w+)\(true\)', st)):
            out['colors'].append(colors[n.group(1)])
        # `color.setColor(ObjectColor.RED)` (MinotaurToken)
        elif (n := re.fullmatch(r'color\.setColor\(ObjectColor\.(WHITE|BLUE|BLACK|RED|GREEN)\)', st)):
            out['colors'].append(colors[n.group(1).capitalize()])
        elif (n := re.fullmatch(r'subtype\.add\((SubType\.\w+(?:,SubType\.\w+)*)\)', st)):
            out['subtypes'].extend(subtypes[x.split('.')[1]] for x in n.group(1).split(','))
        elif (n := re.fullmatch(r'supertype\.add\(SuperType\.(\w+)\)', st)):
            out.setdefault('supertypes', []).append(n.group(1))
        elif (n := re.fullmatch(r'(power|toughness)=new MageInt\((\d+)\)', st)):
            out[n.group(1)] = int(n.group(2))
        elif (n := re.fullmatch(r'(?:this\.)?startingLoyalty=(\d+)', st)):
            out['loyalty'] = int(n.group(1))
        elif (n := re.fullmatch(r'(?:this\.)?manaCost=new ManaCostsImpl<>\("([^"]*)"\)', st)):
            out['cost'] = n.group(1)
        # a double-faced token's back face (the Incubator's Phyrexian)
        elif (n := re.fullmatch(r'(?:this\.)?backFace=new (\w+Token)\(\)', st)):
            out['back'] = token(n.group(1))
        # Changeling on a token (Personify's Shapeshifter): every creature type, as on a card
        elif re.fullmatch(r'(?:this\.)?addAbility\(new ChangelingAbility\(\)\)', st):
            out['all_creature_types'] = True
            added.append({'class': 'ChangelingAbility'})
        elif not ability_statement(t, st, added):
            raise Unsupported('token statement ' + st)
    if added:
        if 'token:' + cls not in FACTS:
            raise Unsupported('no token facts ' + cls)
        out['abilities'] = in_java_order(FACTS['token:' + cls], added)
    if EXTRA.get('token:' + cls, {}).get('images'):
        out['images'] = EXTRA['token:' + cls]['images']
    out['class'] = cls
    return out


def balanced_args(source, start):
    """the text inside the parentheses that open at `start`"""
    depth, i = 0, start
    while i < len(source):
        if source[i] == '(':
            depth += 1
        elif source[i] == ')':
            depth -= 1
            if depth == 0:
                return source[start + 1:i]
        elif source[i] == '"':
            i = source.index('"', i + 1)
        i += 1
    raise Unsupported('unbalanced hint')


NAMED_HINTS = {'CanPlayAdditionalLandsHint', 'DayNightHint', 'ClassLevelHint', 'OpenSideboardHint',
               'OpponentsLostLifeHint', 'CreaturesYouControlHint', 'RaidHint', 'MyTurnHint', 'MorbidHint',
               'FerociousHint', 'LandsYouControlHint', 'BargainCostWasPaidHint', 'TeamworkCostWasPaidHint',
               'ProwlCostWasPaidHint', 'CurrentDungeonHint'}


def _cond_hint(c, text):
    return {'h': 'condition', 'condition': CONDITIONS[c], 'icons': True, 'trueText': text, 'falseText': text}


# the named hints that are a condition or a value hint (`RaidHint` is "You attacked this turn")
NAMED_AS = {
    'OpponentsLostLifeHint': _cond_hint('OpponentsLostLifeCondition.instance', 'An opponent lost life this turn'),
    'RaidHint': _cond_hint('RaidCondition.instance', 'You attacked this turn'),
    'MyTurnHint': _cond_hint('MyTurnCondition.instance', "It's your turn"),
    'MorbidHint': _cond_hint('MorbidCondition.instance', 'A creature died this turn'),
    'FerociousHint': _cond_hint('FerociousCondition.instance', 'You control a creature with power 4+'),
    'CreaturesYouControlHint': {'h': 'value', 'name': 'Creatures you control',
                                'value': {'v': 'permanents', 'filter': COUNT_FILTERS['CreaturesYouControlCount.PLURAL']}},
    'LandsYouControlHint': {'h': 'value', 'name': 'Lands you control',
                            'value': {'v': 'permanents', 'filter': COUNT_FILTERS['LandsYouControlCount.instance']}},
}


def card_hints(name, subtypes, abilities=None):
    """The hints a card's view shows in a game (`CardUtil.getCardRulesWithAdditionalInfo`), in Java's order: from its
    facts (each ability's hints, their texts), with the conditions and values from its source (`addHint(…)`);
    `abilities`: the facts of other abilities of the card (a room's halves')"""
    if abilities is None:
        abilities = EXTRA.get(name, {}).get('abilities', [])
    descs = [(a['class'], h) for a in abilities for h in a.get('hints', [])]
    if not descs:
        return []
    # hints an ability class adds itself, with nothing in the card's source
    own = []
    for ability, d in descs:
        if d['class'] in NAMED_AS:
            own.append(NAMED_AS[d['class']])
        elif d['class'] in NAMED_HINTS:
            own.append({'h': 'named', 'name': d['class']})
        elif ability in ABILITY_HINTS:
            own.append(dict(ABILITY_HINTS[ability](d), name=d.get('name', '')) if d['class'] == 'ValueHint'
                       else ABILITY_HINTS[ability](d))
        else:
            own.append(None)
    if all(o is not None for o in own):
        return own
    try:
        source = open(card_path(name)).read()
    except (Unsupported, OSError):
        return [{'h': 'unknown', 'of': d['class'], 'why': 'no source'} for d in descs]
    fields = {m.group(1): canonical(m.group(2)) for m in
              re.finditer(r'(?:private|public)\s+static\s+final\s+\w*Hint\s+(\w+)\s*=\s*(.*?);\n', source, re.S)}
    exprs = [canonical(balanced_args(source, m.end() - 1)) for m in re.finditer(r'\baddHint\(', source)]
    exprs = [fields.get(e, e) for e in exprs]
    t = Translator(declared_filters(source, subtypes), card_conditions(source), subtypes, card_values(source))
    out = []
    for (ability, d), o in zip(descs, own):
        cls = d['class']
        if o is not None:
            if exprs and exprs[0] == cls + '.instance':
                exprs.pop(0)
            out.append(o)
            continue
        expr = exprs.pop(0) if exprs else ''
        try:
            out.append(hint_of(t, expr, d))
        except Unsupported as e:
            out.append({'h': 'unknown', 'of': cls, 'why': str(e)})
    return HINTS_AS_VERIFIED.get(name, out)


# cards verified before a hint of theirs could be read keep the hints they were verified with (a fixed list, not
# verified.txt, so regenerating never changes a verified card)
HINTS_AS_VERIFIED = {'All-Fates Scroll': [{'h': 'unknown', 'of': 'ValueHint', 'why': 'hint value xValue'}]}


def hint_of(t, expr, d):
    texts = {k: d[k] for k in ('trueText', 'falseText', 'trueColor', 'falseColor') if k in d}
    icons = d.get('useIcons', 'true') == 'true'
    if (m := re.fullmatch(r'new (?:ConditionHint|ConditionPermanentHint)\((.*)\)', expr, re.S)):
        cond = split_args(m.group(1))[0]
        return dict({'h': 'condition', 'condition': t.condition(cond), 'icons': icons}, **texts)
    # (a hint's `Value` must be a dynamic value: a plain number, `OpponentsCount` in a duel, is left unknown)
    def hint_value(v):
        a = t.amount(v)
        if not isinstance(a, dict):
            raise Unsupported('hint value ' + v)
        return a
    if (m := re.fullmatch(r'new ValueHint\((".*?"),(.*)\)', expr, re.S)):
        return {'h': 'value', 'name': d.get('name', json.loads(m.group(1))), 'value': hint_value(m.group(2))}
    if (m := re.fullmatch(r'(.+)\.getHint\(\)', expr, re.S)):
        inner = m.group(1)
        if d['class'] == 'ValueHint':
            if inner in HINT_VALUES:
                return {'h': 'value', 'name': d['name'], 'value': HINT_VALUES[inner]}
            # (left unknown, as the verified descend cards' hints were before the value was read: wave 19c)
            if inner == 'DescendedThisTurnCount':
                raise Unsupported('hint value ' + inner)
            for v in (inner, inner + '.instance'):
                try:
                    return {'h': 'value', 'name': d['name'], 'value': hint_value(v)}
                except Unsupported:
                    pass
            raise Unsupported('hint value ' + inner)
        for c in (inner, inner + '.instance'):
            try:
                return dict({'h': 'condition', 'condition': t.condition(c), 'icons': icons}, **texts)
            except Unsupported:
                pass
        raise Unsupported('hint condition ' + inner)
    if d['class'] == 'CardTypesInGraveyardHint' or expr == 'CardTypesInGraveyardCount.ALL.getHint()':
        return {'h': 'value', 'name': 'Card types in graveyards', 'value': {'v': 'card_types_in_graveyards'}}
    raise Unsupported('hint ' + expr[:80])


NOT_GAINED_LIFE = {'c': 'not', 'x': {'c': 'you_gained_life'}}
YOURS = {'p': 'controller', 'who': 'you'}
# the values whose `getHint()` a card adds (`LessonsInGraveCondition.getHint()` counts Lessons)
HINT_VALUES = {
    'LessonsInGraveCondition': {'v': 'cards_in_graveyard', 'filter': [{'p': 'subtype', 's': 'Lesson'}]},
    'ControllerGainedLifeCount': {'v': 'life_gained'},
    'LegendaryCreatureCostAdjuster': {'v': 'permanents', 'filter': [{'p': 'type', 't': 'CREATURE'},
                                                                    {'p': 'supertype', 's': 'LEGENDARY'}, YOURS]},
}
# the hints an ability class adds (by its facts): `DelveAbility` counts your graveyard…
ABILITY_HINTS = {
    'AffinityAbility': lambda d: {'h': 'value', 'value': {'v': 'permanents', 'filter': [
        {'p': 'subtype', 's': d['name'].removesuffix(' you control').removesuffix('s')}, YOURS]}},
    'AffinityForArtifactsAbility': lambda d: {'h': 'value', 'value': {'v': 'permanents', 'filter': [
        {'p': 'type', 't': 'ARTIFACT'}, YOURS]}},
    'DelveAbility': lambda d: {'h': 'value', 'value': {'v': 'cards_in_graveyard', 'filter': []}},
    'ConvokeAbility': lambda d: {'h': 'value', 'value': {'v': 'permanents', 'filter': [
        {'p': 'type', 't': 'CREATURE'}, YOURS, {'p': 'tapped', 'v': False}]}},
    'DrawNthCardTriggeredAbility': lambda d: {'h': 'value', 'value': {'v': 'cards_drawn'}},
    'ExpendTriggeredAbility': lambda d: {'h': 'value', 'value': {'v': 'mana_expended'}},
    'GainLifeFirstTimeTriggeredAbility': lambda d: {'h': 'condition', 'condition': NOT_GAINED_LIFE, 'icons': True,
                                                    'trueText': d['trueText'], 'falseText': d['falseText']},
    'CatCollectorTriggeredAbility': lambda d: {'h': 'condition', 'condition': NOT_GAINED_LIFE, 'icons': True,
                                               'trueText': d['trueText'], 'falseText': d['falseText']},
}


def school_pool():
    names = set()
    for f in glob.glob(os.path.join(ROOT, 'Mage.Server', 'career-src', 'pioneer', '*.txt')) + \
            glob.glob(os.path.join(ROOT, 'Mage.Server', 'career-src', 'standard', '*.txt')) + \
            glob.glob(os.path.join(ROOT, 'rust', 'crates', 'playmat-engine', 'shadow-decks', '*', '*.txt')):
        for line in open(f):
            line = line.strip()
            m = re.match(r'(?:SB:\s*)?(\d+)\s+(.+?)(\s+\(.*)?$', line)
            if line and not line.startswith('#') and m:
                names.add(m.group(2).strip())
    return sorted(names)


PIONEER_POOL = os.path.join(ROOT, 'rust', 'crates', 'playmat-engine', 'cards', 'pioneer-pool.txt')
# the Career decks' cards outside the Pioneer pool (wave 18)
CAREER_POOL = os.path.join(ROOT, 'rust', 'crates', 'playmat-engine', 'cards', 'career-pool.txt')
# most-played non-Pioneer cards on production (server logs, replays, decks, ladder)
SERVER_POOL = os.path.join(ROOT, 'rust', 'crates', 'playmat-engine', 'cards', 'server-pool.txt')
# all remaining non-Alchemy cards in Mage.Sets
FULL_POOL = os.path.join(ROOT, 'rust', 'crates', 'playmat-engine', 'cards', 'full-pool.txt')


def engine_pool():
    """The cards the engine takes in: the school and shadow decks' (`school_pool`), every Pioneer-legal card
    (`cards/pioneer-pool.txt`), the Career decks' cards outside it (`cards/career-pool.txt`), and the most-played
    server cards outside them (`cards/server-pool.txt`). Being in the engine isn't being trusted: `cards/verified.txt`
    decides which games go to Rust."""
    names = set(school_pool())
    for pool in (PIONEER_POOL, CAREER_POOL, SERVER_POOL, FULL_POOL):
        if os.path.exists(pool):
            names.update(l.strip() for l in open(pool) if l.strip() and not l.startswith('#'))
    return sorted(names)


# report every unsupported statement of a card, not just the first (PLAYMAT_ALL_ERRORS=1)
ALL_ERRORS = os.environ.get('PLAYMAT_ALL_ERRORS') == '1'

# every card's and token's facts, by name (tokens as `token:<class>`)
FACTS = {}
# the rest of each fact (a card's set, a token's images)
EXTRA = {}


def card_path(card_name):
    cls = class_name(card_name)
    path = os.path.join(SETS, cls[0].lower(), cls + '.java')
    if not os.path.exists(path) and ' // ' in card_name:
        # a split card (a Room) is named after both halves
        cls = ''.join(class_name(n) for n in card_name.split(' // '))
        path = os.path.join(SETS, cls[0].lower(), cls + '.java')
    if not os.path.exists(path) and card_name in set_card_classes():
        cls = set_card_classes()[card_name]
        path = os.path.join(SETS, cls[0].lower(), cls + '.java')
    return path


_SET_CARD_CLASSES = None


def set_card_classes():
    """card name -> its class, from the sets' `SetCardInfo` lines (commented-out ones too)"""
    global _SET_CARD_CLASSES
    if _SET_CARD_CLASSES is None:
        _SET_CARD_CLASSES = {}
        pat = re.compile(r'new SetCardInfo\("((?:[^"\\]|\\.)*)",[^;]*?mage\.cards\.\w\.(\w+)\.class')
        for f in sorted(glob.glob(os.path.join(ROOT, 'Mage.Sets', 'src', 'mage', 'sets', '*.java'))):
            for m in pat.finditer(open(f, encoding='utf-8').read()):
                _SET_CARD_CLASSES.setdefault(m.group(1), m.group(2))
    return _SET_CARD_CLASSES


EMBLEMS = os.path.join(ROOT, 'Mage', 'src', 'main', 'java', 'mage', 'game', 'command', 'emblems')


def emblem(cls):
    """An emblem class from Mage/…/command/emblems: its abilities (with the rule texts of its facts, `emblem:<class>`)"""
    path = os.path.join(EMBLEMS, cls + '.java')
    if not os.path.exists(path):
        raise Unsupported('no emblem class ' + cls)
    source = open(path).read()
    m = re.search(r'public ' + cls + r'\(\)\s*\{(.*?)\n    \}', source, re.S)
    if not m:
        raise Unsupported('emblem constructor ' + cls)
    subtypes = subtype_names()
    filters = declared_filters(source, subtypes)
    # filters the constructor declares for itself
    body = m.group(1)
    for f in re.finditer(r'(?:final )?Filter\w+ (\w+)\s*=\s*new (Filter\w+)\((.*?)\);', body, re.S):
        adds = [canonical(p) for p in re.findall(r'\b' + f.group(1) + r'\.add\((.*?)\);', body, re.S)]
        filters[f.group(1)] = filter_object(f.group(2), split_args(canonical(f.group(3))), adds, subtypes)
    t = Translator(filters, card_conditions(source), subtypes)
    # (the emblem file's own classes may have handlers: `card_handlers.find` reads its outer class)
    t.source = source
    out = {'types': [], 'abilities': []}
    added = []
    for st in statements(body):
        if (n := re.fullmatch(r'(?:final )?Filter\w+ (\w+)=new Filter.*', st) or re.fullmatch(r'(\w+)\.add\(.*\)', st)) \
                and n.group(1) in filters:
            continue
        st = re.sub(r'^this\.getAbilities\(\)\.add\((.*)\)$', r'this.addAbility(\1)', st)
        st = re.sub(r'^getAbilities\(\)\.add\((.*)\)$', r'this.addAbility(\1)', st)
        if (n := re.fullmatch(r'super\("([^"]+)"\)', st)):
            out['name'] = n.group(1)
        elif not ability_statement(t, st, added):
            raise Unsupported('emblem statement ' + st)
    if 'emblem:' + cls not in FACTS:
        raise Unsupported('no emblem facts ' + cls)
    out['abilities'] = in_java_order(FACTS['emblem:' + cls], added)
    if EXTRA.get('emblem:' + cls, {}).get('images'):
        out['images'] = EXTRA['emblem:' + cls]['images']
    return out


DUNGEONS = os.path.join(ROOT, 'Mage', 'src', 'main', 'java', 'mage', 'game', 'command', 'dungeons')
# the dungeons a player can choose to venture into (`Dungeon.dungeonNames`; the Undercity is the initiative's)
DUNGEON_CLASSES = ['TombOfAnnihilationDungeon', 'LostMineOfPhandelverDungeon', 'DungeonOfTheMadMageDungeon']
VENTURE = ('VentureIntoTheDungeonEffect', 'CompletedDungeon')


def dungeon(cls):
    """A dungeon class from Mage/…/command/dungeons, as a card the engine puts in the command zone: its rooms (name and
    the rooms each leads to, in the order it adds them) and each room's triggered ability ("when you enter this room",
    `RoomTriggeredAbility`), with the rule texts of its facts (`dungeon:<class>`)"""
    path = os.path.join(DUNGEONS, cls + '.java')
    if not os.path.exists(path):
        raise Unsupported('no dungeon class ' + cls)
    source = open(path).read()
    m = re.search(r'public ' + cls + r'\(\)\s*\{(.*?)\n    \}', source, re.S)
    if not m:
        raise Unsupported('dungeon constructor ' + cls)
    subtypes = subtype_names()
    t = Translator(declared_filters(source, subtypes), card_conditions(source), subtypes)
    # (the dungeon file's own classes have handlers: `card_handlers.find` reads its outer class)
    t.source = source
    card_handlers.SOURCE = source
    out = {'name': '', 'class': cls, 'types': [], 'abilities': [], 'rooms': []}
    rooms, order = {}, []
    for st in statements(m.group(1)):
        if (n := re.fullmatch(r'super\("([^"]+)"\)', st)):
            out['name'] = n.group(1)
        elif (n := re.fullmatch(r'DungeonRoom (\w+)=new DungeonRoom\(("[^"]+")(?:,(.*))?\)', st, re.S)):
            effects = [t.effect(e) for e in split_args(n.group(3) or '')]
            rooms[n.group(1)] = {'name': json.loads(n.group(2)), 'effects': effects, 'targets': [], 'next': []}
        elif (n := re.fullmatch(r'(\w+)\.addTarget\((.*)\)', st, re.S)) and n.group(1) in rooms:
            rooms[n.group(1)]['targets'].append(t.target(n.group(2)))
        elif (n := re.fullmatch(r'(\w+)\.addNextRoom\((\w+)\)', st)) and n.group(1) in rooms:
            rooms[n.group(1)]['next'].append(n.group(2))
        elif (n := re.fullmatch(r'this\.addRoom\((\w+)\)', st)) and n.group(1) in rooms:
            order.append(n.group(1))
        else:
            raise Unsupported('dungeon statement ' + st)
    facts = FACTS.get('dungeon:' + cls)
    if facts is None:
        raise Unsupported('no dungeon facts ' + cls)
    if len(facts) != len(order):
        raise Unsupported('dungeon facts ' + cls)
    for i, (var, fact) in enumerate(zip(order, facts)):
        r = rooms[var]
        out['rooms'].append({'name': r['name'], 'next': [order.index(x) for x in r['next']]})
        out['abilities'].append({'class': 'TriggeredAbility', 'on': {'e': 'room_entered', 'room': i},
                                 'effects': r['effects'], 'targets': r['targets'], 'optional': False,
                                 'rule': fact['rule']})
    images = EXTRA.get('dungeon:' + cls, {}).get('images') or {}
    # (one image each: `setSourceObjectAndInitImage` picks it without the game's random)
    out['set'] = sorted(images)[0] if images else ''
    strip_java(out)
    return out


def ventures(source):
    """whether a card's source ventures into the dungeon or cares about completing one"""
    return any(v in source for v in VENTURE)


def emblem_classes(names):
    """The emblem classes the pool's cards give (`new XEmblem()`), for the facts"""
    out = set()
    for name in names:
        try:
            source = open(card_path(name)).read()
        except (Unsupported, OSError):
            continue
        out.update(m.group(1) for m in re.finditer(r'new (\w+Emblem)\(\)', source)
                   if os.path.exists(os.path.join(EMBLEMS, m.group(1) + '.java')))
    return sorted(out)


def token_classes(names):
    """The token classes the pool's cards create (`new XToken()`), for the facts"""
    out = set()
    for name in names:
        try:
            source = open(card_path(name)).read()
        except (Unsupported, OSError):
            continue
        for m in re.finditer(r'new (\w+Token)\((?:\w+)?\)|(\w+Token)::new', source):
            cls = m.group(1) or m.group(2)
            if os.path.exists(os.path.join(TOKENS, cls + '.java')):
                out.add(cls)
        # the Army tokens amass makes
        for sub in re.findall(r'new AmassEffect\([^;]*?SubType\.(ORC|ZOMBIE|SLIVER|GOBLIN)', source):
            out.add(sub.title() + 'ArmyToken')
        if 'InvestigateEffect' in source:
            out.add('ClueArtifactToken')
        # tokens a keyword makes
        if 'MobilizeAbility' in source:
            out.add('RedWarriorToken')
        if 'RecruitEffect' in source:
            out.add('HumanSoldierToken')
        if 'AfterlifeAbility' in source:
            out.add('WhiteBlackSpiritToken')
        if 'FabricateAbility' in source:
            out.add('ServoToken')
        if 'JobSelectAbility' in source:
            out.add('HeroToken')
        if 'IncubateEffect' in source:
            out.update(('IncubatorToken', 'Phyrexian00Token'))
        if 'EndureSourceEffect' in source:
            out.update(('NoFlyingSpiritWhite11Token', 'NoFlyingSpiritWhite22Token', 'NoFlyingSpiritWhite33Token',
                        'SpiritXXToken'))
        if 'EmpowerJaceEffect' in source:
            out.add('JacePlaneswalkerToken')
        for role in re.findall(r'RoleType\.(\w+)', source):
            out.add(role.title().replace('_', '') + 'RoleToken')
    # the tokens per-card handlers declare (`.tokens(&[…])`: Quartzwood Crasher's `new DinosaurBeastToken(x)`)
    out.update(t for h in card_handlers.handlers().values() for t in h['tokens'])
    # the tokens the dungeons' rooms make
    for cls in DUNGEON_CLASSES:
        for m in re.finditer(r'new (\w+Token)\(\)', open(os.path.join(DUNGEONS, cls + '.java')).read()):
            out.add(m.group(1))
    return sorted(out)


def defending_player_targets(card):
    """`GraspOfTheHieromancerTriggeredAbility.checkTrigger` replaces the target it was built with by a creature the
    defending player controls (a duel's one opponent, `DefendingPlayerControlsSourceAttackingPredicate`)"""
    def walk(x):
        if isinstance(x, dict):
            if x.get('java') == 'GraspOfTheHieromancerTriggeredAbility':
                if len(x.get('targets', [])) != 1 or x['targets'][0].get('filter') != [CREATURE]:
                    raise Unsupported('ability GraspOfTheHieromancerTriggeredAbility')
                x['targets'][0]['filter'].append({'p': 'controller', 'who': 'opponent'})
            for v in x.values():
                walk(v)
        elif isinstance(x, list):
            for v in x:
                walk(v)
    walk(card)


def that_player_names(card):
    """`ThatPlayerControlsTargetAdjuster` names the target after its filter's message, "(controlled by B)" added:
    when the rule doesn't say "that player controls", that message is the card's filter whose text the rule has"""
    def walk(x):
        if isinstance(x, dict):
            # `ForEachPlayerTargetsAdjuster` renames its targets the same way: shown unless the rule is a fixed
            # "… that player controls"
            each = x.pop('for_each_player_target', False)
            if each and x.get('rule') and not re.search(r'that (?:player|opponent) controls', x['rule']) \
                    and not re.search(r'\.setText\(|staticText', card_source(card.get('name'))):
                x['that_player_controls'] = True
            if x.get('that_player_controls') and 'that player controls' not in x.get('rule', ''):
                src = card_source(card.get('name'))
                msgs = [m for m in re.findall(r'new Filter\w*\("([^"]+)"', src)
                        if 'target ' + m in x.get('rule', '')]
                # `TargetCreaturePermanent`'s own filter: "creature"
                if each and not msgs and 'new TargetCreaturePermanent(' in src and 'target creature' in x.get('rule', ''):
                    msgs = ['creature']
                # an effect whose text is set names the target itself: the adjuster's new name isn't shown (Impetuous
                # Devils' "up to one target creature defending player controls")
                if not each and not msgs and 'new TargetCreaturePermanent(' in src and 'Filter' not in src \
                        and re.search(r'\.setText\("[^"]*target creature', src):
                    x['that_player_controls'] = False
                elif not msgs:
                    raise Unsupported('a that-player target without its name')
                else:
                    x['that_player_name'] = max(msgs, key=len)
            for v in x.values():
                walk(v)
        elif isinstance(x, list):
            for v in x:
                walk(v)
    walk(card)


def spaced_and(card, text):
    """an effect text set with a trailing space keeps it before the next effect's "and" (Quintessential Katana's
    `setText("untap it ")`: Java's rule reads "untap it  and you gain 2 life")"""
    for t in re.findall(r'\.setText\("([^"]*\S) "\)', card_source(card.get('name'))):
        text = text.replace(t + ' and ', t + '  and ')
    return text


def granted_keyword_rule(g):
    """the `getRule` of a keyword ability the transpiler wrote as an engine ability, given by an effect (Java's
    granted keyword keeps its own text); None for another ability"""
    java, effects = g.get('java'), g.get('effects', [])
    amount = effects[0].get('amount') if len(effects) == 1 else None
    if java == 'FirebendingAbility' and isinstance(amount, int):
        return ('firebending %d <i>(Whenever this creature attacks, add %s. This mana lasts until end of combat.)</i>'
                % (amount, '{R}' * amount))
    if java == 'PersistAbility':
        return ('persist <i>(When this creature dies, if it had no -1/-1 counters on it, return it to the battlefield'
                " under its owner's control with a -1/-1 counter on it.)</i>")
    if java == 'ExtortAbility':
        return ('Extort <i>(Whenever you cast a spell, you may pay {WB}. If you do, each opponent loses 1 life and'
                ' you gain that much life.)</i>')
    if java == 'AfflictAbility' and isinstance(amount, int):
        return ('Afflict %d <i>(Whenever this creature becomes blocked, defending player loses %d life.)</i>'
                % (amount, amount))
    words = {1: 'a', 2: 'two', 3: 'three', 4: 'four', 5: 'five'}
    if java == 'AfterlifeAbility' and isinstance(amount, int) and amount in words:
        return ('Afterlife %d <i>(When this creature dies, create %s 1/1 white and black Spirit creature'
                ' token%s with flying.)</i>' % (amount, words[amount], 's' if amount > 1 else ''))
    if java == 'ExaltedAbility':
        return 'exalted <i>(Whenever a creature you control attacks alone, that creature gets +1/+1 until end of turn.)</i>'
    if java == 'TrainingAbility':
        return ('Training <i>(Whenever this creature attacks with another creature with greater power,'
                ' put a +1/+1 counter on this creature.)</i>')
    if java == 'BattleCryAbility':
        return 'Battle cry <i>(Whenever this creature attacks, each other attacking creature gets +1/+0 until end of turn.)</i>'
    if java == 'FabricateAbility' and isinstance(amount, int) and amount in words:
        return ('Fabricate %d <i>(When this creature enters the battlefield, put %s +1/+1 counter%s on it or create'
                ' %s 1/1 colorless Servo artifact creature token%s.)</i>'
                % (amount, words[amount], 's' if amount > 1 else '', words[amount], 's' if amount > 1 else ''))
    if java == 'UndyingAbility':
        return ('undying <i>(When this creature dies, if it had no +1/+1 counters on it, return it to the battlefield'
                " under its owner's control with a +1/+1 counter on it.)</i>")
    if java == 'MentorAbility':
        return 'mentor <i>(Whenever this creature attacks, put a +1/+1 counter on target attacking creature with lesser power.)</i>'
    if java == 'LivingWeaponAbility':
        return ('Living weapon <i>(When this Equipment enters, create a 0/0 black Phyrexian Germ creature token,'
                ' then attach this to it.)</i>')
    if java == 'RenownAbility' and isinstance(amount, int) and amount in words:
        return ('Renown %d <i>(When this creature deals combat damage to a player, if it isn\'t renowned, put %s'
                ' +1/+1 counter%s on it and it becomes renowned.)</i>'
                % (amount, words[amount], 's' if amount > 1 else ''))
    crew = [c.get('value') for c in g.get('cost', []) if c.get('class') == 'CrewCost']
    if java == 'CrewAbility' and len(crew) == 1:
        return ('Crew %d <i>(Tap any number of creatures you control with total power %d or more: This Vehicle'
                ' becomes an artifact creature until end of turn.)</i>' % (crew[0], crew[0]))
    if java == 'CumulativeUpkeepAbility':
        cu = [e.get('cost') for e in effects if e.get('class') == 'CumulativeUpkeepEffect']
        if len(cu) == 1 and isinstance(cu[0], dict):
            if cu[0].get('class') == 'ManaCost':
                return 'Cumulative upkeep ' + cu[0]['cost']
            if cu[0].get('class') == 'PayLifeCost':
                return 'Cumulative upkeep&mdash;Pay %d life' % cu[0]['amount']
    return None


def fixed_get_rule(source, cls):
    """the string a card's own ability class `cls` returns from `getRule()` when that's a single string literal
    (`return "Whenever this creature deals …";`), else None"""
    if not cls or not source:
        return None
    inner = re.escape(cls.split('.')[-1])
    body = re.search(r'\nclass ' + inner + r'\b.*?(?=\nclass |\Z)', source, re.S)
    m = body and re.search(r'public String getRule\(\)\s*\{\s*return\s+"((?:[^"\\]|\\.)*)"\s*;\s*\}', body.group(0))
    return m.group(1).replace('\\"', '"') if m else None


def granted_rules(card):
    """a granted ability without its own rule text: the quoted part of the granting ability's or spell's (a ward,
    "ward {N}"), wherever it is (a spell, a face, a token's ability); one it can't be read from blocks the card"""
    def one(g, rule, nth, with_attachment=False):
        # a keyword's text is its class's `getRule`, not quoted (firebending, extort, afflict, crew)
        if (kw := granted_keyword_rule(g)) is not None:
            g['rule'] = kw
            return
        # the nth granted ability without a text of the rule's: its nth quoted part (Swashbuckler's Whip's two)
        quotes = list(re.finditer(r'"([^"]*)"', rule or ''))
        quoted = quotes[nth] if nth < len(quotes) else (quotes[0] if quotes else None)
        cost = [c.get('cost') for x in g.get('effects', []) for c in x.get('cost', [])
                if isinstance(c, dict) and c.get('class') == 'ManaCost']
        if g.get('class') == 'WardAbility' and len(cost) == 1:
            # `WardAbility.getRule`: with its hint unless it's turned off
            g['rule'] = 'ward ' + cost[0]
            if g.get('hint'):
                g['rule'] += (' <i>(Whenever this creature becomes the target of a spell or ability an opponent'
                              ' controls, counter it unless that player pays ' + cost[0] + '.)</i>')
        elif g.get('class') == 'WardAbility' and not cost and len(life := [
                c for x in g.get('effects', []) for c in x.get('cost', [])]) == 1 and life[0].get('class') == 'PayLifeCost':
            # "ward—Pay N life." (`PayLifeCost`'s text, first letter upper case)
            g['rule'] = 'ward&mdash;Pay %d life.' % life[0]['amount']
            if g.get('hint'):
                g['rule'] += (' <i>(Whenever this creature becomes the target of a spell or ability an opponent'
                              ' controls, counter it unless that player pays %d life.)</i>' % life[0]['amount'])
        elif g.get('class') in ('SimpleActivatedAbility', 'ActivateAsSorceryActivatedAbility',
                                 'LoyaltyAbility', 'ExhaustAbility') and quoted:
            # an activated ability's rule ends with its effect's sentence; its costs read as the cost classes
            # write them (`SacrificeSourceCost`: "Sacrifice {this}")
            g['rule'] = quoted.group(1).rstrip('.,') + '.'
            if with_attachment:
                # `GainAbilityWithAttachmentEffect`: `{this}` in the attachment's static rule refers to the
                # attachment permanent itself (`{attached}`), and custom damage-from-attached effects say
                # "{attached} deals ..." instead of "It deals ..."
                g['rule'] = g['rule'].replace('{this}', '{attached}')
                if any(e.get('class') == 'DamageTargetFromAttachedEffect' for e in g.get('effects', [])):
                    g['rule'] = re.sub(r': [Ii]t deals ', ': {attached} deals ', g['rule'], count=1)
            # (a cost given its own text keeps it: Compulsory Rest's `cost.setText("Sacrifice this creature")`)
            if any(c.get('class') == 'SacrificeSourceCost' for c in g.get('cost', [])) \
                    and not re.search(r'setText\("[Ss]acrifice this ', card_source(card.get('name'))):
                g['rule'] = re.sub(r'\b([Ss])acrifice this (?:artifact|creature|permanent|land|enchantment)\b',
                                   r'\1acrifice {this}', g['rule'], count=1)
            if any(c.get('class') == 'RemoveCountersSourceCost' for c in g.get('cost', [])) \
                    and not re.search(r'setText\("[Rr]emove .* from this ', card_source(card.get('name'))):
                g['rule'] = re.sub(r'\bfrom this (?:artifact|creature|permanent|land|enchantment)\b',
                                   'from {this}', g['rule'], count=1)
            # the effect writes its own sentence, where the source is {this}: "{this} gains flying" (Lunarch Mantle's
            # "this creature gains"), "{this} deals 1 damage" (Mask of Immolation's "it deals")
            # (Burning Anger's "this creature deals damage equal to its power", Dragon Mantle's "this creature gets")
            effects = [e.get('class') for e in g.get('effects', [])]
            java = {'DamageTargetSourcePowerEffect': 'DamageTargetEffect'}
            if len(effects) >= 1 and effects[0] in ('GainAbilitySourceEffect', 'DamageTargetEffect',
                                                    'DamageTargetSourcePowerEffect', 'BoostSourceEffect',
                                                    'DamageTargetAndTargetEffect', 'DamageEverythingEffect') \
                    and not re.search(r'new %s\((?:[^;()]|\((?:[^;()]|\([^;()]*\))*\))*\)\s*\.setText'
                                      % java.get(effects[0], effects[0]), card_source(card.get('name'))) \
                    and not re.search(r'\beffect\.setText\("[^"]*[Tt]his (?:artifact|creature|land|permanent)',
                                      card_source(card.get('name'))) \
                    and not (effects[0] == 'DamageTargetEffect' and re.search(
                        r'new DamageTargetEffect\([^;]*,\s*"this permanent"', card_source(card.get('name')))):
                g['rule'] = re.sub(r': (?:[Tt]his (?:artifact|creature|land|permanent|planeswalker)|[Ii]t) (gains|deals|gets) ',
                                   r': {this} \1 ', g['rule'], count=1)
            # `CantBeBlockedByTargetSourceEffect` writes "target creature can't block {this} this turn" (Fearsome
            # Temper's "can't block this creature")
            if [e.get('handler') for e in g.get('effects', [])] == ['CantBeBlockedByTargetSourceEffect']:
                g['rule'] = re.sub(r"can't block this (?:artifact|creature|permanent) ", "can't block {this} ",
                                   g['rule'], count=1)
            # `new SurveilEffect(1)` writes its reminder (Way of the Healer's "Surveil 1.")
            if 'SurveilEffect' in effects and g['rule'].endswith('Surveil 1.') \
                    and re.search(r'new SurveilEffect\(1\)\)', card_source(card.get('name'))):
                g['rule'] += (' <i>(Look at the top card of your library. You may put that card into your'
                              ' graveyard.)</i>')
            # `new BolsterEffect(1)` writes its reminder (Gleam of Authority's "{W}, {T}: Bolster 1.")
            if effects == ['BolsterEffect'] and g['rule'].endswith('Bolster 1.') \
                    and re.search(r'new BolsterEffect\(1\)', card_source(card.get('name'))):
                g['rule'] += (' <i>(Choose a creature with the least toughness among creatures you control and put'
                              ' a +1/+1 counter on it.)</i>')
            # `new RegenerateSourceEffect()` writes "Regenerate {this}" (Molting Snakeskin's "Regenerate this creature")
            if effects == ['RegenerateSourceEffect'] and 'new RegenerateSourceEffect()' in card_source(card.get('name')) \
                    and not re.search(r'new RegenerateSourceEffect\(\)\s*\.setText', card_source(card.get('name'))):
                g['rule'] = re.sub(r': Regenerate this (?:artifact|creature|permanent)\.', ': Regenerate {this}.',
                                   g['rule'], count=1)
            # `new UntapSourceEffect()` writes "untap {this}" (Singing Bell Strike's "Untap this creature")
            if effects == ['UntapSourceEffect'] and not re.search(r'new UntapSourceEffect\(\)\s*\.setText',
                                                                  card_source(card.get('name'))):
                g['rule'] = re.sub(r': Untap this (?:artifact|creature|permanent)\.', ': Untap {this}.',
                                   g['rule'], count=1)
            # `DiscoverEffect(n)` writes its reminder text after "discover n." (Swashbuckler's Whip's "{8}, {T}:
            # Discover 10.")
            effects = g.get('effects', [])
            m = re.search(r'[Dd]iscover (\d+)\.$', g['rule'])
            if m and effects and effects[-1].get('class') == 'DiscoverEffect' and \
                    effects[-1].get('amount') == int(m.group(1)):
                g['rule'] += (' <i>(Exile cards from the top of your library until you exile a nonland card with mana'
                              ' value %s or less. Cast it without paying its mana cost or put it into your hand. Put'
                              ' the rest on the bottom in a random order.)</i>' % m.group(1))
            # `new ProliferateEffect()` writes its reminder text after "proliferate." (Ichormoon Gauntlet's "0:
            # Proliferate.")
            if [e.get('class') for e in effects] == ['ProliferateEffect'] and g['rule'].endswith(': Proliferate.') \
                    and re.search(r'new ProliferateEffect\((?:true)?\)', card_source(card.get('name'))):
                g['rule'] += (' <i>(Choose any number of permanents and/or players, then give each another counter of'
                              ' each kind already there.)</i>')
        elif g.get('class') == 'TriggeredAbility' and quoted and \
                (fixed := fixed_get_rule(card_source(card.get('name')), g.get('java'))) is not None:
            # a trigger class whose `getRule` returns a fixed string: that's its text, as written (Sixth Sense's
            # "Whenever this creature deals combat damage to a player, you may draw a card.")
            g['rule'] = fixed
        elif g.get('class') == 'TriggeredAbility' and quoted and with_attachment:
            # `GainAbilityWithAttachmentEffect` triggered subclasses keep "this creature" for the equipped creature
            # while substituting the attachment permanent's name for `{this}` (`{attached}`)
            text = quoted.group(1).replace('{this}', '{attached}')
            if not text.endswith(('.', '!', ')', '>', '"')) and card.get('name') not in UNENDED_GRANTED_TEXT:
                text = text.rstrip(',') + '.'
            g['rule'] = spaced_and(card, text)
        elif g.get('class') == 'TriggeredAbility' and quoted:
            # Java writes the granted trigger's own text, where the creature is {this}, unless the card set the
            # trigger phrase itself (`setTriggerPhrase("Whenever this creature attacks, ")`): that's kept as written
            # (a token's too: the Sorcerer Role's "Whenever this creature attacks, ")
            with_tokens = card_source(card.get('name')) + ''.join(
                open(os.path.join(TOKENS, cls + '.java')).read() for cls in token_classes([card.get('name')]))
            phrases = re.findall(r'setTriggerPhrase\("([^"]*)"\)', with_tokens)
            if any(ph and quoted.group(1).startswith(ph) for ph in phrases):
                g['rule'] = spaced_and(card, quoted.group(1))
                # Livewire Lash grants `new DamageTargetEffect(2, "it")`, whose stack text uses "it", not "this creature"
                if card.get('name') == 'Livewire Lash':
                    g['rule'] = g['rule'].replace('this creature deals 2 damage', 'it deals 2 damage')
                # a quote ending its part of a longer sentence with a comma ends the trigger's own text with a
                # period (Terminal Velocity's "…to each creature,")
                if g['rule'].endswith(','):
                    g['rule'] = g['rule'][:-1] + '.'
                if [e.get('class') for e in g.get('effects', [])] == ['GoadTargetEffect'] and '<i>(' not in g['rule']:
                    g['rule'] += (' <i>(Until your next turn, that creature attacks each combat if able and'
                                  ' attacks a player other than you if able.)</i>')
            else:
                # an effect given its own text keeps "this creature" (Nurturing Presence's `BoostSourceEffect`
                # `.setText("this creature gets +1/+1 until end of turn")`)
                kept = [t for t in re.findall(r'\.setText\("([^"]*)"\)', card_source(card.get('name')))
                        if 'this creature' in t and t in quoted.group(1)]
                for m in re.finditer(r'(?:this\.)?staticText\s*=\s*((?:"(?:\\.|[^"\\])*"\s*\+\s*)*"(?:\\.|[^"\\])*")\s*;',
                                     card_source(card.get('name'))):
                    st = ''.join(re.findall(r'"((?:\\.|[^"\\])*)"', m.group(1)))
                    if 'this creature' in st and st in quoted.group(1):
                        kept.append(st)
                # so does a damage effect named "this creature" (Black Mage's Rod's `DamagePlayersEffect`)
                kept += ['this creature deals %s damage to each opponent' % m.group(1) for m in re.finditer(
                    r'new DamagePlayersEffect\((\d+),\s*TargetController\.OPPONENT,\s*"this creature"\)',
                    card_source(card.get('name')))]
                text = quoted.group(1)
                for k, t in enumerate(kept):
                    text = text.replace(t, '\x00%d\x00' % k)
                text = re.sub(r'\b[Tt]his creature\b', '{this}', text)
                if g.get('java') == 'EntersBattlefieldTriggeredAbility' and not phrases:
                    text = re.sub(r'^When this permanent enters(?: the battlefield)?,', 'When {this} enters,', text)
                for k, t in enumerate(kept):
                    text = text.replace('\x00%d\x00' % k, t)
                # the trigger's own text ends its sentence (White Mage's Staff's quote ends with a comma, Red Mage's
                # Rapier's with none); a card verified before this was found keeps its text as verified (a fixed
                # list, not verified.txt, so regenerating never changes a verified card)
                if not text.endswith(('.', '!', ')', '>', '"')) and card.get('name') not in UNENDED_GRANTED_TEXT:
                    text = text.rstrip(',') + '.'
                g['rule'] = spaced_and(card, text)
                if [e.get('class') for e in g.get('effects', [])] == ['GoadTargetEffect'] and '<i>(' not in g['rule']:
                    g['rule'] += (' <i>(Until your next turn, that creature attacks each combat if able and'
                                  ' attacks a player other than you if able.)</i>')
                # an `OrTriggeredAbility` without a trigger phrase of its own writes its parts' rules, first letters
                # lower case, joined with " or " (`generateTriggerPhrase`): Astrologian's Planisphere's "whenever you
                # cast a noncreature spell or whenever you draw your third card each turn, …"
                if g.get('java') == 'OrTriggeredAbility' \
                        and (m := re.fullmatch(r'Whenever (.+?) and whenever (.+)', g['rule'], re.S)):
                    g['rule'] = 'whenever ' + m.group(1) + ' or whenever ' + m.group(2)
                # `AddCountersSourceEffect` writes its own text: "counters on {this}" (Strength of Will's "on it"),
                # unless it was given one (the Young Hero Role's `.setText("put a +1/+1 counter on it")`)
                if [e.get('class') for e in g.get('effects', [])] == ['AddCountersSourceEffect'] and not re.search(
                        r'new AddCountersSourceEffect\((?:[^()]|\((?:[^()]|\([^()]*\))*\))*\)\s*'
                        r'\.setText\("[^"]*counters? on it"\)', with_tokens):
                    g['rule'] = re.sub(r'\b(counters? on) it\.$', r'\1 {this}.', g['rule'])
                # a `DiesCreatureTriggeredAbility` built without `another` writes "Whenever a creature dies", whatever
                # the quote says (Necrosynthesis' "Whenever another creature dies")
                if (g.get('on') or {}).get('e') == 'dies_all' and (g.get('on') or {}).get('include_self') and \
                        g['rule'].startswith('Whenever another creature dies, '):
                    g['rule'] = 'Whenever a creature dies, ' + g['rule'][len('Whenever another creature dies, '):]
                # `ReturnSourceFromGraveyardToBattlefieldEffect` writes its own text: "return this card from your
                # graveyard to the battlefield" (Demonic Gifts' "return it to the battlefield")
                if [e.get('handler') for e in g.get('effects', [])] == ['ReturnSourceFromGraveyardToBattlefieldEffect'] \
                        and not re.search(r'new ReturnSourceFromGraveyardToBattlefieldEffect\([^()]*\)\s*\.setText',
                                          with_tokens):
                    g['rule'] = re.sub(r'\breturn it to the battlefield\b',
                                       'return this card from your graveyard to the battlefield', g['rule'])
                # `SacrificeSourceUnlessPaysEffect` writes its own text: "sacrifice {this} unless you …"
                # (Energy Flux's "sacrifice this artifact unless you pay {2}")
                if [e.get('class') for e in g.get('effects', [])] == ['DoIfCostPaid'] \
                        and [e.get('class') for e in (g['effects'][0].get('otherwise') or [])] == ['SacrificeSourceEffect'] \
                        and 'SacrificeSourceUnlessPaysEffect' in with_tokens \
                        and not any('sacrifice this ' in k for k in kept) \
                        and not re.search(r'SacrificeSourceUnlessPaysEffect\((?:[^;()]|\((?:[^;()]|\([^;()]*\))*\))*\)\s*\.setText',
                                          with_tokens):
                    g['rule'] = re.sub(r'\bsacrifice this (?:artifact|creature|enchantment|land|permanent) unless you\b',
                                       'sacrifice {this} unless you', g['rule'])
                if [e.get('handler') for e in g.get('effects', [])] == ['DamageTargetAndSelfEffect']:
                    g['rule'] = re.sub(r'\bThis creature deals\b', '{this} deals', g['rule'])
            # `InvestigateEffect()` writes its reminder text after "investigate."
            if g['rule'].endswith('investigate.') and 'new InvestigateEffect()' in card_source(card.get('name')):
                g['rule'] += (' <i>(Create a Clue token. It\'s an artifact with "{2}, Sacrifice this artifact: Draw a'
                              ' card.")</i>')
            if g['rule'].endswith('fateseal 1.') and 'new FatesealEffect(1)' in card_source(card.get('name')) \
                    and (fm := re.search(r'(<i>\(To fateseal 1, [^<]+?\)</i>)', rule or '')):
                g['rule'] += ' ' + fm.group(1)
            # `ConniveSourceEffect()` writes its reminder text after "connives." (Security Bypass's granted trigger)
            if g['rule'].endswith(' connives.') and \
                    [e.get('class') for e in g.get('effects', [])] == ['ConniveSourceEffect'] and \
                    'new ConniveSourceEffect()' in card_source(card.get('name')):
                g['rule'] += (' <i>(Draw a card, then discard a card. If you discarded a nonland card, put a +1/+1'
                              ' counter on this creature.)</i>')
            # `VentureIntoTheDungeonEffect()` writes its reminder text after "venture into the dungeon." (Fly's)
            if g['rule'].endswith('venture into the dungeon.') and \
                    [e.get('class') for e in g.get('effects', [])][-1:] == ['VentureIntoTheDungeonEffect']:
                g['rule'] += ' <i>(Enter the first room or advance to the next room.)</i>'
            # `ManifestEffect(1)` writes its reminder text after "manifest the top card of your library."
            # (Whisperwood Elemental's granted dies trigger)
            if g['rule'].endswith('manifest the top card of your library.') and \
                    [(e.get('class'), e.get('amount')) for e in g.get('effects', [])] == [('ManifestEffect', 1)]:
                g['rule'] += (' <i>(Put it onto the battlefield face down as a 2/2 creature. Turn it face up at any'
                              ' time for its mana cost if it\'s a creature card.)</i>')
        elif g.get('class') == 'SimpleStaticAbility' and quoted and \
                [e.get('class') for e in g.get('effects', [])] == ['CardStatic']:
            # a static handler's ability: the quoted text (The Book of Exalted Deeds' "You can't lose the game …")
            g['rule'] = quoted.group(1)
        elif g.get('class') == 'SimpleStaticAbility':
            # any other granted static: its quoted text (Rune of Speed's "Equipped creature gets +1/+0 and has
            # haste."), else none (Give No Ground's); a static's text is only shown, never on the stack or asked.
            # (The engine reads a base power and toughness static only from a permanent's own abilities: Beorn's
            # Hospitality's granted one is left out.)
            if any(e.get('class') == 'SetBasePtEffect' for e in g.get('effects', [])):
                raise Unsupported('granted SetBasePtEffect static')
            g['rule'] = quoted.group(1) if quoted else ''
        elif g.get('class') == 'TriggeredAbility' and (ph := g.pop('delayed_phrase', None)):
            if (m := re.search(re.escape(ph) + r'[^.<]*\.', rule or '')):
                # a card's own delayed trigger with a trigger phrase and no text of its base's: its sentence in the
                # creating rule, which `CreateDelayedTriggeredAbilityEffect` writes as the ability's `getRule` (Full
                # Throttle's "At the beginning of each combat this turn, untap all creatures that attacked this turn.")
                g['rule'] = m.group(0)
            elif (m := re.search(re.escape(ph) + r'([^.<"]*\.)', rule or '', re.I)):
                g['rule'] = ph + m.group(1)
            else:
                raise Unsupported('granted ' + g['class'] + ' without its rule text')
        elif g.get('class') == 'TriggeredAbility' and not quotes \
                and (m := re.search(r'[Uu]ntil end of turn, (whenever \{this\} [^.<"]*\.)', rule or '')):
            # a trigger the source gains until end of turn, written unquoted ("{3}{U}{U}: Until end of turn,
            # whenever {this} deals combat damage to a player, draw two cards."): its own `getRule` is that sentence
            # (Lyra, Tolarian Archangel)
            g['rule'] = 'W' + m.group(1)[1:]
        elif g.get('class') == 'TriggeredAbility' and not quotes \
                and (m := re.search(r'[Uu]ntil your next turn, ((?:whenever|when) [^.<"]*\.)', rule or '')):
            g['rule'] = m.group(1)[0].upper() + m.group(1)[1:]
        elif g.get('class') == 'TriggeredAbility' and not quotes \
                and (m := re.search(r'unless you pay \{[^}]+\}, ((?:whenever|when) [^.<"]*\.)', rule or '')):
            g['rule'] = m.group(1)[0].upper() + m.group(1)[1:]
        elif g.get('class') == 'TriggeredAbility' and not quotes \
                and (m := re.search(r'\{this\} gains ((?:Whenever|When) [^.<"]*\.)(?: until end of turn\.)?$', rule or '')):
            g['rule'] = m.group(1)
        elif g.get('class') in ('SimpleActivatedAbility', 'TriggeredAbility') and not quotes \
                and (m := re.search(r'^\{this\} has (.*)$', rule or '')):
            g['rule'] = m.group(1)
        elif g.get('class') == 'TriggeredAbility' and not quotes \
                and g.get('java') == 'StormAbility':
            g['rule'] = 'Storm'
        elif g.get('class') == 'TriggeredAbility' and not quotes \
                and g.get('java') == 'BushidoAbility':
            eff0 = (g.get('effects') or [{}])[0]
            n_val = eff0.get('power') if isinstance(eff0.get('power'), int) else None
            if n_val is not None:
                g['rule'] = f'Bushido {n_val}  <i>(Whenever this creature blocks or becomes blocked, it gets +{n_val}/+{n_val} until end of turn.)</i>'
            else:
                g['rule'] = 'Bushido'
        elif g.get('class') == 'TriggeredAbility' and not quotes \
                and g.get('on', {}).get('e') == 'cast_this' \
                and g.get('effects') == [{'class': 'CardEffect', 'handler': 'StormAbility'}]:
            g['rule'] = 'Storm'
        elif g.get('class') == 'TriggeredAbility' and not quotes \
                and re.search(r'GainAbility\w+Effect\([^;]*\)\s*\.setText\("(?:Whenever|When) [^"]*"\)',
                              card_source(card.get('name'))) \
                and (m := re.search(r'(?:^|\.\s+)((?:Whenever|When) [^.<"]+\.?)$', rule or '')):
            g['rule'] = re.sub(r'\bthat creature\b', '{this}', m.group(1).rstrip('.') + '.')
        elif g.get('class') in ('SimpleActivatedAbility', 'ActivateAsSorceryActivatedAbility', 'LoyaltyAbility',
                                'ExhaustAbility', 'TriggeredAbility', 'SimpleStaticAbility'):
            raise Unsupported('granted ' + g['class'] + ' without its rule text')

    def walk(x, rule, seen):
        if isinstance(x, dict):
            if 'rule' in x:
                rule, seen = x['rule'], [0]
            # (the abilities a copy applier gives: Progenitor Mimic's "except it has \"…\"", the quoted text as
            # written, but for the effects that write their own: `ReturnToHandSourceEffect`'s "return {this}")
            for g in (x.get('applier') or {}).get('abilities', []) if isinstance(x.get('applier'), dict) else []:
                if isinstance(g, dict) and 'rule' not in g:
                    if g.get('class') in KEYWORDS:
                        continue
                    if g.get('java') == 'DethroneAbility':
                        g['rule'] = 'Dethrone <i>(Whenever this creature attacks the player with the most life or tied for most life, put a +1/+1 counter on it.)</i>'
                        continue
                    if g.get('java') == 'BushidoAbility':
                        g['rule'] = 'Bushido'
                        continue
                    if g.get('class') == 'SimpleStaticAbility' and g.get('effects') \
                            and all(e.get('class') == 'LegendRuleDoesntApplyEffect' for e in g['effects']):
                        g['rule'] = "The \"legend rule\" doesn't apply to permanents you control."
                        continue
                    quotes = re.findall(r'"([^"]*)"', rule or '')
                    if seen[0] >= len(quotes):
                        raise Unsupported('copy applier ability without its rule text')
                    g['rule'] = quotes[seen[0]]
                    if [e.get('class') for e in g.get('effects', [])] == ['ReturnToHandSourceEffect']:
                        g['rule'] = re.sub(r'\b([Rr])eturn this creature\b', r'\1eturn {this}', g['rule'])
                    if [e.get('class') for e in g.get('effects', [])] == ['CreateNextEndStepDelayedEffect']:
                        if (ms := re.fullmatch(r'^(\{[^:]+\}:\s*)(.+?) at the beginning of the next end step\.$', g['rule'], re.I)):
                            b = ms.group(2).strip()
                            g['rule'] = ms.group(1) + 'At the beginning of the next end step, ' + b[0].lower() + b[1:] + '.'
                            g['effects'][0]['rule'] = 'At the beginning of the next end step, ' + b[0].lower() + b[1:] + '.'
                    seen[0] += 1
            # (a token copy's triggered ability: the quoted text, the token {this}, as its effect writes it:
            # `SacrificeSourceEffect`'s "sacrifice {this}")
            if x.get('class') == 'CreateTokenCopyTargetEffect':
                for g in x.get('abilities', []):
                    if isinstance(g, dict) and g.pop('token_copy_rule', False):
                        quotes = re.findall(r'"([^"]*)"', rule or '')
                        if seen[0] >= len(quotes):
                            raise Unsupported('token copy ability without its rule text')
                        g['rule'] = re.sub(r'\b[Tt]his (?:token|creature)\b', '{this}', quotes[seen[0]])
                        seen[0] += 1
            # harness's "∞ — …" (`GainHarnessedAbilitySourceEffect`): the ability's own text is the static's after "∞ — "
            if x.get('class') == 'CardStatic' and x.get('handler') == 'GainHarnessedAbilitySourceEffect':
                for g in x.get('abilities', []):
                    if isinstance(g, dict) and 'rule' not in g and (rule or '').startswith('\u221e &mdash; '):
                        g['rule'] = rule[len('\u221e &mdash; '):]
            with_attachment = bool(x.pop('with_attachment', False))
            g = x.get('ability')
            # a static handler given to the permanents "with flying" (Jubilant Skybonder): the engine reads which
            # permanents it's given to through their abilities, which read the statics again (Java orders them by
            # `setDependedToType`); left out
            if isinstance(g, dict) and g.get('class') == 'SimpleStaticAbility' \
                    and any(e.get('class') == 'CardStatic' for e in g.get('effects', [])) \
                    and '"p": "ability"' in json.dumps(x.get('filter')):
                raise Unsupported('granted static handler to permanents with an ability')
            if isinstance(g, dict) and 'rule' not in g and 'delayed_phrase' in g \
                    and g['delayed_phrase'] and g['delayed_phrase'] in (rule or ''):
                # a card's own delayed trigger given only its phrase: Java's `getRule` is the phrase and its
                # effects' text, which the creating ability's text ends with
                g['rule'] = rule[rule.index(g['delayed_phrase']):]
            elif isinstance(g, dict) and 'rule' not in g and 'delayed_phrase' in g \
                    and g['delayed_phrase'] and (dm := re.search(re.escape(g['delayed_phrase']) + r'([^.<"]*\.)', rule or '', re.I)):
                g['rule'] = g['delayed_phrase'] + dm.group(1)
            if isinstance(g, dict):
                g.pop('delayed_phrase', None)
            if isinstance(g, dict) and 'rule' not in g:
                one(g, rule, seen[0], with_attachment=with_attachment)
                # (a keyword's text isn't quoted)
                if g.get('class') in ('SimpleActivatedAbility', 'ActivateAsSorceryActivatedAbility', 'LoyaltyAbility',
                                      'ExhaustAbility', 'TriggeredAbility', 'SimpleStaticAbility'):
                    seen[0] += 1
            for v in x.values():
                walk(v, rule, seen)
        elif isinstance(x, list):
            for v in x:
                walk(v, rule, seen)
    walk(card, '', [0])
    # a harnessed triggered ability (`GainHarnessedAbilitySourceEffect` of a trigger, The Mind Stone): the engine
    # triggers only a card's own abilities, so the trigger is the card's, under "while {this} is harnessed"
    abilities = card.get('abilities')
    if isinstance(abilities, list):
        for k, a in enumerate(abilities):
            effects = a.get('effects') if isinstance(a, dict) and a.get('class') == 'SimpleStaticAbility' else None
            if not effects or len(effects) != 1 or effects[0].get('class') != 'CardStatic' \
                    or effects[0].get('handler') != 'GainHarnessedAbilitySourceEffect':
                continue
            given = effects[0].get('abilities', [])
            if len(given) != 1 or given[0].get('class') != 'TriggeredAbility':
                continue
            t = dict(given[0])
            gate = {'c': 'card', 'handler': 'HarnessedSourceCondition'}
            t['trigger_condition'] = {'c': 'and', 'xs': [t['trigger_condition'], gate]} \
                if t.get('trigger_condition') else gate
            abilities[k] = t


def reflexive_rules(card):
    """A `DoWhenCostPaid`'s reflexive trigger's text is its own sentence of the ability's: "When you do, return target
    creature or land card from your graveyard to your hand." (Awaken the Honored Dead), "return another target
    permanent card" (Eden, Seat of the Sanctum). One made with its own text (`ReflexiveTriggeredAbility(effect,
    optional, text)`) keeps it, first letter capitalized as Java shows it: "Destroy target creature an opponent
    controls." (Cavalier of Night)"""
    def walk(x, rule):
        if isinstance(x, dict):
            own = isinstance(x.get('rule'), str) and x['rule'] != ''
            if x.get('class') == 'DoWhenCostPaid' and not own \
                    and (m := re.search(r'[Ww]hen you do, ([^.]*\.)', rule)):
                x['rule'] = m.group(1)
            for k, v in x.items():
                walk(v, x['rule'] if k != 'rule' and isinstance(x.get('rule'), str) and x.get('class') != 'DoWhenCostPaid'
                     else rule)
        elif isinstance(x, list):
            for v in x:
                walk(v, rule)
    walk(card.get('abilities', []), '')


# cards verified with a granted trigger's text left without its sentence end, kept as verified
UNENDED_GRANTED_TEXT = {'Sygg, Wanderwine Wisdom'}


def card_source(name):
    try:
        return open(card_path(name)).read()
    except (OSError, TypeError, KeyError):
        return ''


def strip_java(x):
    """the Java class names kept while translating (a granted ability's too): the engine doesn't read them"""
    if isinstance(x, dict):
        x.pop('java', None)
        # a hand ability needs its discard-this cost to be a channel ability
        if x.pop('hand_activated', None) and {'class': 'DiscardSourceCost'} not in x.get('cost', []):
            raise Unsupported('a hand ability without a discard-this cost')
        if x.get('class') == 'WardAbility':
            x.pop('hint', None)
        for v in x.values():
            strip_java(v)
    elif isinstance(x, list):
        for v in x:
            strip_java(v)


OTHERWISE_TEXTS = {
    'Rent Is Due': [('. Otherwise, sacrifice', ". If you don't, sacrifice")],
    # ExileTopCardPlayUntilExileAnotherEffect.copy() drops the cardDescriptor argument and always prints "that card"
    'Unstable Amulet': [('You may play it until you exile another card', 'You may play that card until you exile another card')],
    # Firewake Sliver's targetSliverFilter message is "Sliver", so Java prints "Target Sliver gets"
    'Firewake Sliver': [('Target Sliver creature gets', 'Target Sliver gets')],
    'Quicksilver Dagger': [('. You draw a card.', '. Draw a card.')],
}


def translate_card(name, subtypes, facts):
    """`translate` and what follows it for every card: the card's JSON as cards.json has it"""
    # a `CompositeCost` anywhere (a spell's "you may pay", a face's ability) becomes its parts
    global INLINE_CONSTANTS
    try:
        card = translate(name, subtypes, facts)
    except Unsupported:
        # again with the card's string constants written in where it uses them (only for a card that doesn't
        # translate as it is, so no other card's arguments change)
        INLINE_CONSTANTS = True
        try:
            card = translate(name, subtypes, facts)
        finally:
            INLINE_CONSTANTS = False
    card = flatten_composite_costs(card)
    if EXTRA.get(card['name'], {}).get('set'):
        card['set'] = EXTRA[card['name']]['set']
    granted_rules(card)
    reflexive_rules(card)
    that_player_names(card)
    defending_player_targets(card)
    copies_spells_only(card)
    # `DoIfCostPaid.setOtherwiseText`: its copy constructor drops the text, so the game shows the default "If you
    # don't" (Rent Is Due's "Otherwise, sacrifice")
    for old, new in OTHERWISE_TEXTS.get(card['name'], []):
        card = json.loads(json.dumps(card).replace(json.dumps(old)[1:-1], json.dumps(new)[1:-1]))
    # a promised gift is known to the spell's own conditional effects only, and to a permanent's own abilities
    if 'gift_promised' in json.dumps({k: v for k, v in card.items() if k != 'spell'}) \
            and ('INSTANT' in card.get('types', []) or 'SORCERY' in card.get('types', [])
                 or any(k in card for k in ('back', 'transform_back', 'adventure'))):
        raise Unsupported('condition GiftWasPromisedCondition.TRUE outside the spell')
    if WHEN_YOU_DO in json.dumps(card) or RULE_FROM in json.dumps(card):
        raise Unsupported('a reflexive trigger without a text')
    # "you may cast this as though it had flash if you pay {2} more": the alternative spell ability's effects
    # (`ability.addEffect`) are the spell's own, which the engine casts it with (Rout, Asinine Antics)
    for a in card.get('abilities', []):
        if a.get('class') == 'PayMoreToCastAsThoughtItHadFlashAbility':
            if 'effects' in a:
                if a['effects'] != card.get('spell', {}).get('effects'):
                    raise Unsupported('PayMoreToCastAsThoughtItHadFlashAbility with effects of its own')
                del a['effects']
            if 'targets' in a:
                if a['targets'] != card.get('spell', {}).get('targets'):
                    raise Unsupported('PayMoreToCastAsThoughtItHadFlashAbility with targets of its own')
                del a['targets']
    static_type_changes(card)
    hints = card_hints(card['name'], subtypes)
    if hints:
        card['hints'] = hints
        # each hint's ability, by its index in the card's abilities
        card['hint_abilities'] = [i for i, a in enumerate(EXTRA.get(card['name'], {}).get('abilities', []))
                                  for _ in a.get('hints', [])]
    # a room's halves' hints, from one pass over the card's source (`addHint` calls in the halves' order)
    halves = EXTRA.get(card['name'], {}).get('halves', [])
    if card.get('room') and len(halves) == len(card['room']):
        hints = card_hints(card['name'], subtypes, [a for h in halves for a in h.get('abilities', [])])
        for half, facts_half in zip(card['room'], halves):
            n = sum(len(a.get('hints', [])) for a in facts_half.get('abilities', []))
            if hints[:n]:
                half['hints'] = hints[:n]
                half['hint_abilities'] = [i for i, a in enumerate(facts_half.get('abilities', []))
                                          for _ in a.get('hints', [])]
            hints = hints[n:]
    strip_java(card)
    melded_cards(card, subtypes, facts)
    return card


def melded_cards(card, subtypes, facts):
    """each `MeldEffect`'s `into`: the meld card's own translation (a card the halves make, not one in any deck)"""
    def walk(x):
        if isinstance(x, list):
            for y in x:
                walk(y)
        elif isinstance(x, dict):
            if x.get('class') == 'MeldEffect' and isinstance(x.get('into'), dict) and 'meld' in x['into']:
                name = x['into']['meld']
                if name not in facts:
                    raise Unsupported('meld card %s has no facts' % name)
                into = translate_card(name, subtypes, facts)
                if not into.get('meld_card'):
                    raise Unsupported('%s is not a meld card' % name)
                # `MeldEffect` checks that the two cards meld with each other (`Card.meldsWith`)
                path = card_path(x['with'])
                partner = re.search(r'this\.meldsWithClazz\s*=\s*mage\.cards\.\w\.(\w+)\.class',
                                    open(path).read() if os.path.exists(path) else '')
                if not partner or partner.group(1) != class_name(card['name']) or card.get('melds_with') != x['with']:
                    raise Unsupported('%s and %s don\'t meld with each other' % (card['name'], x['with']))
                x['into'] = into
                x['this'] = card['name']
            for v in x.values():
                walk(v)
    walk(card)


def main():
    card_handlers.T = sys.modules[__name__]
    parser = argparse.ArgumentParser()
    parser.add_argument('--pool')
    parser.add_argument('--write-facts-pool', help='write the CardFactsTest pool (cards, then token:<class>) and stop')
    parser.add_argument('--facts', default=DEFAULT_FACTS)
    parser.add_argument('--out', default=DEFAULT_OUT)
    parser.add_argument('--report')
    args = parser.parse_args()
    pool = [l.strip() for l in open(args.pool)] if args.pool else engine_pool()
    if args.write_facts_pool:
        with open(args.write_facts_pool, 'w') as f:
            f.write('\n'.join(pool + ['token:' + t for t in token_classes(pool)]
                              + ['emblem:' + e for e in emblem_classes(pool)]
                              + ['dungeon:' + d for d in DUNGEON_CLASSES]) + '\n')
        return
    subtypes = subtype_names()
    facts = {c['name']: c['abilities'] for c in json.load(open(args.facts))}
    FACTS.update(facts)
    EXTRA.update({c['name']: c for c in json.load(open(args.facts))})
    cards, report = [], []
    for name in pool:
        if not name:
            continue
        try:
            cards.append(translate_card(name, subtypes, facts))
        except Unsupported as e:
            report.append('%s: %s' % (name, e))
        except Exception as e:  # noqa: BLE001: a card source the transpiler's patterns don't expect at all
            report.append('%s: CRASH %s %s' % (name, type(e).__name__, e))
    # the dungeons a player ventures into, beside the cards (`cards/dungeons.json`); a card that ventures needs them
    dungeons = []
    for cls in DUNGEON_CLASSES:
        try:
            dungeons.append(dungeon(cls))
        except Unsupported as e:
            report.append('%s: %s' % ('dungeon:' + cls, e))
    if len(dungeons) < len(DUNGEON_CLASSES):
        for c in list(cards):
            if ventures(card_source(c['name']) or ''):
                cards.remove(c)
                report.append('%s: a dungeon not translated' % c['name'])
    os.makedirs(os.path.dirname(args.out), exist_ok=True)
    with open(os.path.join(os.path.dirname(args.out), 'dungeons.json'), 'w') as f:
        f.write('[\n' + ',\n'.join(json.dumps(d, sort_keys=True) for d in dungeons) + '\n]\n')
    with open(args.out, 'w') as f:
        f.write('[\n' + ',\n'.join(json.dumps(c, sort_keys=True) for c in sorted(cards, key=lambda c: c['name'])) + '\n]\n')
    custom_effects.write_log()
    if args.report:
        with open(args.report, 'w') as f:
            f.write('\n'.join(report) + '\n')
    print('%d of %d cards translated' % (len(cards), len([n for n in pool if n])), file=sys.stderr)


if __name__ == '__main__':
    main()
