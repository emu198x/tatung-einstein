//! The published dumps of the Einstein firmware, by chip, size and SHA-1.
//!
//! The names and checksums are those of MAME's ROM set `einstein`.
//! `emu198x-shell` finds a chip by them whatever its file is called, on its own
//! or in a set's zip.

use emu198x_shell::{DumpPart, KnownFirmware};

use crate::profiles::{Model, ROM_FIRMWARE_ID};

/// MOS 1.21, then 1.2.
const KNOWN: &[KnownFirmware] = &[
    KnownFirmware::new(
        ROM_FIRMWARE_ID,
        &[DumpPart::whole(
            "mos121.i023",
            0x2000,
            "f75aaaa777d0fd92225acba291f6bf428b341d3e",
        )],
    ),
    KnownFirmware::new(
        ROM_FIRMWARE_ID,
        &[DumpPart::whole(
            "mos12.i023",
            0x2000,
            "a02125d8ebcda48aa784adbb42a8b2d7ef3a4b77",
        )],
    ),
];

pub(crate) const fn known_firmware(model: Model) -> &'static [KnownFirmware] {
    match model {
        Model::Einstein => KNOWN,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_dump_is_for_an_image_its_model_takes() {
        for model in [Model::Einstein] {
            let sources = model.firmware_sources();
            for entry in known_firmware(model) {
                assert!(
                    sources.iter().any(|source| source.id == entry.id),
                    "{model:?}: {}",
                    entry.id
                );
                assert_eq!(entry.image_size(), 0x2000, "{model:?}: {}", entry.id);
                for part in entry.parts {
                    assert!(part.offset + part.length <= part.size, "{}", part.chip);
                    assert_eq!(part.sha1.len(), 40, "{}", part.chip);
                }
            }
        }
    }
}
