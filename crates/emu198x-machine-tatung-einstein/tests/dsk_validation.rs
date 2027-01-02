//! Malformed DSK input must fail before replacing a mounted disk.
use emu198x_machine_tatung_einstein::Einstein;
use emu198x_western_digital_wd1770::RecordedSector;

fn disk(extended: bool) -> Vec<u8> {
    let mut d = vec![0; 0x600];
    let signature: &[u8] = if extended {
        b"EXTENDED CPC DSK File\r\nDisk-Info\r\n"
    } else {
        b"MV - CPCEMU Disk-File\r\nDisk-Info\r\n"
    };
    d[..signature.len()].copy_from_slice(signature);
    d[0x30] = 1;
    d[0x31] = 1;
    d[0x32..0x34].copy_from_slice(&0x500u16.to_le_bytes());
    d[0x34] = 5;
    d[0x100..0x10c].copy_from_slice(b"Track-Info\r\n");
    d[0x114] = 2;
    d[0x115] = 2;
    // Physical order is deliberately the opposite of sector-ID order.
    for (s, id) in [1, 0].into_iter().enumerate() {
        let e = 0x118 + s * 8;
        d[e + 2] = id;
        d[e + 3] = 2;
        d[e + 6..e + 8].copy_from_slice(&512u16.to_le_bytes());
        d[0x200 + s * 512..0x400 + s * 512].fill(0x40 + id);
    }
    d
}

#[test]
fn standard_and_extended_disks_keep_sector_id_order() {
    for extended in [false, true] {
        let mut machine = Einstein::new(vec![0; 8192]);
        machine
            .insert_cpc_dsk(0, &disk(extended))
            .expect("valid disk");
        let mounted = machine.disk(0).expect("mounted");
        assert_eq!(&mounted.data()[..512], &[0x40; 512]);
        assert_eq!(&mounted.data()[512..], &[0x41; 512]);
    }
}

#[test]
fn malformed_counts_sizes_and_missing_payload_are_rejected() {
    let mut cases = Vec::new();
    // Only a standard image takes its sizes from the track header.
    for (extended, offset, value) in [(true, 0x115, 255), (false, 0x114, 64)] {
        let mut d = disk(extended);
        d[offset] = value;
        cases.push(d);
    }
    let mut d = disk(true);
    d.truncate(0x200);
    cases.push(d);
    for d in cases {
        let parsed = std::panic::catch_unwind(|| Einstein::validate_cpc_dsk(&d));
        assert!(
            matches!(parsed, Ok(Err(_))),
            "malformed disk must return an error"
        );
    }
}

#[test]
fn rejected_disk_does_not_replace_live_media() {
    let mut machine = Einstein::new(vec![0; 8192]);
    machine.insert_cpc_dsk(0, &disk(true)).expect("valid disk");
    let before = machine.disk(0).expect("mounted").data().to_vec();
    for extended in [false, true] {
        for (offset, value) in [
            (0x30, 0),
            (0x31, 0),
            (0x31, 3),
            (0x34, 1),
            (0x100, 0),
            (0x110, 1),
            (0x111, 1),
            (0x114, 255),
            (0x115, 0),
            (0x115, 30),
            (0x115, 255),
            (0x11b, 3),
        ] {
            // Each layout has its own way to give a track's length and sizes.
            if (extended && offset == 0x114) || (!extended && offset == 0x34) {
                continue;
            }
            let mut d = disk(extended);
            d[offset] = value;
            assert!(
                machine.insert_cpc_dsk(0, &d).is_err(),
                "accepted {offset:x}={value}"
            );
            assert_eq!(machine.disk(0).expect("still mounted").data(), before);
        }
        for length in [0, 255, 256, 511, 512, 1023, 1535] {
            let mut d = disk(extended);
            d.truncate(length);
            assert!(
                machine.insert_cpc_dsk(0, &d).is_err(),
                "accepted length {length}"
            );
            assert_eq!(machine.disk(0).expect("still mounted").data(), before);
        }
    }
    for stored in [0u16, 1, 511, 513, 65535] {
        let mut d = disk(true);
        d[0x11e..0x120].copy_from_slice(&stored.to_le_bytes());
        assert!(machine.insert_cpc_dsk(0, &d).is_err());
        assert_eq!(machine.disk(0).expect("still mounted").data(), before);
    }
}

