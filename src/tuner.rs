use std::cmp::PartialEq;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use log::{debug, trace};
use simonor::{SharedMidiSender};
use crate::{ContinuumMidiBatch, FormattedTuningParams, TuningParams, TuningUpdateSignaller};

#[derive(Clone, Debug, PartialEq)]
pub enum OverrideInitRounding {
    No,
    Off,
    // Cannot do, at present. We only get initial rounding indicated as false.
    // Would probably need to request the current preset's details.
    // For now at least, that does not seem worth it.
    // OffUnlessDefaultOn,
    On
}

impl OverrideInitRounding {
    pub fn from_i32(number: i32) -> Self {
        match number {
            0 => OverrideInitRounding::No,
            1 => OverrideInitRounding::Off,
            _ => OverrideInitRounding::On
        }
    }
    
    pub fn from_u8(number: u8) -> Self {
        Self::from_i32(number as i32)
    }

    pub fn default() -> Self { OverrideInitRounding::On }

    pub fn descriptions() -> Vec<String> {
        vec![OverrideInitRounding::No.description(),
             OverrideInitRounding::Off.description(),
             OverrideInitRounding::On.description()]
    }

    pub fn description(&self) -> String {
        match self {
             OverrideInitRounding::No => "No".into(),
             OverrideInitRounding::Off => "Off".into(),
             OverrideInitRounding::On => "On".into(),
        }
   }
}

/// A facility for tuning a Continuum from PitchGrid parameters.
pub struct Tuner {
    is_already_updating: AtomicBool,
    is_another_update_pending: AtomicBool,
    override_init_rounding: AtomicU8,
    override_rounding_rate: AtomicBool,
    print_csv: AtomicBool,
    rounding_rate: AtomicU8,
    root_freq_override_note_no: AtomicUsize,
    keys: Mutex<Vec<Key>>,
    midi_batch: Mutex<ContinuumMidiBatch>,
    midi_sender: SharedMidiSender,
    /// The seam to the protocol layer, told when a tuning send begins (see `send_tuning_update`).
    tuning_signaller: Mutex<Arc<dyn TuningUpdateSignaller>>,
    params: Arc<Mutex<TuningParams>>,
}

impl Tuner {
    pub fn new(tuning_signaller: Arc<dyn TuningUpdateSignaller>,
               midi_sender: SharedMidiSender) -> Self {
        Self {
            is_already_updating: AtomicBool::new(false),
            is_another_update_pending: AtomicBool::new(false),
            override_init_rounding: AtomicU8::new(OverrideInitRounding::default() as u8),
            override_rounding_rate: AtomicBool::new(false),
            print_csv: AtomicBool::new(false),
            // print_csv: AtomicBool::new(true),
            rounding_rate: AtomicU8::new(127),
            root_freq_override_note_no: AtomicUsize::new(0),
            keys: Mutex::new(vec![]),
            midi_batch: Mutex::new(ContinuumMidiBatch::new(false)),
            // To print each MIDI message to be sent when it is added to the batch,
            // by setting midi_batch.print_messages_on_adding,
            // comment out the line above and uncomment the line below.
            // midi_batch: Mutex::new(ContinuumMidiBatch::new(true)),
            midi_sender,
            tuning_signaller: Mutex::new(tuning_signaller),
            params: Arc::new(Mutex::new(TuningParams::default())),
        }
    }

    pub fn init(&self, pitch_table: u8) {
        PITCH_TABLE.store(pitch_table, Ordering::Relaxed);
    }

    /// Update tuning parameters from the OSC message.
    ///     Args:
    ///         mode: Mode index
    ///         root_freq: Root pitch in Hz
    ///         stretch: Equave as log2 frequency ratio (e.g. 1.0 for octave)
    ///         skew: Generator as log2 frequency ratio
    ///         mode_offset: Mode offset (float)
    ///         steps: Number of steps per period
    ///         mos_a: MOS parameter a
    ///         mos_b: MOS parameter b
    ///             MOS (a,b) is not the same as (L,s). Sometimes (a,b) = (L,s) and sometimes
    ///             (a,b) = (s,L) depending on the relative size of the vectors.
    ///             The scalatrix MOS class also has mos.nL and mos.nS properties
    ///             which will be used when displaying the MOS system (like 5L 2s).
    pub fn on_tuning_received(&self, params: TuningParams) {
        // debug!(
        //     "on_tuning_received: mode = {}; root_freq = {}; stretch = {}; \
        //     skew = {}; mode_offset = {}; steps = {}; mos_a = {}; mos_b = {}",
        //     params.mode(), params.root_freq(), params.stretch(),
        //     params.skew(), params.mode_offset(), params.steps(), params.mos_a(), params.mos_b());
        *self.params.lock().unwrap() = params;
        self.tune();
    }

