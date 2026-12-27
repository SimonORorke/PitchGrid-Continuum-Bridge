use std::error::Error;
use std::sync::{LazyLock, Mutex, MutexGuard};
use simonor::{DesktopSettings, MidiDesktopSettings, PathFinder};
use pitchgrid_continuum::{ISettings, OverrideRoundingInitial};

pub fn mock_settings() -> MutexGuard<'static, MockSettings> {
    MOCK_SETTINGS.lock().unwrap_or_else(|e| e.into_inner())
}

pub static MOCK_SETTINGS: LazyLock<Mutex<MockSettings>> =
    LazyLock::new(|| Mutex::new(MockSettings::new_state()));

#[derive()]
pub struct MockSettings {
    pub auto_check_new_versions: bool,
    pub ignore_version: String,
    pub main_window_x: i32,
    pub main_window_y: i32,
    pub midi_input_device: String,
    pub midi_output_device: String,
    pub osc_listening_port: u16,
    pub pitch_table: u8,
    pub override_rounding_initial: OverrideRoundingInitial,
    pub override_rounding_rate: bool,
    pub root_freq_override_index: u8,
    pub rounding_rate: u8,

    read_from_file_err: Option<String>,
    write_to_file_err: Option<String>,
}

impl MockSettings {
    fn new_state() -> Self {
        MockSettings {
            auto_check_new_versions: true,
            ignore_version: String::new(),
            main_window_x: 0,
            main_window_y: 0,
            midi_input_device: String::new(),
            midi_output_device: String::new(),
            osc_listening_port: 0,
            pitch_table: 0,
            override_rounding_initial: OverrideRoundingInitial::default(),
            override_rounding_rate: true,
            root_freq_override_index: 0,
            rounding_rate: 127,
            read_from_file_err: None,
            write_to_file_err: None,
        }
    }

    pub fn new() -> Self {
        *MOCK_SETTINGS.lock().unwrap_or_else(|e| e.into_inner()) = MockSettings::new_state();
        MockSettings::new_state()
    }

    pub fn simulate_read_from_file_err(msg: &str) {
        MOCK_SETTINGS.lock().unwrap_or_else(|e| e.into_inner()).read_from_file_err =
            Some(msg.to_string());
    }

    pub fn simulate_write_to_file_err(msg: &str) {
        MOCK_SETTINGS.lock().unwrap_or_else(|e| e.into_inner()).write_to_file_err =
            Some(msg.to_string());
    }
}

impl DesktopSettings for MockSettings {
    fn auto_check_new_versions(&self) -> bool {
        MOCK_SETTINGS.lock().unwrap_or_else(
            |e| e.into_inner()).auto_check_new_versions
    }

    fn set_auto_check_new_versions(&mut self, value: bool) {
        MOCK_SETTINGS.lock().unwrap_or_else(
            |e| e.into_inner()).auto_check_new_versions = value;
    }

    fn ignore_version(&self) -> &str {
        Box::leak(MOCK_SETTINGS.lock().unwrap_or_else(
            |e| e.into_inner())
            .ignore_version.clone().into_boxed_str())
    }

    fn set_ignore_version(&mut self, value: &str) {
        MOCK_SETTINGS.lock().unwrap_or_else(|e| e.into_inner()).ignore_version =
            value.to_string();
    }

    fn main_window_x(&self) -> i32 {
        MOCK_SETTINGS.lock().unwrap_or_else(|e| e.into_inner()).main_window_x
    }

    fn set_main_window_x(&mut self, value: i32) {
        MOCK_SETTINGS.lock().unwrap_or_else(|e| e.into_inner()).main_window_x = value;
    }

    fn main_window_y(&self) -> i32 {
        MOCK_SETTINGS.lock().unwrap_or_else(|e| e.into_inner()).main_window_y
    }

    fn set_main_window_y(&mut self, value: i32) {
        MOCK_SETTINGS.lock().unwrap_or_else(|e| e.into_inner()).main_window_y = value;
    }

