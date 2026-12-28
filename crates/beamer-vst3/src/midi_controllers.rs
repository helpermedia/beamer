//! The hidden parameters that carry MIDI controllers into a VST3 plugin.
//!
//! VST3 has no event for an incoming controller, pitch bend or channel
//! pressure. A host asks the plugin through `IMidiMapping` for a parameter per
//! channel and controller and sends the values as changes of that parameter.
//! The wrapper offers one for each of them when the plugin has MIDI input and
//! turns the changes back into MIDI events.

use std::sync::atomic::{AtomicU64, Ordering};

use beamer_core::midi_cc_config::{controller, MAX_CC_CONTROLLER};
use beamer_core::MidiEvent;

/// The id of the first parameter: channel 1, controller 0. High, so that few
/// ids of a plugin's own parameters can land in the range.
const FIRST_ID: u32 = 0x1000_0000;

/// The channels of a MIDI port.
const CHANNELS: usize = 16;

/// The number of hidden parameters: the 128 controllers, the channel pressure
/// and the pitch bend of each channel.
pub(crate) const PARAMETER_COUNT: usize = CHANNELS * MAX_CC_CONTROLLER;

/// One controller on one channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MidiController {
    /// From 0.
    channel: u8,
    /// 0 to 127, or the VST3 number of the channel pressure or the pitch bend
    /// (see [`controller`]).
    number: u8,
}

impl MidiController {
    /// The controller a host asks for, `None` when there is no such one.
    pub(crate) fn from_host(channel: i16, number: i16) -> Option<Self> {
        let channel = u8::try_from(channel).ok().filter(|&channel| usize::from(channel) < CHANNELS)?;
        let number = u8::try_from(number).ok().filter(|&number| usize::from(number) < MAX_CC_CONTROLLER)?;
        Some(Self { channel, number })
    }

    /// The controller at a position in the list of hidden parameters.
    pub(crate) fn from_index(index: usize) -> Option<Self> {
        (index < PARAMETER_COUNT).then_some(Self {
            channel: (index / MAX_CC_CONTROLLER) as u8,
            number: (index % MAX_CC_CONTROLLER) as u8,
        })
    }

    /// The controller a parameter carries, `None` for any other parameter.
    pub(crate) fn from_parameter_id(id: u32) -> Option<Self> {
        Self::from_index(id.checked_sub(FIRST_ID)? as usize)
    }

    /// The channel, from 0.
    pub(crate) fn channel(self) -> u8 {
        self.channel
    }

    /// The VST3 number of the controller.
    pub(crate) fn number(self) -> u8 {
        self.number
    }

    fn index(self) -> usize {
        usize::from(self.channel) * MAX_CC_CONTROLLER + usize::from(self.number)
    }

    /// The id of the parameter that carries this controller.
    pub(crate) fn parameter_id(self) -> u32 {
        FIRST_ID + self.index() as u32
    }

    /// The name of the parameter, for a host that shows it all the same.
    pub(crate) fn name(self) -> String {
        let channel = self.channel + 1;
        match self.number {
            controller::PITCH_BEND => format!("MIDI Ch {channel} Pitch Bend"),
            controller::AFTERTOUCH => format!("MIDI Ch {channel} Pressure"),
            number => format!("MIDI Ch {channel} CC {number}"),
        }
    }

    /// The value before the first message: the middle for the pitch bend.
    pub(crate) fn default_value(self) -> f64 {
        if self.number == controller::PITCH_BEND {
            0.5
        } else {
            0.0
        }
    }

    /// The value a host shows for `value` (0.0 to 1.0): 0 to 127 as in
    /// MIDI 1.0, for the pitch bend -8192 to 8191 with 0 in the middle.
    pub(crate) fn plain_value(self, value: f64) -> f64 {
        if self.number == controller::PITCH_BEND {
            let bend = value * 2.0 - 1.0;
            bend * if bend < 0.0 { 8192.0 } else { 8191.0 }
        } else {
            value * 127.0
        }
    }

    /// The value from 0.0 to 1.0 for one that a host shows.
    pub(crate) fn normalized_value(self, plain: f64) -> f64 {
        let value = if self.number == controller::PITCH_BEND {
            (plain / if plain < 0.0 { 8192.0 } else { 8191.0 } + 1.0) / 2.0
        } else {
            plain / 127.0
        };
        value.clamp(0.0, 1.0)
    }

    /// The text a host shows for `value`: its plain value, rounded.
    pub(crate) fn text(self, value: f64) -> String {
        // A whole number has no "-0".
        format!("{}", self.plain_value(value).round() as i32)
    }

    /// The value from 0.0 to 1.0 for a plain value in a text, `None` when it
    /// is no number.
    pub(crate) fn value_from_text(self, text: &str) -> Option<f64> {
        let plain = text.trim().parse::<f64>().ok().filter(|plain| plain.is_finite())?;
        Some(self.normalized_value(plain))
    }