    pub fn has_data(&self) -> bool {
        !self.keys.lock().unwrap().is_empty()
    }

    pub fn remove_data(&self) {
        trace!("remove_data: Setting is_already_updating to false");
        self.is_already_updating.store(false, Ordering::Relaxed);
        self.is_another_update_pending.store(false, Ordering::Relaxed);
        *self.params.lock().unwrap() = TuningParams::default();
        *self.keys.lock().unwrap() = vec![];
    }

    /// If a tuning table generated from tuning parameters received from PitchGrid has previously
    /// been sent to the instrument, sends a tuning update for the instrument's current preset.
    /// The current tuning table will be assigned to the preset, which will also be updated
    /// with any rounding parameters that have been specified.
    /// Returns whether an update has been sent.
    pub fn send_current_preset_update(&self) -> bool {
        debug!("send_current_preset_update");
        let can_update = self.has_data();
        if can_update {
            debug!("send_current_preset_update: Sending update");
            self.send_tuning_update(false);
        }
        can_update
    }

    /// The tuning parameters formatted for display.
    pub fn formatted_tuning_params(&self) -> FormattedTuningParams {
        if !self.has_data() {
            return FormattedTuningParams::default();
        }
        let params = self.params.lock().unwrap();
        params.format_tuning_params()
    }

    pub fn is_root_freq_overridden(&self) -> bool {
        self.root_freq_override_note_no.load(Ordering::Relaxed) != 0
    }

    /// Sets the root frequency override and optionally sends it to the instrument.
    pub fn set_root_freq_override_note_no(&self, index: usize, send_tuning: bool) {
        let note_no = if index == 0 {
            0usize // No override
        } else {
            index + 53 // E.g. for middle C, index = 7, note_no = 60.
        };
        self.root_freq_override_note_no.store(note_no, Ordering::Relaxed);
        if send_tuning && self.has_data() {
            self.tune();
        }
    }

    /// Sets initial rounding, sending it to the instrument if it is to be overridden.
    pub fn set_override_init_rounding(&self, value: OverrideInitRounding,
                                      can_send_to_instrument: bool) {
        self.override_init_rounding.store(value.clone() as u8, Ordering::Relaxed);
        if can_send_to_instrument && value != OverrideInitRounding::No {
            self.send_rounding_update();
        }
    }

    /// Sets whether the rounding rate is to be overridden.
    /// If true, sends the rounding rate to the instrument.
    pub fn set_override_rounding_rate(&self, value: bool,
                                      can_send_to_instrument: bool) {
        self.override_rounding_rate.store(value, Ordering::Relaxed);
        if can_send_to_instrument && value {
            self.send_rounding_update();
        }
    }

    /// Sets the rounding rate, sending it to the instrument if it is to be overridden.
    pub fn set_rounding_rate(&self, rate: u8,
                             can_send_to_instrument: bool) {
        self.rounding_rate.store(rate, Ordering::Relaxed);
        if can_send_to_instrument && self.override_rounding_rate.load(Ordering::Relaxed) {
            self.send_rounding_update();
        }
    }

    pub fn set_pitch_table(&self, pitch_table: u8) {
        PITCH_TABLE.store(pitch_table, Ordering::Relaxed);
    }

    pub fn on_tuning_updated(&self) {
        debug!("on_tuning_updated");
        if !self.has_data() {
            debug!("on_tuning_updated: no tuning data");
            // Could be tuning updated when an instrument preset is loaded
            // while PitchGrid is not connected.
            return;
        }
        // See comment in on_tuning_received.
        let send_again: bool;
        {
            let is_another_update_pending = self.is_another_update_pending.load(Ordering::Relaxed);
            trace!("on_tuning_updated: is_another_update_pending = {is_another_update_pending}");
            if is_another_update_pending {
                self.is_another_update_pending.store(false, Ordering::Relaxed);
                send_again = true;
            } else {
                trace!("on_tuning_updated: Setting is_already_updating to false");
                self.is_already_updating.store(false, Ordering::Relaxed);
                send_again = false;
            }
        }
        if send_again {
            trace!("on_tuning_updated: sending tuning update again");
            self.send_tuning_update(true);
        }
    }

