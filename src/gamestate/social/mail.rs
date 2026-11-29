#[cfg(feature = "serde")]
extern crate serde;
use chrono::{DateTime, Local};
use log::warn;
use num_derive::FromPrimitive;
use num_traits::FromPrimitive;

use super::*;
use crate::{
    PlayerId,
    error::SFError,
    gamestate::{ServerTime, character::Portrait, items::Item},
    response::Vals,
};

#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Mail {
    /// All the fights, that the character has stored for some reason
    pub combat_log: Vec<CombatLogEntry>,
    /// The amount of messages the inbox can store
    pub inbox_capacity: u16,
    /// Messages and notifications
    pub inbox: Vec<InboxEntry>,
    /// News from the server
    pub news_inbox: Vec<NewsEntry>,
    /// Items and resources from item codes/twitch drops, that you can claim
    pub claimables: Vec<ClaimableMail>,
    /// If you open a message, or news entry (via command), this here will
    /// contain the opened message
    pub open_msg: Option<String>,
    /// A preview of a claimable. You can get this via
    /// `Command::ClaimablePreview`
    pub open_claimable: Option<ClaimablePreview>,
}

impl OtherPlayer {
    pub(crate) fn update_pet_bonus(
        &mut self,
        data: &Vals<'_>,
    ) -> Result<(), SFError> {
        data.ignore(0, "unknown pet bonus value");
        // The order of these makes no sense. It is neither pet,
        // nor attribute order.
        let constitution = data.u32(1)?;
        let dexterity = data.u32(2)?;
        let intelligence = data.u32(3)?;
        let luck = data.u32(4)?;
        let strength = data.u32(5)?;
        data.ignore(6..data.len(), "extra pet bonus values");

        let attributes = &mut self.attribute_pet_bonus;
        *attributes.get_mut(AttributeType::Constitution) = constitution;
        *attributes.get_mut(AttributeType::Dexterity) = dexterity;
        *attributes.get_mut(AttributeType::Intelligence) = intelligence;
        *attributes.get_mut(AttributeType::Luck) = luck;
        *attributes.get_mut(AttributeType::Strength) = strength;
        Ok(())
    }

    pub(crate) fn update_fortress(&mut self, data: &Vals<'_>) {
        let mut fortress = self.fortress.clone().unwrap_or_default();
        fortress.upgrade_count = data.u32_or(0, 0);
        fortress.fortifications_level = data.u16_or(1, 0);
        fortress.archer_count = data.u16_or(2, 0);
        fortress.mage_count = data.u16_or(3, 0);
        fortress.lootable_wood = data.u64_or(4, 0);
        fortress.lootable_stone = data.u64_or(5, 0);
        data.ignore(6..data.len(), "extra other-player fortress values");
        self.fortress = Some(fortress);
    }

