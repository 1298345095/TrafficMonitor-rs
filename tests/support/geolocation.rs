#![allow(
    dead_code,
    reason = "different integration fixtures exercise different address families"
)]

pub fn single_v4(payload: &str) -> Vec<u8> {
    // Literal xdb layout: one 1.0.0.0/24 segment; inclusive start=end index pointers.
    let mut bytes = vec![0; 256 + 524_288];
    let data = u32::try_from(bytes.len()).unwrap();
    bytes.extend_from_slice(payload.as_bytes());
    let index = u32::try_from(bytes.len()).unwrap();
    bytes.extend_from_slice(&0x0100_0000_u32.to_le_bytes());
    bytes.extend_from_slice(&0x0100_00ff_u32.to_le_bytes());
    bytes.extend_from_slice(&u16::try_from(payload.len()).unwrap().to_le_bytes());
    bytes.extend_from_slice(&data.to_le_bytes());
    bytes[0..2].copy_from_slice(&3_u16.to_le_bytes());
    bytes[8..12].copy_from_slice(&index.to_le_bytes());
    bytes[12..16].copy_from_slice(&index.to_le_bytes());
    bytes[16..18].copy_from_slice(&4_u16.to_le_bytes());
    bytes[18..20].copy_from_slice(&4_u16.to_le_bytes());
    let bucket = 256 + 256 * 8;
    bytes[bucket..bucket + 4].copy_from_slice(&index.to_le_bytes());
    bytes[bucket + 4..bucket + 8].copy_from_slice(&index.to_le_bytes());
    bytes
}

pub fn single_v6(payload: &str) -> Vec<u8> {
    let mut bytes = vec![0; 256 + 524_288];
    let data = u32::try_from(bytes.len()).unwrap();
    bytes.extend_from_slice(payload.as_bytes());
    let index = u32::try_from(bytes.len()).unwrap();
    bytes.extend_from_slice(&"2400::".parse::<std::net::Ipv6Addr>().unwrap().octets());
    bytes.extend_from_slice(&"2400::ffff".parse::<std::net::Ipv6Addr>().unwrap().octets());
    bytes.extend_from_slice(&u16::try_from(payload.len()).unwrap().to_le_bytes());
    bytes.extend_from_slice(&data.to_le_bytes());
    bytes[0..2].copy_from_slice(&3_u16.to_le_bytes());
    bytes[8..12].copy_from_slice(&index.to_le_bytes());
    bytes[12..16].copy_from_slice(&index.to_le_bytes());
    bytes[16..18].copy_from_slice(&6_u16.to_le_bytes());
    bytes[18..20].copy_from_slice(&4_u16.to_le_bytes());
    let bucket = 256 + 0x2400 * 8;
    bytes[bucket..bucket + 4].copy_from_slice(&index.to_le_bytes());
    bytes[bucket + 4..bucket + 8].copy_from_slice(&index.to_le_bytes());
    bytes
}
