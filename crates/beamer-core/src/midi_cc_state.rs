//! The current values of MIDI controllers.
//!
//! [`MidiCcState`] keeps the last value of each controller the plugin named in
//! its [`MidiCcConfig`]. The format wrappers create it and update it from the
//! MIDI input of each block. Plugins read it via
//! [`ProcessContext::midi_cc()`](crate::ProcessContext::midi_cc).

use std::sync::atomic::{AtomicU64, Ordering};

use crate::midi::{MidiEvent, MidiEventKind};
use crate::midi_cc_config::{controller, MidiCcConfig, MAX_CC_CONTROLLER};

// =============================================================================
// MidiCcState
// =============================================================================

/// The last value of each controller a plugin asked for in its
/// [`MidiCcConfig`], whatever channel it came in on.
///
/// Plugin authors read the values via
/// [`ProcessContext::midi_cc()`](crate::ProcessContext::midi_cc):
///
/// ```ignore
/// fn process(&mut self, buffer: &mut Buffer, aux: &mut AuxiliaryBuffers, context: &ProcessContext) {
///     if let Some(cc) = context.midi_cc() {
///         let pitch_bend = cc.pitch_bend();  // -1.0 to 1.0
///         let mod_wheel = cc.mod_wheel();    // 0.0 to 1.0
///         let volume = cc.cc(7);             // 0.0 to 1.0
///     }
/// }
/// ```
pub struct MidiCcState {
    /// Enabled controller flags (copied from the config).
    enabled: [bool; MAX_CC_CONTROLLER],
    /// Current values (normalized 0.0-1.0, stored as f64 bits).
    values: [AtomicU64; MAX_CC_CONTROLLER],
}

impl MidiCcState {
    /// Create the state for a configuration. The format wrappers call this.
    pub fn from_config(config: &MidiCcConfig) -> Self {
        // The pitch bend starts in the middle, the others at 0.
        let values = std::array::from_fn(|i| {
            let default: f64 = if i == controller::PITCH_BEND as usize { 0.5 } else { 0.0 };
            AtomicU64::new(default.to_bits())
        });

        Self { enabled: *config.enabled_flags(), values }
    }

    /// Take the values from the MIDI input of a block, in its order. The
    /// format wrappers call this.
    pub fn update(&self, events: &[MidiEvent]) {
        for event in events {
            match &event.event {
                MidiEventKind::ControlChange(cc) => self.set(cc.controller, cc.value),
                // From -1.0 to 1.0 to a normalized value.
                MidiEventKind::PitchBend(bend) => self.set(controller::PITCH_BEND, (bend.value + 1.0) / 2.0),
                MidiEventKind::ChannelPressure(pressure) => self.set(controller::AFTERTOUCH, pressure.pressure),
                _ => {}
            }
        }
    }

    // =========================================================================
    // Value Access (for plugins via ProcessContext)
    // =========================================================================

    /// Get the current pitch bend value (-1.0 to 1.0).
    ///
    /// Returns 0.0 if pitch bend is not enabled.
    #[inline]
    pub fn pitch_bend(&self) -> f32 {
        if self.enabled[controller::PITCH_BEND as usize] {
            let normalized = self.get_normalized_internal(controller::PITCH_BEND);
            (normalized * 2.0 - 1.0) as f32
        } else {
            0.0
        }
    }

    /// Get the current aftertouch value (0.0 to 1.0).
    ///
    /// Returns 0.0 if aftertouch is not enabled.
    #[inline]
    pub fn aftertouch(&self) -> f32 {
        if self.enabled[controller::AFTERTOUCH as usize] {
            self.get_normalized_internal(controller::AFTERTOUCH) as f32
        } else {
            0.0
        }
    }

    /// Get the current mod wheel value (CC 1, 0.0 to 1.0).
    ///
    /// Returns 0.0 if mod wheel is not enabled.
    #[inline]
    pub fn mod_wheel(&self) -> f32 {
        self.cc(1)
    }

