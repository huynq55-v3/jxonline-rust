//! Disk reader for the JX GameServer tree.
//!
//! Virtual paths use the game's form, `\settings\Skills.txt`. The server
//! build keeps those files loose under `data/server` and does not open paks.

mod ini;
mod obstacle;
mod tab;
mod text;
mod vfs;

pub use ini::IniFile;
pub use obstacle::{
    is_blocked, is_blocked_at_point, locate, obstacle_halves_of, obstacle_kind,
    obstacle_kind_at_point, obstacles_of, ObstacleHalves, Obstacles, OBSTACLE_FLY, OBSTACLE_JUMP,
    OBSTACLE_JUMP_FLY, OBSTACLE_NORMAL, OBSTACLE_NULL, OBS_HALF_LB, OBS_HALF_LT, OBS_HALF_NONE,
    OBS_HALF_RB, OBS_HALF_RT,
};
pub use tab::TabFile;
pub use text::{decode_gbk, encode_gbk};
pub use vfs::{normalize, DataError, DataRoot};