#[test]
fn every_sector_size_code_is_bounded_by_the_supplied_payload() {
    for size_code in 0..=u8::MAX {
        let mut d = disk(false);
        d[0x114] = size_code;
        if size_code != 2 {
            assert!(
                Einstein::validate_cpc_dsk(&d).is_err(),
                "accepted N={size_code}"
            );
        }
    }
}

/// The sectors on track 0, side 0, or `None` if the disk is a plain grid.
fn recorded(image: &[u8]) -> Option<Vec<RecordedSector>> {
    let mut machine = Einstein::new(vec![0; 8192]);
    machine.insert_cpc_dsk(0, image).expect("mounts");
    let disk = machine.disk(0).expect("mounted");
    disk.recorded_track(0, 0).map(<[_]>::to_vec)
}

fn sector(id: [u8; 4], fill: u8) -> RecordedSector {
    RecordedSector::new(id, vec![fill; 512]).expect("512 bytes")
}

#[test]
fn a_track_that_is_not_a_plain_grid_keeps_its_own_sectors() {
    // The second sector of the test disk is always the same.
    let second = sector([0, 0, 0, 2], 0x40);
    let changes = [
        // Another track, side or ID, and an ID that is already on the track
        (0x118, 9, sector([9, 0, 1, 2], 0x41)),
        (0x119, 1, sector([0, 1, 1, 2], 0x41)),
        (0x11A, 200, sector([0, 0, 200, 2], 0x41)),
        (0x11A, 0, sector([0, 0, 0, 2], 0x41)),
        // Statuses: a bad ID, and a deleted-data mark
        (
            0x11C,
            0x20,
            sector([0, 0, 1, 2], 0x41).with_id_crc_error(true),
        ),
        (
            0x11D,
            0x40,
            sector([0, 0, 1, 2], 0x41).with_deleted_mark(true),
        ),
    ];
    for extended in [false, true] {
        assert_eq!(recorded(&disk(extended)), None, "a plain grid");
        for (offset, value, first) in &changes {
            let mut image = disk(extended);
            image[*offset] = *value;
            let expected = vec![first.clone(), second.clone()];
            assert_eq!(recorded(&image), Some(expected), "{offset:x}={value}");
        }
        // Both statuses say so when it is the data that is bad.
        let mut image = disk(extended);
        image[0x11C..0x11E].fill(0x20);
        let first = sector([0, 0, 1, 2], 0x41).with_data_crc_error(true);
        assert_eq!(recorded(&image), Some(vec![first, second.clone()]));
    }
}

/// Statuses that say a mark was missing don't say what the drive would read.
#[test]
fn a_status_the_controller_cannot_reproduce_is_refused() {
    let mut machine = Einstein::new(vec![0; 8192]);
    for (offset, status) in [(0x11C, 0x01), (0x11C, 0x04), (0x11D, 0x01), (0x11D, 0x10)] {
        let mut image = disk(true);
        image[offset] = status;
        assert!(
            machine.insert_cpc_dsk(0, &image).is_err(),
            "{offset:x}={status:x}"
        );
    }
}

/// *4 Game Disc Arcade* has tracks with other IDs, and some with no sectors.
#[test]
fn tracks_can_differ_from_each_other() {
    let mut image = disk(true);
    let track = image[256..].to_vec();
    image.extend_from_slice(&track);
    image[0x30] = 2;
    image[0x35] = 5;
    let second = 256 + 1280;
    image[second + 0x10] = 1;
    for (record, id) in [(0, 11), (1, 10)] {
        image[second + 0x18 + 8 * record] = 1;
        image[second + 0x1A + 8 * record] = id;
    }
    let mut machine = Einstein::new(vec![0; 8192]);
    let ids = |machine: &Einstein, track| -> Vec<u8> {
        let disk = machine.disk(0).expect("mounted");
        let sectors = disk.recorded_track(track, 0).expect("track");
        sectors.iter().map(|sector| sector.id()[2]).collect()
    };
    machine.insert_cpc_dsk(0, &image).expect("mounts");
    assert_eq!(
        (ids(&machine, 0), ids(&machine, 1)),
        (vec![1, 0], vec![11, 10])
    );

    image[second + 0x15] = 0;
    machine.insert_cpc_dsk(0, &image).expect("mounts");
    assert_eq!((ids(&machine, 0), ids(&machine, 1)), (vec![1, 0], vec![]));
}