    pub(crate) fn update(
        &mut self,
        data: &Vals<'_>,
        server_time: ServerTime,
    ) -> Result<(), SFError> {
        let mut updated = self.clone();
        data.ignore(0, "unknown other-player save value");
        updated.player_id = data.u32_or(1, 0);
        data.ignore(2, "unknown other-player save value");
        let raw_level = data.i64(3)? & 0xffff;
        updated.level = u16::try_from(raw_level).unwrap_or_else(|_| {
            warn!("Invalid value for level in server response: {raw_level}");
            0
        });
        updated.experience = data.u64_or(4, 0);
        updated.next_level_xp = data.u64_or(5, 0);
        updated.honor = data.u32_or(6, 0);
        updated.rank = data.u32_or(7, 0);
        updated.portrait = Portrait::parse_vals(&data.window(8..20));

        let raw_race = data.i64(18)?;
        updated.race = FromPrimitive::from_i64(raw_race).ok_or_else(|| {
            SFError::ParsingError("char race", raw_race.to_string())
        })?;
        let raw_class = data.i64(20)?;
        let mapped_class = raw_class.wrapping_sub(1);
        updated.class =
            FromPrimitive::from_i64(mapped_class).ok_or_else(|| {
                SFError::ParsingError(
                    "character class",
                    mapped_class.to_string(),
                )
            })?;

        let raw_mount = data.i64(21)?;
        let masked_mount = raw_mount & 0xff;
        updated.mount = FromPrimitive::from_i64(masked_mount);
        if updated.mount.is_none() && !matches!(masked_mount, 0 | -1) {
            warn!("There might be a new character mount -> {masked_mount}");
        }

        data.ignore(22, "unknown other-player save value");
        updated.armor = data.u64_or(23, 0);
        updated.min_damage = data.u32_or(24, 0);
        updated.max_damage = data.u32_or(25, 0);
        let raw_portal_damage = data.i64(26)?;
        updated.portal_dmg_bonus =
            u32::try_from(raw_portal_damage).map_err(|_| {
                SFError::ParsingError(
                    "portal dmg bonus",
                    raw_portal_damage.to_string(),
                )
            })?;
        data.ignore(27, "unknown other-player save value");
        updated.portal_hp_bonus = data.u32_or(28, 0);
        updated.mount_end = data.server_time(29, server_time)?;

        update_attribute_block(&mut updated.attribute_basis, data, 30)?;
        update_attribute_block(&mut updated.attribute_additions, data, 35)?;
        update_attribute_block(&mut updated.attribute_times_bought, data, 40)?;

        let scrapbook_count = data.i64(66)?;
        if scrapbook_count >= 10000 {
            let raw_scrapbook = scrapbook_count - 10000;
            updated.scrapbook_count =
                Some(u32::try_from(raw_scrapbook).unwrap_or_else(|_| {
                    warn!(
                        "Invalid value for scrapbook count in server \
                         response: {raw_scrapbook}"
                    );
                    0
                }));
        }
        updated.gladiator_lvl = data.u32_or(69, 0);

        data.ignore(45..66, "unmodelled other-player save values");
        data.ignore(67..69, "unmodelled other-player save values");
        data.ignore(70..data.len(), "extra other-player save values");
        *self = updated;
        Ok(())
    }

    pub(crate) fn update_unit_levels(&mut self, data: &Vals<'_>) {
        let level = data.u16_or(0, 0);
        data.ignore(1..data.len(), "extra other-player unit levels");
        self.wall_combat_lvl = level;
    }
}

#[derive(Debug, Clone, FromPrimitive)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum CombatMessageType {
    Arena = 0,
    Quest = 1,
    GuildFight = 2,
    GuildRaid = 3,
    Dungeon = 4,
    TowerFight = 5,
    LostFight = 6,
    WonFight = 7,
    FortressFight = 8,
    FortressDefense = 9,
    ShadowWorld = 12,
    FortressDefenseAlreadyCountered = 109,
    PetAttack = 14,
    PetDefense = 15,
    Underworld = 16,
    Twister = 25,
    GuildFightLost = 26,
    GuildFightWon = 27,
}

#[derive(Debug, Clone, FromPrimitive)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum MessageType {
    Normal,
    GuildInvite,
    GuildKicked,
}

#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CombatLogEntry {
    pub msg_id: i64,
    pub player_name: String,
    pub won: bool,
    pub battle_type: CombatMessageType,
    pub time: DateTime<Local>,
}

impl CombatLogEntry {
    pub(crate) fn parse(
        data: &Vals<'_>,
        server_time: ServerTime,
    ) -> Result<CombatLogEntry, SFError> {
        let msg_id = data.i64(0)?;
        let player_name = data.str(1)?.to_owned();
        let won = data.str(2)? == "1";
        let battle_type = data.i64(3)?;
        let timestamp = data.i64(4)?;
        let time = server_time
            .convert_to_local(timestamp, "combat time")
            .ok_or_else(|| {
                SFError::ParsingError("combat time", timestamp.to_string())
            })?;
        let battle_type =
            FromPrimitive::from_i64(battle_type).ok_or_else(|| {
                SFError::ParsingError(
                    "combat mt",
                    format!("{battle_type} @ {time:?}"),
                )
            })?;
        data.ignore(5..data.len(), "extra combat log values");
        Ok(Self {
            msg_id,
            player_name,
            won,
            battle_type,
            time,
        })
    }
}

#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct InboxEntry {
    pub msg_typ: MessageType,
    pub from: String,
    pub msg_id: i32,
    pub title: String,
    pub date: DateTime<Local>,
    pub read: bool,
}