    /// Get the current value of a MIDI CC (0.0 to 1.0).
    ///
    /// Returns 0.0 if the CC is not enabled.
    #[inline]
    pub fn cc(&self, cc: u8) -> f32 {
        if (cc as usize) < MAX_CC_CONTROLLER && self.enabled[cc as usize] {
            self.get_normalized_internal(cc) as f32
        } else {
            0.0
        }
    }

    // =========================================================================
    // Query Methods
    // =========================================================================

    /// Check if a controller is enabled.
    #[inline]
    pub fn has_controller(&self, controller: u8) -> bool {
        if (controller as usize) < MAX_CC_CONTROLLER {
            self.enabled[controller as usize]
        } else {
            false
        }
    }

    /// Check if pitch bend is enabled.
    #[inline]
    pub fn has_pitch_bend(&self) -> bool {
        self.enabled[controller::PITCH_BEND as usize]
    }

    /// Check if aftertouch is enabled.
    #[inline]
    pub fn has_aftertouch(&self) -> bool {
        self.enabled[controller::AFTERTOUCH as usize]
    }

    // =========================================================================
    // Internal Methods
    // =========================================================================

    #[inline]
    fn get_normalized_internal(&self, controller: u8) -> f64 {
        let idx = controller as usize;
        if idx < MAX_CC_CONTROLLER {
            f64::from_bits(self.values[idx].load(Ordering::Relaxed))
        } else {
            0.0
        }
    }

    fn set(&self, controller: u8, value: f64) {
        if let Some(stored) = self.values.get(controller as usize) {
            stored.store(value.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
        }
    }
}

impl core::fmt::Debug for MidiCcState {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let enabled: Vec<u8> = self
            .enabled
            .iter()
            .enumerate()
            .filter_map(|(i, &e)| if e { Some(i as u8) } else { None })
            .collect();
        f.debug_struct("MidiCcState")
            .field("enabled_controllers", &enabled)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_from_config() {
        let config = MidiCcConfig::new()
            .with_pitch_bend()
            .with_mod_wheel()
            .with_ccs(&[7, 64]);

        let state = MidiCcState::from_config(&config);

        assert!(state.has_pitch_bend());
        assert!(state.has_controller(1)); // mod wheel
        assert!(state.has_controller(7)); // volume
        assert!(state.has_controller(64)); // sustain
        assert!(!state.has_aftertouch());
    }

    #[test]
    fn test_pitch_bend_default() {
        let config = MidiCcConfig::new().with_pitch_bend();
        let state = MidiCcState::from_config(&config);

        // Pitch bend default: 0.5 normalized (center), which maps to 0.0 bipolar
        assert!((state.pitch_bend() - 0.0).abs() < 0.01);
    }

    #[test]
    fn test_update_takes_the_last_value_from_any_channel() {
        let state = MidiCcState::from_config(&MidiCcConfig::new().with_pitch_bend().with_aftertouch().with_mod_wheel());

        state.update(&[
            MidiEvent::control_change(0, 0, 1, 0.25),
            MidiEvent::pitch_bend(0, 3, 1.0),
            MidiEvent::channel_pressure(4, 9, 0.5),
            MidiEvent::control_change(8, 9, 1, 0.75),
        ]);
        assert_eq!(state.mod_wheel(), 0.75);
        assert_eq!(state.pitch_bend(), 1.0);
        assert_eq!(state.aftertouch(), 0.5);

        state.update(&[MidiEvent::pitch_bend(0, 0, -1.0)]);
        assert_eq!(state.pitch_bend(), -1.0);
    }

    #[test]
    fn test_a_controller_the_plugin_did_not_name_reads_as_0() {
        let state = MidiCcState::from_config(&MidiCcConfig::new().with_mod_wheel());
        let events = [1, 7].map(|number| MidiEvent::control_change(0, 0, number, 1.0));
        state.update(&events);
        assert_eq!((state.cc(1), state.cc(7)), (1.0, 0.0));
    }
}
