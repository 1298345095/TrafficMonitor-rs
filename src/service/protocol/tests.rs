use super::*;

#[test]
fn requests_preserve_the_existing_v1_wire_bytes() {
    let cases = [
        (Request::Status, *b"TMR1\0\0\0\0\0\0\0\0\0\0\0\0"),
        (
            Request::Collection(true),
            *b"TMR1\x01\0\0\0\0\0\0\0\0\0\0\0",
        ),
        (
            Request::Collection(false),
            *b"TMR1\x02\0\0\0\0\0\0\0\0\0\0\0",
        ),
        (
            Request::Snapshot { diagnostics: false },
            *b"TMR1\x03\0\0\0\0\0\0\0\0\0\0\0",
        ),
        (
            Request::Snapshot { diagnostics: true },
            *b"TMR1\x03\x01\0\0\0\0\0\0\0\0\0\0",
        ),
        (Request::Intervals, *b"TMR1\x06\0\0\0\0\0\0\0\0\0\0\0"),
        (
            Request::Refresh(500),
            *b"TMR1\x05\0\0\0\xf4\x01\0\0\0\0\0\0",
        ),
        (
            Request::SelectNetwork {
                selection: NetworkSelection::Automatic,
                changed: false,
            },
            *b"TMR1\x04\0\0\0\0\0\0\0\0\0\0\0",
        ),
        (
            Request::SelectNetwork {
                selection: NetworkSelection::All,
                changed: true,
            },
            *b"TMR1\x04\x02\x01\0\0\0\0\0\0\0\0\0",
        ),
        (
            Request::SelectNetwork {
                selection: NetworkSelection::Interface(0x0102_0304_0506_0708),
                changed: true,
            },
            *b"TMR1\x04\x01\x01\0\x08\x07\x06\x05\x04\x03\x02\x01",
        ),
    ];
    for (request, wire) in cases {
        assert_eq!(request.encode().unwrap(), wire);
        assert_eq!(Request::decode(&wire).unwrap(), request);
    }
}

#[test]
fn requests_reject_unknown_commands_lengths_magic_and_reserved_bytes() {
    for length in [0, 4, 15, 17, 32] {
        assert_eq!(
            Request::decode(&vec![0; length]).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
    }
    let mut wrong_magic = *b"TMR1\0\0\0\0\0\0\0\0\0\0\0\0";
    wrong_magic[3] = b'2';
    assert!(Request::decode(&wrong_magic).is_err());
    for command in 7..=255 {
        let mut bytes = *b"TMR1\0\0\0\0\0\0\0\0\0\0\0\0";
        bytes[4] = command;
        assert!(Request::decode(&bytes).is_err());
    }
    for command in [0, 1, 2, 3, 6] {
        for offset in 5..16 {
            let mut bytes = *b"TMR1\0\0\0\0\0\0\0\0\0\0\0\0";
            bytes[4] = command;
            // Diagnostics is the only flag accepted by a fixed command.
            bytes[offset] = if command == 3 && offset == 5 { 2 } else { 1 };
            assert!(
                Request::decode(&bytes).is_err(),
                "command {command}, offset {offset}"
            );
        }
    }
    let mut diagnostics_reserved = *b"TMR1\x03\x01\0\0\0\0\0\0\0\0\0\0";
    diagnostics_reserved[6] = 1;
    assert!(Request::decode(&diagnostics_reserved).is_err());
}

#[test]
fn network_selection_rejects_noncanonical_flags_and_unused_interface_ids() {
    for choice in [0, 2] {
        for offset in 8..16 {
            let mut bytes = *b"TMR1\x04\0\0\0\0\0\0\0\0\0\0\0";
            bytes[5] = choice;
            bytes[offset] = 1;
            assert!(Request::decode(&bytes).is_err());
        }
    }
    for (offset, value) in [(5, 3), (6, 2), (7, 1)] {
        let mut bytes = *b"TMR1\x04\x01\0\0\0\0\0\0\0\0\0\0";
        bytes[offset] = value;
        assert!(Request::decode(&bytes).is_err());
    }
    assert_eq!(
        Request::decode(b"TMR1\x04\x01\0\0\0\0\0\0\0\0\0\0").unwrap(),
        Request::SelectNetwork {
            selection: NetworkSelection::Interface(0),
            changed: false
        },
    );
}

#[test]
fn refresh_range_and_reserved_fields_match_the_existing_contract() {
    for milliseconds in [100_u32, 250, 500, 1000, 2000] {
        let mut bytes = *b"TMR1\x05\0\0\0\0\0\0\0\0\0\0\0";
        bytes[8..12].copy_from_slice(&milliseconds.to_le_bytes());
        assert_eq!(
            Request::decode(&bytes).unwrap(),
            Request::Refresh(milliseconds)
        );
    }
    for milliseconds in [0_u32, 99, 2001, u32::MAX] {
        let mut bytes = *b"TMR1\x05\0\0\0\0\0\0\0\0\0\0\0";
        bytes[8..12].copy_from_slice(&milliseconds.to_le_bytes());
        assert_eq!(
            Request::decode(&bytes).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        assert_eq!(
            Request::Refresh(milliseconds).encode().unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
    }
    for offset in [5, 6, 7, 12, 13, 14, 15] {
        let mut bytes = *b"TMR1\x05\0\0\0\xf4\x01\0\0\0\0\0\0";
        bytes[offset] = 1;
        assert!(Request::decode(&bytes).is_err());
    }
}

#[test]
fn status_preserves_zero_cadence_and_rejects_invalid_responses() {
    let status = CollectionStatus {
        state: CollectionState::Requested,
        requests: 0x0102_0304,
        refresh_ms: 500,
    };
    let wire = *b"TMS1\x01\0\0\0\x04\x03\x02\x01\xf4\x01\0\0";
    assert_eq!(status.encode(), wire);
    assert_eq!(CollectionStatus::decode(&wire).unwrap(), status);
    for milliseconds in [0_u32, 100, 2000] {
        let mut bytes = wire;
        bytes[12..16].copy_from_slice(&milliseconds.to_le_bytes());
        assert_eq!(
            CollectionStatus::decode(&bytes).unwrap().refresh_ms,
            milliseconds
        );
    }
    let idle = CollectionStatus {
        state: CollectionState::Idle,
        requests: 0,
        refresh_ms: 0,
    };
    assert_eq!(
        CollectionStatus::decode(b"TMS1\0\0\0\0\0\0\0\0\0\0\0\0").unwrap(),
        idle
    );
    for (offset, value) in [(0, 0), (4, 2), (5, 1), (6, 1), (7, 1)] {
        let mut bytes = wire;
        bytes[offset] = value;
        assert!(CollectionStatus::decode(&bytes).is_err());
    }
    for milliseconds in [1_u32, 99, 2001, u32::MAX] {
        let mut bytes = wire;
        bytes[12..16].copy_from_slice(&milliseconds.to_le_bytes());
        assert!(CollectionStatus::decode(&bytes).is_err());
    }
    assert!(CollectionStatus::decode(&wire[..15]).is_err());
    assert!(CollectionStatus::decode(&[0; 17]).is_err());
}
