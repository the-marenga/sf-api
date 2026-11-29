#![allow(clippy::module_name_repetitions)]
use chrono::{DateTime, Local};
use enum_map::{Enum, EnumMap};
use num_bigint::BigInt;
use strum::EnumIter;

use super::{ServerTime, Vals};

/// The idle clicker game where you invest money and get runes by sacrificing
#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct IdleGame {
    /// The current amount of money the player
    pub current_money: BigInt,
    /// The current amount of runes the player
    pub current_runes: BigInt,
    /// The amount of times the player reset their idle game
    pub resets: u32,
    /// Runes you get, when you sacrifice
    pub sacrifice_runes: BigInt,
    /// The time at which new items will be present in the shop
    pub merchant_new_goods: DateTime<Local>,
    /// I think this the total amount of money you have sacrificed, or the last
    /// plus X, or something related to that. I am not sure and I do not
    /// really care
    pub total_sacrificed: BigInt,
    // Slightly larger than current_money, but I have no Idea why.
    _current_money_2: BigInt,
    /// Information about all the possible buildings
    pub buildings: EnumMap<IdleBuildingType, IdleBuilding>,
}

/// A single building in the idle game
#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct IdleBuilding {
    /// The current level of this building
    pub level: u32,
    /// The amount of money this earns on the next gather
    pub earning: BigInt,
    /// The time at which this building started it's production cycle. Note
    /// that this is likely to be in the past for quickly producing
    /// buildings
    pub cycle_start: Option<DateTime<Local>>,
    /// The time at which this building will finish it's current production
    /// cycle. Note that this is likely to be in the past for quickly producing
    /// buildings
    pub cycle_end: Option<DateTime<Local>>,
    /// Has the upgrade for this building been bought?
    pub golden: bool,
    /// The price to upgrade this building once
    pub upgrade_cost: BigInt,
    /// The price to upgrade this building 10x
    pub upgrade_cost_10x: BigInt,
    /// The price to upgrade this building 25x
    pub upgrade_cost_25x: BigInt,
    /// The price to upgrade this building 100x
    pub upgrade_cost_100x: BigInt,
}

impl IdleGame {
    pub(crate) fn parse_idle_game(
        data: &Vals<'_>,
        server_time: ServerTime,
    ) -> Option<IdleGame> {
        if data.len() < 118 {
            data.ignore_all("idle game data is too short");
            return None;
        }

        let parsed = (|| {
            let resets = u32::try_from(data.i64(2).ok()?).ok()?;
            let raw_merchant = data.i64(63).ok()?;
            let merchant_new_goods =
                server_time.convert_to_local(raw_merchant, "trader time")?;

            let mut res = IdleGame {
                resets,
                merchant_new_goods,
                current_money: data.bigint(72).ok()?,
                total_sacrificed: data.bigint(73).ok()?,
                _current_money_2: data.bigint(74).ok()?,
                sacrifice_runes: data.bigint(75).ok()?,
                current_runes: data.bigint(76).ok()?,
                buildings: EnumMap::default(),
            };

            // We could do this above.. but I do not want to..
            for (pos, building) in
                res.buildings.as_mut_array().iter_mut().enumerate()
            {
                building.level = u32::try_from(data.i64(pos + 3).ok()?).ok()?;
                building.earning = data.bigint(pos + 13).ok()?;
                building.cycle_start = server_time.convert_to_local(
                    data.i64(pos + 23).ok()?,
                    "idle cycle start time",
                );
                building.cycle_end = server_time.convert_to_local(
                    data.i64(pos + 33).ok()?,
                    "idle cycle end time",
                );
                building.golden =
                    data.bigint(pos + 53).ok()? == BigInt::from(1);
                building.upgrade_cost = data.bigint(pos + 78).ok()?;
                building.upgrade_cost_10x = data.bigint(pos + 88).ok()?;
                building.upgrade_cost_25x = data.bigint(pos + 98).ok()?;
                building.upgrade_cost_100x = data.bigint(pos + 108).ok()?;
            }

            data.ignore(0..2, "unused idle values");
            data.ignore(43..52, "unused idle values");
            data.ignore(52, "unused idle value");
            data.ignore(64..72, "unused idle values");
            data.ignore(77, "unused idle value");
            data.ignore(118..data.len(), "extra idle values");
            Some(res)
        })();
        if parsed.is_none() {
            data.ignore_all("malformed idle game data");
        }
        parsed
    }
}

