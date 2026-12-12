//! The quantity words and units beyond the first set.

pub struct Words {
    pub duration: u32,
    pub dt: f32,
    pub uptime: u64,
    pub sample_rate: u32,
    pub bandwidth: u32,
    pub torque: i16,
    pub link_bitrate: u32,
    pub tx_power_dbm: i8,
    pub capacity_mah: u32,
    pub wheel_m: f32,
    pub bolt_nm: u16,
    pub accel_mps2: f32,
    pub ambient_lux: u16,
    pub humidity: u8,
}
