use std::net::{Ipv4Addr, SocketAddrV4};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Datagram {
    pub source: SocketAddrV4,
    pub destination: SocketAddrV4,
    pub ipv4_bytes: u16,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum PacketError {
    Header,
    Length,
    Fragment,
}

pub(super) fn decode(bytes: &[u8]) -> Result<Option<Datagram>, PacketError> {
    if bytes.len() < 20 || bytes[0] >> 4 != 4 {
        return Err(PacketError::Header);
    }
    let header = usize::from(bytes[0] & 15) * 4;
    let total = u16::from_be_bytes([bytes[2], bytes[3]]);
    let length = usize::from(total);
    if header < 20 || header > length || length > bytes.len() {
        return Err(PacketError::Length);
    }
    if bytes[9] != 17 {
        return Ok(None);
    }
    if bytes[6] & 0x80 != 0 {
        return Err(PacketError::Header);
    }
    if u16::from_be_bytes([bytes[6], bytes[7]]) & 0x3fff != 0 {
        return Err(PacketError::Fragment);
    }
    if length - header < 8 {
        return Err(PacketError::Length);
    }
    let udp = &bytes[header..length];
    let udp_length = usize::from(u16::from_be_bytes([udp[4], udp[5]]));
    if udp_length < 8 || udp_length > udp.len() {
        return Err(PacketError::Length);
    }
    Ok(Some(Datagram {
        source: SocketAddrV4::new(
            Ipv4Addr::new(bytes[12], bytes[13], bytes[14], bytes[15]),
            u16::from_be_bytes([udp[0], udp[1]]),
        ),
        destination: SocketAddrV4::new(
            Ipv4Addr::new(bytes[16], bytes[17], bytes[18], bytes[19]),
            u16::from_be_bytes([udp[2], udp[3]]),
        ),
        ipv4_bytes: total,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn malformed_ipv4_udp_lengths_and_reserved_flags_never_form_a_valid_zero_measurement() {
        let mut packet = [0_u8; 32];
        packet[0] = 0x45;
        packet[2..4].copy_from_slice(&32_u16.to_be_bytes());
        packet[9] = 17;
        packet[24..26].copy_from_slice(&12_u16.to_be_bytes());
        for end in 0..packet.len() {
            assert!(
                decode(&packet[..end]).is_err(),
                "truncated input length {end}"
            );
        }
        for (offset, bytes) in [
            (0, vec![0x65]),
            (0, vec![0x44]),
            (0, vec![0x4f]),
            (2, vec![0, 27]),
            (2, vec![0, 33]),
            (24, vec![0, 7]),
            (24, vec![0, 13]),
            (6, vec![0x80, 0]),
        ] {
            let mut malformed = packet;
            malformed[offset..offset + bytes.len()].copy_from_slice(&bytes);
            assert!(
                decode(&malformed).is_err(),
                "malformed field at {offset}: {bytes:?}"
            );
        }
        assert!(
            decode(&packet).unwrap().is_some(),
            "source port and checksum may legitimately be zero in IPv4 UDP"
        );
    }

    #[test]
    fn fragmented_udp_is_explicitly_unavailable_instead_of_decoding_fragment_payload_as_ports() {
        let mut packet = [0_u8; 32];
        packet[0] = 0x45;
        packet[2..4].copy_from_slice(&32_u16.to_be_bytes());
        packet[9] = 17;
        packet[24..26].copy_from_slice(&12_u16.to_be_bytes());
        for flags in [0x2000_u16, 1, 0x2001] {
            packet[6..8].copy_from_slice(&flags.to_be_bytes());
            assert_eq!(decode(&packet), Err(PacketError::Fragment));
        }
        packet[6..8].copy_from_slice(&0x4000_u16.to_be_bytes());
        assert!(
            decode(&packet).unwrap().is_some(),
            "Don't Fragment is not a fragmented datagram"
        );
        packet[6..8].copy_from_slice(&1_u16.to_be_bytes());
        packet[9] = 6;
        assert!(
            decode(&packet).unwrap().is_none(),
            "other protocols cannot invalidate UDP capture"
        );
    }

    #[test]
    fn ipv4_options_locate_udp_header_and_account_full_ipv4_length() {
        let mut packet = [0_u8; 44];
        packet[0] = 0x46;
        packet[2..4].copy_from_slice(&44_u16.to_be_bytes());
        packet[9] = 17;
        packet[12..16].copy_from_slice(&[192, 0, 2, 1]);
        packet[16..20].copy_from_slice(&[203, 0, 113, 2]);
        packet[24..26].copy_from_slice(&5000_u16.to_be_bytes());
        packet[26..28].copy_from_slice(&443_u16.to_be_bytes());
        packet[28..30].copy_from_slice(&20_u16.to_be_bytes());
        let parsed = decode(&packet).unwrap().unwrap();
        assert_eq!(parsed.source.to_string(), "192.0.2.1:5000");
        assert_eq!(parsed.destination.to_string(), "203.0.113.2:443");
        assert_eq!(
            parsed.ipv4_bytes, 44,
            "the baseline counts IP and UDP headers, not just the twelve payload bytes"
        );
    }
}