    pub fn pitch_table_index(&self) -> usize {
        // Return the index of the pitch_tables item that equals pitch_table.
        Self::pitch_tables().iter().position(|&x| x == Self::pitch_table()).unwrap_or(0)
    }

    /// Returns the currently selected pitch table number.
    /// Remains an associated function so that midi.rs can call it without holding a tuner reference.
    pub fn pitch_table() -> u8 {
        PITCH_TABLE.load(Ordering::Relaxed)
    }

    pub fn pitch_tables<'a>() -> &'a Vec<u8> {
        PITCH_TABLES.get_or_init(|| (80..88).collect())
    }

    pub fn default_pitch_table() -> u8 { 80 }

    /// Calculates the tuning and either sends it to the instrument, provided another tuning update
    /// is not already in progress, or stores it for sending once the current update completes.
    fn tune(&self) {
        debug!("tune");
        let send_now: bool;
        {
            let mut params = self.params.lock().unwrap();
            let key_pitches = params.calculate_key_pitches(
                self.root_freq_override_note_no.load(Ordering::Relaxed));
            *self.keys.lock().unwrap() = key_pitches.iter().enumerate()
                .map(|(i, pitch)| Key {
                    number: i as u8,
                    required_pitch: *pitch,
                    to_key_number: 0,
                    to_key_default_pitch: 0.0,
                    offset_ratio: 0.0,
                    offset_msb: 0,
                    offset_lsb: 0,
                }).collect();
            // If the player sweeps one of the tuning controls in PitchGrid,
            // we will receive new tunings much faster than the instrument can update the tuning
            // table, which takes in the order of half a second.
            // If we were to keep sending tunings to the instrument regardless, its processor would
            // be swamped, probably for minutes.
            // The solution is to not send more updates to the instrument while another update is
            // in progress and, once the update is complete, send the most recently received
            // following tuning if there is one.
            let is_already_updating = self.is_already_updating.load(Ordering::Relaxed);
            trace!("tune: is_already_updating = {is_already_updating}");
            if is_already_updating {
                self.is_another_update_pending.store(true, Ordering::Relaxed);
                send_now = false;
            } else {
                trace!("tune: Setting is_already_updating to true");
                self.is_already_updating.store(true, Ordering::Relaxed);
                send_now = true;
            }
        }
        if send_now {
            self.send_tuning_update(true);
        }
    }

    /// Send an update to the instrument's rounding parameters.
    fn send_rounding_update(&self) {
        if self.is_already_updating.load(Ordering::Relaxed) {
            // A tuning update, which includes rounding parameters, is already in progress.
            // The simplest though not the most efficient way to ensure that the latest rounding
            // parameters are sent to the instrument is to force another tuning update,
            // which will include the latest rounding parameters, once the current update is complete.
            self.is_another_update_pending.store(true, Ordering::Relaxed);
            return;
        }
        // A rounding update is quick. So we should not need to indicate that an update is
        // in progress.  In the unlikely event that another tuning or rounding update is required
        // while this one is in progress, the later update will be locked out briefly till the
        // MIDI batch is unlocked.
        self.generate_rounding_params(); // Adds rounding parameter updates to the MIDI batch.
        let mut midi_batch = self.midi_batch.lock().unwrap();
        self.midi_sender.lock().unwrap().send_batch(
            (*midi_batch.release_to_send()).to_owned());
    }

