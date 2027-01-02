//! Tatung Einstein family profile catalogue.

use emu198x_shell::{
    CapabilitySet, ClockDesc, ClockRate, Family, FirmwareRequirement, MachineId, MachineProfile,
    MediaKind, MediaSlot, ProfileId, Region, WritebackPolicy, known_capability,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Model {
    Einstein,
}

impl Model {
    pub const VARIANT_IDS: [&'static str; 1] = ["tatung-einstein"];

    #[must_use]
    pub fn from_variant_id(id: &str) -> Option<Self> {
        (id == Self::Einstein.profile_id()).then_some(Self::Einstein)
    }

    #[must_use]
    pub fn firmware_sources(self) -> Vec<emu198x_shell::FirmwareSource> {
        vec![
            emu198x_shell::FirmwareSource::required(ROM_FIRMWARE_ID, &["mos.rom"])
                .with_env_var("EMU198X_EINSTEIN_MOS"),
        ]
    }

    /// Existing host frame budget; chip timing is unchanged.
    #[must_use]
    pub const fn frame_ticks(self) -> u64 {
        79_746
    }

    #[must_use]
    pub const fn model_id(self) -> &'static str {
        "tatung-einstein"
    }
    #[must_use]
    pub const fn profile_id(self) -> &'static str {
        self.model_id()
    }
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        "Tatung Einstein"
    }
    #[must_use]
    pub const fn region(self) -> Region {
        Region::Pal
    }
}

pub const ROM_FIRMWARE_ID: &str = "tatung-einstein-mos";

/// The slot and name of each drive, in the order port `$23` selects them.
///
/// The TC01 came with drive 0. A second 3-inch drive fitted beside it, and the
/// external disc connector took two more with their own power supply (Tatung,
/// *Einstein Hardware Manual*, §3.2.6 and appendix B). XtalDOS calls them 0 to
/// 3. The case has the first two as `0/A` and `1/B`.
pub(crate) const DISK_SLOTS: [(&str, &str); 4] = [
    ("floppy-0", "Floppy Drive 0"),
    ("floppy-1", "Floppy Drive 1"),
    ("floppy-2", "External Floppy Drive 2"),
    ("floppy-3", "External Floppy Drive 3"),
];

#[must_use]
pub fn profiles() -> Vec<MachineProfile> {
    vec![profile_for(Model::Einstein)]
}

#[must_use]
pub fn profile_for(model: Model) -> MachineProfile {
    MachineProfile {
        machine_id: MachineId::from("tatung-einstein"),
        profile_id: ProfileId::from(model.profile_id()),
        display_name: model.display_name().into(),
        family: Family::Other,
        region: model.region(),
        release_year: 1984,
        summary: "Tatung Einstein TC-01 — Z80A + TMS9929A + AY-3-8910 + Intel 8251 + WD1770, 64 KB RAM, 8 KB MOS ROM.".into(),
        clock: ClockDesc::new("z80-tstate", ClockRate::from_hz(4_000_000)),
        firmware: vec![FirmwareRequirement::new(
            ROM_FIRMWARE_ID,
            "Einstein MOS ROM (8 KB)",
            false,
        )],
        media_slots: DISK_SLOTS
            .map(|(id, name)| {
                MediaSlot::new(
                    id,
                    name,
                    MediaKind::Disk,
                    false,
                    WritebackPolicy::InMemoryOnly,
                )
            })
            .into(),
        capabilities: CapabilitySet::with_all([
            known_capability(emu198x_shell::capability::ids::AUDIO_OUTPUT),
            known_capability("keyboard-input"),
            known_capability("ay-audio"),
            known_capability("scripted-input"),
            known_capability(emu198x_shell::capability::ids::MEDIA_EXPORT),
        ]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_declares_rom_firmware_and_four_drives() {
        let p = profile_for(Model::Einstein);
        assert_eq!(p.firmware.len(), 1);
        let slots: Vec<&str> = p.media_slots.iter().map(|slot| slot.id.as_ref()).collect();
        assert_eq!(slots, ["floppy-0", "floppy-1", "floppy-2", "floppy-3"]);
        for slot in &p.media_slots {
            assert_eq!(slot.kind, MediaKind::Disk);
            assert!(!slot.required, "an empty drive is a working machine");
        }
    }
}