    fn read_from_file(&mut self) -> Result<(), Box<dyn Error>> {
        match MOCK_SETTINGS.lock().unwrap_or_else(|e| e.into_inner()).read_from_file_err.clone() {
            None => Ok(()),
            Some(msg) => Err(msg.into()),
        }
    }

    fn write_to_file(&mut self) -> Result<(), Box<dyn Error>> {
        match MOCK_SETTINGS.lock().unwrap_or_else(|e| e.into_inner()).write_to_file_err.clone() {
            None => Ok(()),
            Some(msg) => Err(msg.into()),
        }
    }

    fn set_system_path_finder(&mut self, _path_finder: Box<dyn PathFinder>) {}
}

impl MidiDesktopSettings for MockSettings {
    fn midi_input_device(&self) -> &str {
        Box::leak(MOCK_SETTINGS.lock().unwrap_or_else(|e| e.into_inner())
            .midi_input_device.clone().into_boxed_str())
    }

    fn set_midi_input_device(&mut self, value: &str) {
        MOCK_SETTINGS.lock().unwrap_or_else(|e| e.into_inner()).midi_input_device =
            value.to_string();
    }

    fn midi_output_device(&self) -> &str {
        Box::leak(MOCK_SETTINGS.lock().unwrap_or_else(|e| e.into_inner())
            .midi_output_device.clone().into_boxed_str())
    }

    fn set_midi_output_device(&mut self, value: &str) {
        MOCK_SETTINGS.lock().unwrap_or_else(|e| e.into_inner()).midi_output_device =
            value.to_string();
    }
}

impl ISettings for MockSettings {
    fn osc_listening_port(&self) -> u16 {
        MOCK_SETTINGS.lock().unwrap_or_else(|e| e.into_inner()).osc_listening_port
    }

    fn set_osc_listening_port(&mut self, value: u16) {
        MOCK_SETTINGS.lock().unwrap_or_else(|e| e.into_inner()).osc_listening_port = value;
    }

    fn pitch_table(&self) -> u8 {
        MOCK_SETTINGS.lock().unwrap_or_else(|e| e.into_inner()).pitch_table
    }

    fn set_pitch_table(&mut self, value: u8) {
        MOCK_SETTINGS.lock().unwrap_or_else(|e| e.into_inner()).pitch_table = value;
    }

    fn override_rounding_initial(&self) -> usize {
        MOCK_SETTINGS.lock().unwrap_or_else(|e|
            e.into_inner()).override_rounding_initial as usize
    }

    fn set_override_rounding_initial(&mut self, value: OverrideRoundingInitial) {
        MOCK_SETTINGS.lock().unwrap_or_else(|e|
            e.into_inner()).override_rounding_initial = value;
    }

    fn override_rounding_rate(&self) -> bool {
        MOCK_SETTINGS.lock().unwrap_or_else(|e| e.into_inner()).override_rounding_rate
    }

    fn set_override_rounding_rate(&mut self, value: bool) {
        MOCK_SETTINGS.lock().unwrap_or_else(|e| e.into_inner()).override_rounding_rate = value;
    }

    fn root_freq_override_index(&self) -> usize {
        MOCK_SETTINGS.lock().unwrap_or_else(|e|
            e.into_inner()).root_freq_override_index as usize
    }

    fn set_root_freq_override_index(&mut self, value: usize) {
        MOCK_SETTINGS.lock().unwrap_or_else(|e|
            e.into_inner()).root_freq_override_index = value as u8;
    }

    fn rounding_rate(&self) -> u8 {
        MOCK_SETTINGS.lock().unwrap_or_else(|e| e.into_inner()).rounding_rate
    }

    fn set_rounding_rate(&mut self, value: u8) {
        MOCK_SETTINGS.lock().unwrap_or_else(|e| e.into_inner()).rounding_rate = value;
    }
}