    /// Send the instrument a tuning update.
    ///
    /// generate: Whether a tuning table is to be generated from the tuning parameters received
    /// from PitchGrid and sent to the instrument. Set to false if the latest tuning table has
    /// previously been sent to the instrument.
    ///
    /// The tuning table will be assigned to the instrument's current preset, which will also be
    /// updated with any rounding parameters that have been specified.
    fn send_tuning_update(&self, generate: bool) {
        debug!("send_tuning_update: generate = {}", generate);
        if generate {
            self.tuning_signaller.lock().unwrap().on_updating_tuning();
            let mut keys = self.keys.lock().unwrap().clone();
            self.set_to_key_numbers(&mut keys);
            self.calculate_offsets(&mut keys);
            self.generate_pitch_table(Self::pitch_table(), &keys);
        }
        // The following commands update the instrument's current preset.
        self.generate_rounding_params();
        // Set active pitch table for performance.
        // From the instrument's perspective, this is only necessary if we are assigning the
        // existing tuning to a new current preset: when a tuning table has been updated, it is
        // automatically assigned to the current preset.
        // However, when a new tuning has been generated,
        // it will make the instrument send a Grid message back, which is a useful indication that
        // the tuning has been updated.
        // Once we know the tuning has been updated, if another tuning is pending, we will send it,
        // otherwise we will show a confirmation message that the tuning has been updated.
        debug!("send_tuning_update: Setting active pitch table to {}", Self::pitch_table());
        let mut midi_batch = self.midi_batch.lock().unwrap();
        if midi_batch.print_messages_on_adding {
            println!("Setting active pitch table to {}", Self::pitch_table());
        }
        midi_batch.add_control_change(
            16, 51, Self::pitch_table()); // Grid
        // We have now generated the complete batch of MIDI messages, so send them.
        // If the problem where some pitches were repeated on consecutive keys on the Continuum
        // recurs (Haken ticket #7429), try sending the tuning more slowly by via
        // midi_sender.delay_after_each_send_ms.
        // There are 771 messages to send (6*128+3). So hopefully 1 ms will be enough!
        self.midi_sender.lock().unwrap().send_batch(
            (*midi_batch.release_to_send()).to_owned());
    }

    /// Sets the to_number field of each Key to the index of the pitch in DEFAULT_KEY_PITCHES
    /// that matches the Key's pitch.
    fn set_to_key_numbers(&self, keys: &mut [Key]) {
        for key_being_matched in keys.iter_mut() {
            key_being_matched.to_key_number = TuningParams::default_pitch_keys()
                .binary_search_by(|&x| x.partial_cmp(&key_being_matched.required_pitch).unwrap())
                .unwrap_or_else(|i| {
                    if i == 0 { 0 } else { i - 1 }
                }) as u8;
        }
    }

    /// Calculates the offset ratio and 14-bit offset values for each note.
    fn calculate_offsets(&self, keys: &mut [Key]) {
        for key in keys.iter_mut() {
            key.to_key_default_pitch =
                TuningParams::default_pitch_keys()[key.to_key_number as usize];
            let offset_ratio =
                (12.0 * (key.required_pitch / key.to_key_default_pitch).log2()).clamp(0.0, 1.0);
            key.offset_ratio = offset_ratio;
            let offset_14bit = (offset_ratio * 16383.0).round() as u16;
            key.offset_msb = ((offset_14bit >> 7) & 0x7F) as u8;
            key.offset_lsb = (offset_14bit & 0x7F) as u8;
        }
    }

    /// Generates the pitch table MIDI messages that are to be sent to the instrument.
    fn generate_pitch_table(&self, pitch_table: u8, keys: &Vec<Key>) {
        let mut midi_batch = self.midi_batch.lock().unwrap();
        // Select pitch table to update.
        if self.print_csv.load(Ordering::Relaxed) {
            println!("From Note,Required Hz,To Note,To Note Default Hz,Offset Ratio,Offset MSB,Offset LSB");
        }
        if midi_batch.print_messages_on_adding {
            println!("Setting pitch table to be updated to {}", pitch_table);
        }
        midi_batch.add_control_change(16, 109, pitch_table);
        // Tuning for each MIDI key
        for key in keys {
            // if key.number > 126 {
            // if key.number < 1 || key.number > 126 {
            // if key.number < 48 || key.number > 79 {
            // if key.number < 60 || key.number > 79 {
            //     continue;
            // }
            if self.print_csv.load(Ordering::Relaxed) {
                println!("{},{},{},{},{},{},{}", key.number, key.required_pitch, key.to_key_number,
                         key.to_key_default_pitch, key.offset_ratio, key.offset_msb,
                         key.offset_lsb);
            }
            if midi_batch.print_messages_on_adding {
                println!("Setting key {}'s pitch to {}, to_key_number = {}, \
                    to_key_default_pitch = {}, offset_ratio = {}",
                    key.number, key.required_pitch, key.to_key_number, key.to_key_default_pitch,
                    key.offset_ratio);
            }
            // Base/From MIDI key
            midi_batch.add_control_change(16, 38, key.number);
            // Base/From MIDI key tuning MSB
            midi_batch.add_control_change(16, 38, 0);
            // Base/From MIDI key tuning LSB
            midi_batch.add_control_change(16, 38, 0);
            // Re-tuned/To MIDI key
            midi_batch.add_control_change(16, 38, key.to_key_number);
            // Re-tuned/To MIDI key tuning MSB
            midi_batch.add_control_change(16, 38, key.offset_msb);
            // Re-tuned/To MIDI key tuning LSB
            midi_batch.add_control_change(16, 38, key.offset_lsb);
        }
        // Save pitch table on instrument. This will automatically assign the pitch table to the
        // current preset.
        if midi_batch.print_messages_on_adding {
            println!("Saving pitch table");
        }
        midi_batch.add_control_change(16, 109, 101);
    }

