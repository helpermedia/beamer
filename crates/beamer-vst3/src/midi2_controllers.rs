//! MIDI 2.0 controllers in the layout of the VST3 SDK.
//!
//! The `vst3` crate (0.3) gives the SDK's `Midi2Controller` a byte per field,
//! so 4 bytes. The SDK packs the fields into 2, which makes an assignment 12
//! bytes and not 16. The types here have the SDK's layout.

use beamer_core::{Midi2Assignment, Midi2Controller};
use vst3::Steinberg::Vst::Midi2Controller as BoundMidi2Controller;

/// The bit of the first byte that marks a registered controller.
const REGISTERED: u8 = 0x80;

/// The SDK's `Midi2Controller`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PackedController {
    /// The bank, with [`REGISTERED`].
    bank: u8,
    index: u8,
}

/// The SDK's `Midi2ControllerParamIDAssignment`, an entry of the list that a
/// host has a plugin fill.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PackedAssignment {
    parameter_id: u32,
    bus_index: i32,
    channel: u8,
    controller: PackedController,
}

// The sizes in the SDK. With another one the list would not fit in the host's
// memory.
const _: () = assert!(size_of::<PackedController>() == 2 && size_of::<PackedAssignment>() == 12);

impl From<&Midi2Assignment> for PackedAssignment {
    fn from(assigned: &Midi2Assignment) -> Self {
        let Midi2Controller { bank, registered, index } = assigned.controller;
        Self {
            parameter_id: assigned.assignment.parameter_id,
            bus_index: assigned.assignment.bus_index,
            channel: assigned.assignment.channel,
            controller: PackedController {
                bank: (bank & 0x7F) | if registered { REGISTERED } else { 0 },
                index: index & 0x7F,
            },
        }
    }
}

/// The controller a host passes to a call.
///
/// A struct this small comes in one register, its first byte lowest, so the
/// SDK's 2 bytes are the first two fields of the crate's type. The host does
/// not set the other two.
pub(crate) fn from_host(controller: BoundMidi2Controller) -> Midi2Controller {
    let (bank, index) = (controller.bank, controller.registered);
    Midi2Controller::new(bank & 0x7F, bank & REGISTERED != 0, index & 0x7F)
}