/// The type of a building in the idle game
#[derive(Debug, Clone, Copy, Enum, EnumIter, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[allow(missing_docs)]
pub enum IdleBuildingType {
    Seat = 1,
    PopcornStand,
    ParkingLot,
    Trap,
    Drinks,
    DeadlyTrap,
    VIPSeat,
    Snacks,
    StrayingMonsters,
    Toilet,
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]

    use super::*;

    fn idle_vals(fields: &[(usize, &str)], len: usize) -> Vec<String> {
        let mut values = vec!["0".to_owned(); len];
        for &(pos, value) in fields {
            values[pos] = value.to_owned();
        }
        values
    }

    #[test]
    fn short_idle_data_returns_none_and_marks_everything_read() {
        let raw = ["1"; 117].join("/");
        let data = Vals::from(raw.as_str());
        assert!(
            IdleGame::parse_idle_game(&data, ServerTime::default()).is_none()
        );
        data.assert_all_read();
    }

    #[test]
    fn full_idle_data_parses_all_fields_and_ignores_tails() {
        let fields = [
            (2, "3"),
            (3, "4"),
            (13, "100"),
            (23, "1700000000"),
            (24, "1700000200"),
            (33, "1700000100"),
            (53, "1"),
            (63, "1700000300"),
            (72, "1000"),
            (73, "2000"),
            (74, "3000"),
            (75, "4000"),
            (76, "5000"),
            (78, "10"),
            (88, "20"),
            (98, "30"),
            (108, "40"),
            (118, "tail"),
            (119, "tail"),
        ];
        let raw = idle_vals(&fields, 120).join("/");
        let data = Vals::from(raw.as_str());
        let server_time = ServerTime::default();
        let game = IdleGame::parse_idle_game(&data, server_time).unwrap();
        data.assert_all_read();

        assert_eq!(game.resets, 3);
        assert_eq!(game.current_money, 1000.into());
        assert_eq!(game.total_sacrificed, 2000.into());
        assert_eq!(game.sacrifice_runes, 4000.into());
        assert_eq!(game.current_runes, 5000.into());
        assert_eq!(
            game.merchant_new_goods,
            server_time.convert_to_local(1_700_000_300, "test").unwrap()
        );

        let seat = &game.buildings[IdleBuildingType::Seat];
        assert_eq!(seat.level, 4);
        assert_eq!(seat.earning, 100.into());
        assert_eq!(
            seat.cycle_start,
            Some(server_time.convert_to_local(1_700_000_000, "test").unwrap())
        );
        assert_eq!(
            seat.cycle_end,
            Some(server_time.convert_to_local(1_700_000_100, "test").unwrap())
        );
        assert!(seat.golden);
        assert_eq!(seat.upgrade_cost, 10.into());
        assert_eq!(seat.upgrade_cost_10x, 20.into());
        assert_eq!(seat.upgrade_cost_25x, 30.into());
        assert_eq!(seat.upgrade_cost_100x, 40.into());

        let popcorn = &game.buildings[IdleBuildingType::PopcornStand];
        assert!(!popcorn.golden);
        assert_eq!(
            popcorn.cycle_start,
            Some(server_time.convert_to_local(1_700_000_200, "test").unwrap())
        );
    }

    #[test]
    fn malformed_trader_time_rejects_idle_data() {
        let fields = [(63, "malformed")];
        let raw = idle_vals(&fields, 118).join("/");
        let data = Vals::from(raw.as_str());
        assert!(
            IdleGame::parse_idle_game(&data, ServerTime::default()).is_none()
        );
        data.assert_all_read();
    }

    #[test]
    fn invalid_cycle_timestamps_are_stored_as_none() {
        let fields = [(23, "0"), (24, "1700000200"), (63, "1700000300")];
        let raw = idle_vals(&fields, 118).join("/");
        let data = Vals::from(raw.as_str());
        let server_time = ServerTime::default();
        let game = IdleGame::parse_idle_game(&data, server_time).unwrap();
        data.assert_all_read();

        assert_eq!(game.buildings[IdleBuildingType::Seat].cycle_start, None);
        assert_eq!(
            game.buildings[IdleBuildingType::PopcornStand].cycle_start,
            Some(server_time.convert_to_local(1_700_000_200, "test").unwrap())
        );
    }
}
