use std::sync::Arc;

use super::{PhoneBackend, is_phone};
use crate::{AudioBackend, AudioDevice, AudioError, AudioLine, InputAccess, InputCallback, OutputCallback, OutputOptions};

/// The computer's own devices and the phones, as one.
pub struct WithPhones {
    pub computer: Arc<dyn AudioBackend>,
    pub phones: Arc<PhoneBackend>,
}

impl WithPhones {
    fn of(&self, device_id: &str) -> &dyn AudioBackend {
        if is_phone(device_id) { &*self.phones } else { &*self.computer }
    }
}

impl AudioBackend for WithPhones {
    fn devices(&self) -> Vec<AudioDevice> {
        let mut devices = self.computer.devices();
        devices.extend(self.phones.devices());
        devices
    }

    fn refresh_devices(&self) -> bool {
        self.computer.refresh_devices()
    }

    fn find(&self, device_id: &str) -> Option<AudioDevice> {
        self.of(device_id).find(device_id)
    }

    fn live_inputs(&self) -> Option<Vec<AudioDevice>> {
        let mut inputs = self.computer.live_inputs()?;
        inputs.extend(self.phones.devices());
        Some(inputs)
    }

    fn last_seen(&self, device_id: &str) -> Option<AudioDevice> {
        self.of(device_id).last_seen(device_id)
    }

    fn input_access(&self, device_id: &str) -> InputAccess {
        self.of(device_id).input_access(device_id)
    }

    fn is_silent(&self, device_id: &str) -> bool {
        self.of(device_id).is_silent(device_id)
    }

    fn later_ms(&self, device_id: &str) -> f64 {
        self.of(device_id).later_ms(device_id)
    }

    fn sink_output_id(&self, sink_name: &str) -> Option<String> {
        self.computer.sink_output_id(sink_name)
    }

    fn open_input(&self, device_id: &str, channels: usize, callback: InputCallback) -> Result<Box<dyn AudioLine>, AudioError> {
        self.of(device_id).open_input(device_id, channels, callback)
    }

    fn open_output(
        &self,
        device_id: &str,
        options: OutputOptions,
        callback: OutputCallback,
    ) -> Result<Box<dyn AudioLine>, AudioError> {
        self.computer.open_output(device_id, options, callback)
    }
}
