//! Postcard-encoded snapshot envelope for the Einstein runtime.
//!
//! Serialises the **live machine** (Z80, TMS9918 VDP, AY-3-8910 PSG, WD1770 FDC
//! with any inserted disks, RAM and ROM) so a restore resumes exactly, rather
//! than the old bootstrap envelope that cold-booted from the ROM. Mirrors the
//! SG-1000 / Game Boy shape: a borrowing envelope for encode (no clone), an
//! owning envelope for decode.

use emu198x_machine_tatung_einstein::{
    Einstein, EinsteinBeforeCtc, EinsteinBeforeHeads, EinsteinBeforePorts,
};
use emu198x_shell::{MachineCore, MachineError, MachineTime};
use serde::{Deserialize, Serialize};

use crate::runtime::EinsteinRuntime;

/// Bumped to 11 when the machine gained its 8251 and PIO. Version 10 still
/// loads: see [`EinsteinBeforePorts`].
///
/// Bumped to 10 when each drive gained its own head position. Version 9 still
/// loads: see [`EinsteinBeforeHeads`].
///
/// Bumped to 9 when a disk could hold each track's own sectors, which version
/// 8's reader would take for an empty disk. Version 8 still loads.
///
/// Bumped to 8 when the machine gained a Z80 CTC, timed ADC conversions, and
/// the ADC and fire-button interrupts. Version 7 still loads: see
/// [`EinsteinBeforeCtc`].
///
/// Bumped to 7 when the WD1770 began pacing its data bytes: it carries the
/// byte time and the countdown to the next byte.
///
/// Bumped to 6 when the TMS9918 began holding a CPU access until its VRAM
/// access window. The live chip now carries that pending access, so an older
/// payload decodes the fields after it at the wrong offsets.
///
/// Bumped to 5 when the fictional NTSC configuration and its serialised region
/// field were removed. The TC-01 is a PAL-only machine; accepting a version-4
/// payload would decode the following fields at the wrong offsets.
const SNAPSHOT_VERSION: u16 = 11;

/// The last version whose machine had no 8251 or PIO.
const VERSION_BEFORE_PORTS: u16 = 10;

/// The last version whose drives shared one head position.
const VERSION_BEFORE_HEADS: u16 = 9;

/// The last version whose disks were all plain grids. Nothing else differs.
const VERSION_BEFORE_RECORDED_TRACKS: u16 = 8;

/// The last version whose machine had no CTC.
const VERSION_BEFORE_CTC: u16 = 7;

/// Borrowing envelope used during encode — avoids cloning the live machine.
#[derive(Serialize)]
struct EinsteinRuntimeSnapshotRef<'a> {
    version: u16,
    time: u64,
    model_id: &'a str,
    machine: Option<&'a Einstein>,
}

/// Owning envelope used during decode.
#[derive(Deserialize)]
struct EinsteinRuntimeSnapshot<M> {
    version: u16,
    time: u64,
    model_id: String,
    machine: Option<M>,
}

pub(crate) fn encode(runtime: &EinsteinRuntime) -> Result<Vec<u8>, MachineError> {
    let snapshot = EinsteinRuntimeSnapshotRef {
        version: SNAPSHOT_VERSION,
        time: runtime.time().get(),
        model_id: runtime.model().model_id(),
        machine: runtime.machine(),
    };
    postcard::to_allocvec(&snapshot).map_err(|reason| MachineError::InvalidSnapshot {
        reason: format!("encode failed: {reason}"),
    })
}