impl InboxEntry {
    pub(crate) fn parse(
        msg: &str,
        server_time: ServerTime,
    ) -> Result<InboxEntry, SFError> {
        let parts = msg.splitn(4, ',').collect::<Vec<_>>();
        let raw_title_date =
            parts.get(3).ok_or_else(|| SFError::TooShortResponse {
                name: "msg title/date",
                pos: 3,
                array: format!("{parts:?}"),
            })?;
        let Some((title, date)) = raw_title_date.rsplit_once(',') else {
            return Err(SFError::ParsingError(
                "title/msg comma",
                msg.to_string(),
            ));
        };

        let msg_typ = match title {
            "3" => MessageType::GuildKicked,
            "5" => MessageType::GuildInvite,
            x if x.chars().all(|a| a.is_ascii_digit()) => {
                return Err(SFError::ParsingError(
                    "msg typ",
                    title.to_string(),
                ));
            }
            _ => MessageType::Normal,
        };

        let Some(date) = date
            .parse()
            .ok()
            .and_then(|a| server_time.convert_to_local(a, "msg_date"))
        else {
            return Err(SFError::ParsingError("msg date", date.to_string()));
        };

        let from = parts.get(1).ok_or_else(|| SFError::TooShortResponse {
            name: "inbox from",
            pos: 1,
            array: format!("{parts:?}"),
        })?;
        let raw_msg_id =
            parts.first().ok_or_else(|| SFError::TooShortResponse {
                name: "msg_id",
                pos: 0,
                array: format!("{parts:?}"),
            })?;
        let msg_id =
            warning_from_str(raw_msg_id, "msg_id").ok_or_else(|| {
                SFError::ParsingError("msg_id", raw_msg_id.to_string())
            })?;
        let raw_read =
            parts.get(2).ok_or_else(|| SFError::TooShortResponse {
                name: "inbox read",
                pos: 2,
                array: format!("{parts:?}"),
            })?;

        Ok(InboxEntry {
            msg_typ,
            date,
            from: from.to_string(),
            msg_id,
            title: from_sf_string(title.trim_end_matches('\t')),
            read: *raw_read != "0",
        })
    }
}

#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct NewsEntry {
    /// The id used to read the full contents of this message
    pub news_id: i64,
    /// The titel of this news entry
    pub title: String,
    /// The time at which this news entry was distributed to players
    pub date: DateTime<Local>,
    /// Has this news entry been opened before?
    pub read: bool,
    // There is an icon here as well, but we do not care
}
#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RelationEntry {
    pub id: PlayerId,
    pub name: String,
    pub guild: String,
    pub level: u16,
    pub relation: Relationship,
}

#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ClaimableMail {
    pub msg_id: i64,
    pub typ: ClaimableMailType,
    pub status: ClaimableStatus,
    pub name: String,
    pub received: Option<DateTime<Local>>,
    pub claimable_until: Option<DateTime<Local>>,
}

impl ClaimableMail {
    pub(crate) fn parse(
        data: &Vals<'_>,
        server_time: ServerTime,
    ) -> Option<Self> {
        let (
            Ok(msg_id),
            Ok(raw_status),
            Ok(raw_typ),
            Ok(name),
            Ok(start),
            Ok(end),
        ) = (
            data.i64(0),
            data.str(1),
            data.i64(2),
            data.str(3),
            data.i64(4),
            data.i64(5),
        )
        else {
            data.ignore_all("malformed claimable mail record");
            return None;
        };

        let status = match raw_status {
            "0" => ClaimableStatus::Unread,
            "1" => ClaimableStatus::Read,
            "2" => ClaimableStatus::Claimed,
            x => {
                warn!("Unknown claimable status: {x}");
                ClaimableStatus::Claimed
            }
        };

        data.ignore(6..data.len(), "extra claimable mail values");
        Some(Self {
            msg_id,
            typ: FromPrimitive::from_i64(raw_typ).unwrap_or_default(),
            status,
            name: name.to_owned(),
            received: server_time.convert_to_local(start, "p start"),
            claimable_until: server_time.convert_to_local(end, "p end"),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Copy)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ClaimableStatus {
    Unread,
    Read,
    Claimed,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, FromPrimitive)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ClaimableMailType {
    Coupon = 10,
    SupermanDelivery = 11,
    TwitchDrop = 12,
    #[default]
    GenericDelivery,
}

#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ClaimablePreview {
    pub items: Vec<Item>,
    pub resources: Vec<Reward>,
}