/// Keeping either copy would lose the other's data.
#[test]
fn a_track_that_is_there_twice_is_refused() {
    let mut image = disk(true);
    let track = image[256..].to_vec();
    image.extend_from_slice(&track);
    image[0x30] = 2;
    image[0x35] = 5;
    let mut machine = Einstein::new(vec![0; 8192]);
    assert!(machine.insert_cpc_dsk(0, &image).is_err());
    image[256 + 1280 + 0x10] = 1;
    assert!(machine.insert_cpc_dsk(0, &image).is_ok());
}

/// The built-in drive has one head, and the side line in port $23 does nothing
/// to it.
#[test]
fn a_one_sided_disk_reads_the_same_with_either_side_selected() {
    let mut odd_id = disk(true);
    odd_id[0x11A] = 200;
    for (image, number, first_byte) in [(disk(true), 1, 0x41), (odd_id, 200, 0x41)] {
        for side in [0x00, 0x10] {
            let mut rom = vec![0; 0x2000];
            // Select, set the sector register, send Read Sector, then wait for
            // the first byte: DRQ is status bit 1.
            let program = [
                0x3E,
                0x01 | side,
                0xD3,
                0x23,
                0x3E,
                number,
                0xD3,
                0x1A,
                0x3E,
                0x88,
                0xD3,
                0x18,
                0xDB,
                0x18,
                0xE6,
                0x02,
                0x28,
                0xFA,
                0xDB,
                0x1B,
                0x32,
                0x00,
                0x90,
                0x76,
            ];
            rom[..program.len()].copy_from_slice(&program);
            let mut machine = Einstein::new(rom);
            machine.insert_cpc_dsk(0, &image).expect("mounts");
            for _ in 0..5 {
                machine.run_frame();
            }
            assert_eq!(machine.peek(0x9000), first_byte, "{number}, side {side:x}");
        }
    }
}

#[test]
fn physical_track_headers_can_differ_from_container_order() {
    for extended in [false, true] {
        let mut image = disk(extended);
        let second = image[256..].to_vec();
        image.extend_from_slice(&second);
        image[0x30] = 2;
        image[0x35] = 5;
        for (slot, physical) in [(0, 1u8), (1, 0u8)] {
            let base = 256 + slot * 1280;
            image[base + 0x10] = physical;
            for record in 0..2usize {
                image[base + 0x18 + record * 8] = physical;
            }
            image[base + 256..base + 1280].fill(0xB0 + physical);
        }
        let mut machine = Einstein::new(vec![0; 8192]);
        machine.insert_cpc_dsk(0, &image).expect("reordered tracks");
        let mounted = machine.disk(0).expect("mounted").data();
        assert_eq!(&mounted[..1024], &[0xB0; 1024]);
        assert_eq!(&mounted[1024..], &[0xB1; 1024]);
        // Preserve the existing compatibility convention for a zeroed TIB.
        image[256..512].fill(0);
        machine
            .insert_cpc_dsk(0, &image)
            .expect("zeroed track header");
        let mounted = machine.disk(0).expect("mounted").data();
        assert_eq!(&mounted[..1024], &[0xB0; 1024]);
        assert_eq!(&mounted[1024..], &[0; 1024]);
    }
}

/// One sector's ID field, `ST1`, `ST2` and size.
type Recorded = ([u8; 4], u8, u8, usize);