    /// The MIDI event for a change of the parameter to `value` (0.0 to 1.0).
    pub(crate) fn event(self, sample_offset: u32, value: f64) -> MidiEvent<'static> {
        match self.number {
            controller::PITCH_BEND => MidiEvent::pitch_bend(sample_offset, self.channel, value * 2.0 - 1.0),
            controller::AFTERTOUCH => MidiEvent::channel_pressure(sample_offset, self.channel, value),
            number => MidiEvent::control_change(sample_offset, self.channel, number, value),
        }
    }
}

/// The values of the hidden parameters as the host last set them, for a host
/// that reads them back. The plugin gets its controllers as MIDI events.
pub(crate) struct MidiControllerParameters {
    /// Normalized values as the bits of an `f64`.
    values: Box<[AtomicU64]>,
}

impl MidiControllerParameters {
    pub(crate) fn new() -> Self {
        let values = (0..PARAMETER_COUNT)
            .filter_map(MidiController::from_index)
            .map(|controller| AtomicU64::new(controller.default_value().to_bits()))
            .collect();
        Self { values }
    }

    pub(crate) fn value(&self, controller: MidiController) -> f64 {
        f64::from_bits(self.values[controller.index()].load(Ordering::Relaxed))
    }

    pub(crate) fn set_value(&self, controller: MidiController, value: f64) {
        self.values[controller.index()].store(value.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use beamer_core::MidiEventKind;

    #[test]
    fn test_every_channel_and_controller_has_a_parameter_of_its_own() {
        let mut ids = std::collections::HashSet::new();
        for channel in 0..16 {
            for number in 0..130 {
                let controller = MidiController::from_host(channel, number).expect("a controller");
                let id = controller.parameter_id();
                assert!(ids.insert(id), "channel {channel}, controller {number}");
                assert_eq!(MidiController::from_parameter_id(id), Some(controller));
                assert_eq!(MidiController::from_index(controller.index()), Some(controller));
            }
        }
        assert_eq!(ids.len(), PARAMETER_COUNT);
    }

    #[test]
    fn test_what_is_no_controller_has_no_parameter() {
        for (channel, number) in [(-1, 1), (16, 1), (0, -1), (0, 130), (0, 257)] {
            assert_eq!(MidiController::from_host(channel, number), None, "channel {channel}, controller {number}");
        }
        assert_eq!(MidiController::from_parameter_id(FIRST_ID - 1), None);
        assert_eq!(MidiController::from_parameter_id(FIRST_ID + PARAMETER_COUNT as u32), None);
        assert_eq!(MidiController::from_index(PARAMETER_COUNT), None);
    }

    #[test]
    fn test_events_keep_the_channel() {
        let event = |number, value| MidiController::from_host(9, number).expect("a controller").event(7, value);
        let pedal = event(4, 0.25);
        assert_eq!(pedal.sample_offset, 7);
        assert!(matches!(pedal.event, MidiEventKind::ControlChange(cc) if (cc.channel, cc.controller, cc.value) == (9, 4, 0.25)));
        assert!(matches!(event(128, 0.5).event, MidiEventKind::ChannelPressure(cp) if (cp.channel, cp.pressure) == (9, 0.5)));
        assert!(matches!(event(129, 1.0).event, MidiEventKind::PitchBend(bend) if (bend.channel, bend.value) == (9, 1.0)));
    }

    #[test]
    fn test_plain_values_are_those_of_midi_1() {
        let pedal = MidiController::from_host(9, 4).expect("a controller");
        assert_eq!([0.0, 1.0].map(|value| pedal.plain_value(value)), [0.0, 127.0]);
        assert_eq!([-1.0, 127.0, 200.0].map(|plain| pedal.normalized_value(plain)), [0.0, 1.0, 1.0]);
        let bend = MidiController::from_host(9, 129).expect("a controller");
        assert_eq!([0.0, 0.5, 1.0].map(|value| bend.plain_value(value)), [-8192.0, 0.0, 8191.0]);
        assert_eq!([-8192.0, 0.0, 8191.0].map(|plain| bend.normalized_value(plain)), [0.0, 0.5, 1.0]);
    }

    #[test]
    fn test_a_text_gives_the_value_it_shows() {
        let bend = MidiController::from_host(9, 129).expect("a controller");
        for plain in -8192..=8191 {
            let text = plain.to_string();
            let value = bend.value_from_text(&text).expect("a number");
            assert_eq!(bend.text(value), text);
        }
        assert_eq!(bend.text(0.499_99), "0");
        for text in ["", "up", "nan", "inf"] {
            assert_eq!(bend.value_from_text(text), None, "{text}");
        }
    }

    #[test]
    fn test_values_per_channel() {
        let parameters = MidiControllerParameters::new();
        let on = |channel| MidiController::from_host(channel, 4).expect("a controller");
        parameters.set_value(on(9), 0.75);
        assert_eq!(parameters.value(on(9)), 0.75);
        assert_eq!(parameters.value(on(0)), 0.0);
        let bend = MidiController::from_host(3, 129).expect("a controller");
        assert_eq!(parameters.value(bend), 0.5);
    }
}
