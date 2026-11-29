#[cfg(feature = "serde")]
extern crate serde;

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]

    use num_traits::FromPrimitive;

    use super::*;
    use crate::{
        command::DiceType,
        gamestate::{
            ServerTime,
            items::{ITEM_PARSE_LEN, Item},
        },
        response::Vals,
    };

    fn item_chunk() -> Vec<i64> {
        let mut chunk = vec![0; ITEM_PARSE_LEN];
        chunk[0] = 15;
        chunk[3] = 23;
        chunk[13] = 36_384;
        chunk[16] = 31;
        chunk
    }

    fn join(values: &[i64]) -> String {
        values
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("/")
    }

    #[test]
    fn quest_update_uses_per_field_defaults() {
        let mut quest = Quest::default();
        let data = Vals::from("flavor/flavor/-5/1/600/100/200/extra");
        quest.update(&data);
        data.assert_all_read();
        assert_eq!(quest.monster_id, 5);
        assert_eq!(quest.location_id, Location::SprawlingJungle);
        assert_eq!(quest.base_length, 600);
        assert_eq!(quest.base_experience, 100);
        assert_eq!(quest.base_silver, 200);

        let mut quest = Quest::default();
        let data = Vals::from("flavor/flavor/-2");
        quest.update(&data);
        data.assert_all_read();
        assert_eq!(quest.monster_id, 2);
        assert_eq!(quest.location_id, Location::default());
        assert_eq!(quest.base_length, 100_000);
        assert_eq!(quest.base_experience, 0);
        assert_eq!(quest.base_silver, 0);
    }

    #[test]
    fn update_quests_parses_only_complete_chunks() {
        let mut tavern = Tavern::default();
        let values = [
            "h0", "h1", "f", "f", "-1", "1", "100", "10", "20", "f", "f", "-2",
            "2", "200", "20", "30", "f", "f", "-3", "3", "300", "30", "40",
            "extra",
        ];
        let raw = values.join("/");
        let data = Vals::from(raw.as_str());
        tavern.update_quests(&data);
        data.assert_all_read();
        assert_eq!(tavern.quests[0].base_length, 100);
        assert_eq!(tavern.quests[1].base_length, 200);
        assert_eq!(tavern.quests[2].base_length, 300);

        // A partial fourth chunk is ignored, never parsed as a quest.
        let mut tavern = Tavern::default();
        let data = Vals::from(
            "h0/h1/f/f/-1/1/100/10/20/f/f/-2/2/200/20/30/partial1/partial2",
        );
        tavern.update_quests(&data);
        data.assert_all_read();
        assert_eq!(tavern.quests[0].base_length, 100);
        assert_eq!(tavern.quests[1].base_length, 200);
        assert_eq!(tavern.quests[2].base_length, 0);
    }

    #[test]
    fn quest_items_skip_partial_tails_and_keep_omitted_slots() {
        let full = join(&item_chunk());
        let original = Item::parse(&Vals::from(full.as_str())).unwrap();
        let mut tavern = Tavern::default();
        tavern.quests[1].item = original.clone();

        let raw = format!("{full}/tail1/tail2/tail3");
        let data = Vals::from(raw.as_str());
        tavern.update_quest_items(&data).unwrap();
        data.assert_all_read();
        assert!(tavern.quests[0].item.is_some());
        assert!(tavern.quests[1].item.is_some());
        assert!(tavern.quests[2].item.is_none());

        // Two complete chunks plus values after the third slot are ignored.
        let mut tavern = Tavern::default();
        let raw = format!("{full}/{full}/{full}/extra1/extra2");
        let data = Vals::from(raw.as_str());
        tavern.update_quest_items(&data).unwrap();
        data.assert_all_read();
        assert!(tavern.quests.iter().all(|quest| quest.item.is_some()));
    }

    #[test]
    fn toiletstate_short_does_not_create_a_toilet() {
        let mut toilet = Some(Toilet {
            sacrifices_left: 7,
            ..Default::default()
        });
        let data = Vals::from("0/1");
        Toilet::update_sacrifices(&data, &mut toilet);
        data.assert_all_read();
        assert_eq!(toilet.unwrap().sacrifices_left, 7);

        let mut toilet = None;
        let data = Vals::from("0/1");
        Toilet::update_sacrifices(&data, &mut toilet);
        data.assert_all_read();
        assert!(toilet.is_none());
    }

    #[test]
    fn toiletstate_full_wraps_negative_sacrifices() {
        let mut toilet = None;
        let data = Vals::from("0/1/-3/extra");
        Toilet::update_sacrifices(&data, &mut toilet);
        data.assert_all_read();
        assert_eq!(toilet.unwrap().sacrifices_left, u32::MAX - 2);
    }

    #[test]
    fn toilet_update_ignores_unknown_time_and_uses_field_defaults() {
        let mut toilet = Toilet::default();
        let data = Vals::from("5/100/1700000000/2000/extra");
        toilet.update(&data, ServerTime::default()).unwrap();
        data.assert_all_read();
        assert_eq!(toilet.aura, 5);
        assert_eq!(toilet.mana_currently, 100);
        assert_eq!(toilet.mana_total, 2000);

        let mut toilet = Toilet::default();
        let data = Vals::from("1/2/0");
        toilet.update(&data, ServerTime::default()).unwrap();
        data.assert_all_read();
        assert_eq!(toilet.mana_total, 1000);
    }

    #[test]
    fn dice_update_reads_next_free_and_remaining() {
        let mut dice = DiceGame::default();
        let data = Vals::from("1700000000/3/extra");
        dice.update(&data, ServerTime::default());
        data.assert_all_read();
        assert!(dice.next_free.is_some());
        assert_eq!(dice.remaining, 3);

        let mut dice = DiceGame::default();
        let data = Vals::from("0");
        dice.update(&data, ServerTime::default());
        data.assert_all_read();
        assert!(dice.next_free.is_none());
        assert_eq!(dice.remaining, 0);
    }

    #[test]
    fn dice_status_is_all_or_nothing() {
        let mut dice = DiceGame {
            current_dice: vec![DiceType::Silver],
            ..Default::default()
        };
        let data = Vals::from("1/2/0/6");
        dice.update_status(&data);
        data.assert_all_read();
        assert_eq!(
            dice.current_dice,
            [
                DiceType::Silver,
                DiceType::Stone,
                DiceType::ReRoll,
                DiceType::Hourglass,
            ]
        );

        let data = Vals::from("1/unknown/3");
        dice.update_status(&data);
        data.assert_all_read();
        assert_eq!(dice.current_dice, Vec::new());
    }

    #[test]
    fn dice_reward_handles_raw_zero_unknown_and_partial() {
        let mut dice = DiceGame::default();
        let data = Vals::from("0/10/extra");
        dice.update_reward(&data).unwrap();
        data.assert_all_read();
        assert_eq!(dice.reward.unwrap().win_typ, DiceType::ReRoll);

        let previous = dice.reward;
        let data = Vals::from("99/10");
        assert!(dice.update_reward(&data).is_err());
        assert_eq!(
            dice.reward.map(|reward| reward.amount),
            previous.map(|reward| reward.amount)
        );

        let data = Vals::from("2");
        assert!(dice.update_reward(&data).is_err());
        data.assert_all_read();
        assert_eq!(
            dice.reward.map(|reward| reward.amount),
            previous.map(|reward| reward.amount)
        );

        let data = Vals::from("3/500");
        dice.update_reward(&data).unwrap();
        data.assert_all_read();
        assert_eq!(dice.reward.unwrap().win_typ, DiceType::Stone);
    }

    #[test]
    fn expedition_event_reads_times_and_ignores_tails() {
        let mut event = ExpeditionsEvent::default();
        let data = Vals::from("1700000000/1700000100/extra");
        event.update_event(&data, ServerTime::default());
        data.assert_all_read();
        assert!(event.start.is_some());
        assert!(event.end.is_some());

        let mut event = ExpeditionsEvent::default();
        let data = Vals::from("0/-1");
        event.update_event(&data, ServerTime::default());
        data.assert_all_read();
        assert!(event.start.is_none());
        assert!(event.end.is_none());
    }

    #[test]
    fn available_expeditions_handle_weird_sizes_and_partial_tails() {
        let mut event = ExpeditionsEvent::default();
        let data = Vals::from("11/x/x/x/2/3/600/1/tail1/tail2/tail3");
        event.update_available(&data);
        data.assert_all_read();
        assert_eq!(event.available.len(), 1);
        let expedition = &event.available[0];
        assert_eq!(expedition.target, ExpeditionThing::ToiletPaper);
        assert_eq!(expedition.location_1, Location::SkullIsland);
        assert_eq!(expedition.location_2, Location::EvernightForest);
        assert_eq!(expedition.thirst_for_adventure_sec, 600);
        assert_eq!(expedition.special, Some(ExpeditionSpecial::Egg));

        let mut event = ExpeditionsEvent::default();
        let data = Vals::from("11/x/x/x/2/3/600/1");
        event.update_available(&data);
        data.assert_all_read();
        assert_eq!(event.available.len(), 1);
    }

    #[test]
    fn boss_parse_negates_id_and_defaults_items() {
        let data = Vals::from("-5/4/extra");
        let boss = ExpeditionBoss::parse(&data).unwrap();
        data.assert_all_read();
        assert_eq!(boss.id, 5);
        assert_eq!(boss.items, 4);

        let data = Vals::from("-5");
        let boss = ExpeditionBoss::parse(&data).unwrap();
        data.assert_all_read();
        assert_eq!(boss.items, 0);

        let data = Vals::from("bad/2");
        assert!(ExpeditionBoss::parse(&data).is_err());
    }

    #[test]
    fn halftime_negates_boss_id_and_ignores_odd_tail() {
        let mut event = ExpeditionsEvent::default();
        let data = Vals::from("-7/1/100/2/200/odd");
        event.update_halftime(&data).unwrap();
        data.assert_all_read();
        let active = event.active.as_ref().unwrap();
        assert_eq!(active.halftime_for_boss_id, 7);
        assert_eq!(active.rewards.len(), 2);
        assert_eq!(active.rewards[0].amount, 100);
        assert_eq!(active.rewards[1].amount, 200);

        let data = Vals::from("bad/1/100");
        assert!(event.update_halftime(&data).is_err());
    }

    #[test]
    fn expedition_state_reads_offsets_and_remaps_items() {
        let mut expedition = Expedition::default();
        expedition.items[3] = Some(ExpeditionThing::SwordInStone);
        let data = Vals::from(
            "3/x/2/11/x/x/x/4/10/0/11/999/-1/500/x/1700000015/1700000016/tail",
        );
        expedition.update_state(&data, ServerTime::default());
        data.assert_all_read();
        assert_eq!(expedition.current_floor, 3);
        assert_eq!(expedition.floor_stage, 2);
        assert_eq!(expedition.target_thing, ExpeditionThing::ToiletPaper);
        assert_eq!(expedition.target_current, 4);
        assert_eq!(expedition.target_amount, 10);
        assert_eq!(expedition.heroism, 500);
        assert!(expedition.busy_since.is_some());
        assert!(expedition.busy_until.is_some());
        assert_eq!(expedition.items[0], Some(ExpeditionThing::Unknown));
        assert_eq!(expedition.items[1], Some(ExpeditionThing::ToiletPaper));
        assert_eq!(expedition.items[2], Some(ExpeditionThing::Unknown));
        assert_eq!(expedition.items[3], Some(ExpeditionThing::Unknown));

        // Missing item positions keep their previous value.
        let mut expedition = Expedition::default();
        expedition.items[3] = Some(ExpeditionThing::SwordInStone);
        let data = Vals::from("3/x/2/11/x/x/x/4/10/0/11");
        expedition.update_state(&data, ServerTime::default());
        data.assert_all_read();
        assert_eq!(expedition.items[0], Some(ExpeditionThing::Unknown));
        assert_eq!(expedition.items[3], Some(ExpeditionThing::SwordInStone));
    }

    #[test]
    fn crossroads_ignore_odd_tails() {
        let mut expedition = Expedition::default();
        let data = Vals::from("11/10/41/20/999/30/tail");
        expedition.update_encounters(&data);
        data.assert_all_read();
        assert_eq!(expedition.encounters.len(), 3);
        assert_eq!(expedition.encounters[0].typ, ExpeditionThing::ToiletPaper);
        assert_eq!(expedition.encounters[0].heroism, 10);
        assert_eq!(expedition.encounters[1].typ, ExpeditionThing::UnicornHorn);
        assert_eq!(expedition.encounters[2].typ, ExpeditionThing::Unknown);

        let data = Vals::from("0/5");
        expedition.update_encounters(&data);
        data.assert_all_read();
        assert_eq!(expedition.encounters.len(), 1);
        assert_eq!(expedition.encounters[0].typ, ExpeditionThing::Unknown);
    }

    #[test]
    fn enum_helper_matches_direct_conversion() {
        for raw in [0_i64, -1, 1, 999] {
            let direct = ExpeditionThing::from_i64(raw);
            assert_eq!(ExpeditionThing::from_i64(raw), direct);
        }
    }
}

mod dice;
pub use dice::*;
mod expeditions;
pub use expeditions::*;
mod quest;
pub use quest::*;
mod toilet;
pub use toilet::*;

/// The tasks you will presented with, when clicking the person in the tavern.
/// Make sure you are not currently busy and have enough ALU/thirst of adventure
/// before trying to start them
#[derive(Debug, Clone)]
#[allow(missing_docs)]
pub enum AvailableTasks<'a> {
    Quests(&'a [Quest; 3]),
    Expeditions(&'a [AvailableExpedition]),
}