pub(crate) fn decode(runtime: &mut EinsteinRuntime, bytes: &[u8]) -> Result<(), MachineError> {
    let (version, _) = postcard::take_from_bytes::<u16>(bytes).map_err(|reason| {
        MachineError::InvalidSnapshot {
            reason: format!("decode failed: {reason}"),
        }
    })?;
    let snapshot = match version {
        SNAPSHOT_VERSION => decode_as(bytes)?,
        VERSION_BEFORE_PORTS => decode_old::<EinsteinBeforePorts>(bytes)?,
        VERSION_BEFORE_RECORDED_TRACKS | VERSION_BEFORE_HEADS => {
            decode_old::<EinsteinBeforeHeads>(bytes)?
        }
        VERSION_BEFORE_CTC => decode_old::<EinsteinBeforeCtc>(bytes)?,
        _ => {
            return Err(MachineError::InvalidSnapshot {
                reason: format!(
                    "unsupported snapshot version {version}; \
                     expected {VERSION_BEFORE_CTC} to {SNAPSHOT_VERSION}"
                ),
            });
        }
    };
    debug_assert_eq!(snapshot.version, version);
    if snapshot.model_id != runtime.model().model_id() {
        return Err(MachineError::InvalidSnapshot {
            reason: format!(
                "snapshot model {} does not match runtime model {}",
                snapshot.model_id,
                runtime.model().model_id()
            ),
        });
    }
    runtime.set_time(MachineTime::new(snapshot.time));
    let mut machine = snapshot.machine;
    if let Some(machine) = &mut machine {
        machine.cpu_mut().rehydrate_walker_sequence();
        machine.finish_restore();
    }
    runtime.set_machine(machine);
    Ok(())
}

fn decode_as<M: for<'de> Deserialize<'de>>(
    bytes: &[u8],
) -> Result<EinsteinRuntimeSnapshot<M>, MachineError> {
    postcard::from_bytes(bytes).map_err(|reason| MachineError::InvalidSnapshot {
        reason: format!("decode failed: {reason}"),
    })
}

/// Decode a save whose machine is laid out as `M`, and bring it up to date.
fn decode_old<M: for<'de> Deserialize<'de> + Into<Einstein>>(
    bytes: &[u8],
) -> Result<EinsteinRuntimeSnapshot<Einstein>, MachineError> {
    let old = decode_as::<M>(bytes)?;
    Ok(EinsteinRuntimeSnapshot {
        version: old.version,
        time: old.time,
        model_id: old.model_id,
        machine: old.machine.map(Into::into),
    })
}

#[cfg(test)]
mod tests {
    use super::{SNAPSHOT_VERSION, decode};
    use crate::profiles::Model;
    use crate::runtime::EinsteinRuntime;
    use emu198x_shell::MachineError;

    #[test]
    fn decode_rejects_future_version_before_payload_decode() {
        let mut runtime = EinsteinRuntime::blank(Model::Einstein);
        let future_version = SNAPSHOT_VERSION + 1;
        let bytes = postcard::to_allocvec(&future_version).expect("future version should encode");

        let err = decode(&mut runtime, &bytes).expect_err("future version should reject");
        match err {
            MachineError::InvalidSnapshot { reason } => {
                assert!(
                    reason.contains(&format!("unsupported snapshot version {future_version}")),
                    "unexpected reason: {reason}"
                );
            }
            other => panic!("expected InvalidSnapshot, got {other:?}"),
        }
    }

    /// Version 2 cannot preserve the accepted Z80 interrupt sequence identity.
    #[test]
    fn decode_rejects_version_2_before_payload_decode() {
        let mut runtime = EinsteinRuntime::blank(Model::Einstein);
        let bytes = postcard::to_allocvec(&2_u16).expect("legacy version should encode");

        let err = decode(&mut runtime, &bytes).expect_err("version 2 should reject");
        match err {
            MachineError::InvalidSnapshot { reason } => {
                assert!(
                    reason.contains("unsupported snapshot version 2"),
                    "unexpected reason: {reason}"
                );
            }
            other => panic!("expected InvalidSnapshot, got {other:?}"),
        }
    }

    /// Version 4 serialised the removed `EinsteinRegion` field.
    #[test]
    fn decode_rejects_version_4_before_payload_decode() {
        let mut runtime = EinsteinRuntime::blank(Model::Einstein);
        let bytes = postcard::to_allocvec(&4_u16).expect("legacy version should encode");

        let err = decode(&mut runtime, &bytes).expect_err("version 4 should reject");
        match err {
            MachineError::InvalidSnapshot { reason } => {
                assert!(
                    reason.contains("unsupported snapshot version 4"),
                    "unexpected reason: {reason}"
                );
            }
            other => panic!("expected InvalidSnapshot, got {other:?}"),
        }
    }
}