/// An extended image with these sectors on each track, sides interleaved. Each
/// sector holds its own fill byte.
fn image_of(sides: u8, tracks: &[Vec<Recorded>]) -> Vec<u8> {
    let mut image = vec![0; 0x100];
    image[..34].copy_from_slice(b"EXTENDED CPC DSK File\r\nDisk-Info\r\n");
    image[0x30] = tracks.len() as u8 / sides;
    image[0x31] = sides;
    let mut fill = 0u8;
    for (place, sectors) in tracks.iter().enumerate() {
        if sectors.is_empty() {
            continue;
        }
        let mut track = vec![0; 0x100];
        track[..12].copy_from_slice(b"Track-Info\r\n");
        track[0x10] = place as u8 / sides;
        track[0x11] = place as u8 % sides;
        track[0x15] = sectors.len() as u8;
        for (index, &(id, st1, st2, size)) in sectors.iter().enumerate() {
            let entry = &mut track[0x18 + index * 8..][..8];
            entry[..4].copy_from_slice(&id);
            entry[4..6].copy_from_slice(&[st1, st2]);
            entry[6..].copy_from_slice(&(size as u16).to_le_bytes());
            fill += 1;
            track.extend(vec![fill; size]);
        }
        track.resize(track.len().next_multiple_of(256), 0);
        image[0x34 + place] = (track.len() / 256) as u8;
        image.extend(track);
    }
    image
}

/// Every sector on every track, in the order the image has them.
fn all_sectors(dsk: &[u8]) -> Vec<Vec<(Recorded, Vec<u8>)>> {
    let image = format198x_amstrad_cpc_dsk::parse_container(dsk).expect("a DSK");
    let tracks = image.tracks.into_iter().map(|track| track.sectors);
    tracks
        .map(|sectors| {
            let sectors = sectors.into_iter();
            sectors
                .map(|s| (([s.c, s.h, s.id, s.n], s.st1, s.st2, s.data.len()), s.data))
                .collect()
        })
        .collect()
}

#[test]
fn an_export_keeps_everything_recorded_on_the_disk() {
    let tracks = [
        // IDs out of order, twice over, and for another track and side
        vec![
            ([0, 0, 9, 2], 0, 0, 512),
            ([0, 0, 1, 2], 0, 0, 512),
            ([0, 0, 1, 2], 0, 0, 512),
            ([77, 1, 255, 2], 0, 0, 512),
        ],
        // Every size on one track
        vec![
            ([0, 1, 1, 0], 0, 0, 128),
            ([0, 1, 2, 1], 0, 0, 256),
            ([0, 1, 3, 2], 0, 0, 512),
            ([0, 1, 4, 3], 0, 0, 1024),
        ],
        // Not formatted
        vec![],
        // A deleted-data mark, a bad ID, bad data, and bad deleted data
        vec![
            ([1, 1, 1, 1], 0, 0x40, 256),
            ([1, 1, 2, 1], 0x20, 0, 256),
            ([1, 1, 3, 1], 0x20, 0x20, 256),
            ([1, 1, 4, 1], 0x20, 0x60, 256),
        ],
    ];
    let source = image_of(2, &tracks);
    for drive in 0..4 {
        let mut machine = Einstein::new(vec![0; 8192]);
        machine.insert_cpc_dsk(drive, &source).expect("mounts");
        let export = machine.export_cpc_dsk(drive).expect("exports");
        assert!(
            all_sectors(&export) == all_sectors(&source),
            "drive {drive}"
        );
    }
}

/// An ordinary disk has both sides, every track and its own first ID.
#[test]
fn an_ordinary_disk_exports_every_sector() {
    let tracks: Vec<_> = (0..6)
        .map(|place| {
            let sector = |id| ([place / 2, place % 2, id, 2], 0, 0, 512);
            (0xC1..=0xC5).map(sector).collect()
        })
        .collect();
    let source = image_of(2, &tracks);
    let mut machine = Einstein::new(vec![0; 8192]);
    machine.insert_cpc_dsk(0, &source).expect("mounts");
    assert_eq!(machine.disk(0).expect("a disk").data().len(), 30 * 512);
    let export = machine.export_cpc_dsk(0).expect("exports");
    assert!(all_sectors(&export) == all_sectors(&source));
}