    /// Generates the pitch rounding parameter MIDI messages, if any, that are to be sent to
    /// the instrument.
    fn generate_rounding_params(&self) {
        let mut midi_batch = self.midi_batch.lock().unwrap();
        let override_init_rounding = OverrideInitRounding::from_u8(
            self.override_init_rounding.load(Ordering::Relaxed));
        match override_init_rounding {
            OverrideInitRounding::No => {}
            OverrideInitRounding::On => {
                // Turn on Initial Rounding
                debug!("generate_rounding_params: Sending Initial Rounding On");
                if midi_batch.print_messages_on_adding {
                    println!("Sending Initial Rounding On");
                }
                midi_batch.add_control_change(1, 28, 127); // RndIni
            }
            OverrideInitRounding::Off => {
                // Turn off Initial Rounding
                debug!("generate_rounding_params: Sending Initial Rounding Off");
                if midi_batch.print_messages_on_adding {
                    println!("Sending Initial Rounding Off");
                }
                midi_batch.add_control_change(1, 28, 0); // RndIni
            }
        }
        if self.override_rounding_rate.load(Ordering::Relaxed) {
            // Rounding Mode Normal
            debug!("send_rounding_params: Sending Rounding Mode Normal");
            if midi_batch.print_messages_on_adding {
                println!("Sending Rounding Mode Normal");
            }
            midi_batch.add_matrix_poke(10, 0); // RoundMode
            // Diagnostic test for failure of firmware to update Rounding Mode.
            // let mut midi_sender = self.midi_sender.lock().unwrap();
            // midi_sender.send_control_change(
            //     16, 56, 20, 0); // Matrix Poke command
            // midi_sender.send_note_aftertouch(
            //     16, 10, 0, 0); // Perform the Poke
            // Rounding Rate
            debug!("send_rounding_params: Sending Rounding Rate");
            if midi_batch.print_messages_on_adding {
                println!("Sending Rounding Rate");
            }
            midi_batch.add_control_change(
                1, 25, self.rounding_rate.load(Ordering::Relaxed)); // RoundRate
        }
    }
}

#[derive(Clone, Debug)]
struct Key {
    /// The MIDI note number of the key (0-127).
    number: u8,
    /// The pitch required for the note, in Hz.
    required_pitch: f32,
    /// The MIDI note number of the key with the closest standard tuning pitch
    /// that is less than or equal to the required pitch.
    to_key_number: u8,
    to_key_default_pitch: f32,
    /// The offset ratio (0.0 to 1.0) as a fraction of a semitone, between the required pitch
    /// and the closest standard tuning pitch that is less than or equal to it.
    offset_ratio: f32,
    /// The upper 7 bits (MSB) of the offset ratio, as a 14-bit value,
    /// for sending to the instrument via MIDI.
    offset_msb: u8,
    /// The lower 7 bits (LSB) of the offset ratio, as a 14-bit value,
    /// for sending to the instrument via MIDI.
    offset_lsb: u8,
}

/// About the name Pitch Table.
/// The EaganMatrix Overlay Developer's Guide calls them tuning grids.
/// But naming is inconsistent in the Continuum User Guide.
/// The main documentation calls them pitch tables or custom grids, though there are also
/// scattered references to tuning grids.
/// We call them pitch tables, as that has the best chance of being understood by users.
///
/// Remains a static so that Tuner::pitch_table() can be called without holding a tuner reference.
static PITCH_TABLE: AtomicU8 = AtomicU8::new(0);

static PITCH_TABLES: OnceLock<Vec<u8>> = OnceLock::new();