use std::ffi::CStr;
use std::ptr::{self, NonNull};
use std::thread::sleep;
use std::time::{Duration, Instant};

use objc2_core_audio::{
    AudioHardwareCreateAggregateDevice, AudioHardwareDestroyAggregateDevice,
    AudioObjectGetPropertyData, AudioObjectGetPropertyDataSize, AudioObjectID,
    AudioObjectPropertyAddress, AudioObjectPropertyScope, AudioObjectPropertySelector,
    AudioObjectSetPropertyData, kAudioAggregateDeviceIsPrivateKey,
    kAudioAggregateDeviceMainSubDeviceKey, kAudioAggregateDeviceNameKey,
    kAudioAggregateDeviceSubDeviceListKey, kAudioAggregateDeviceUIDKey,
    kAudioDevicePropertyBufferFrameSize, kAudioDevicePropertyDeviceIsAlive,
    kAudioDevicePropertyDeviceUID, kAudioDevicePropertyLatency,
    kAudioDevicePropertyNominalSampleRate, kAudioDevicePropertyStreams,
    kAudioDevicePropertyTransportType, kAudioDeviceTransportTypeBluetooth,
    kAudioDeviceTransportTypeBluetoothLE, kAudioDeviceTransportTypeUSB,
    kAudioHardwarePropertyDefaultOutputDevice, kAudioHardwarePropertyDevices,
    kAudioObjectPropertyElementMain, kAudioObjectPropertyName, kAudioObjectPropertyScopeGlobal,
    kAudioObjectPropertyScopeInput, kAudioObjectPropertyScopeOutput, kAudioObjectSystemObject,
    kAudioStreamPropertyLatency, kAudioStreamPropertyVirtualFormat,
    kAudioSubDeviceDriftCompensationKey, kAudioSubDeviceUIDKey,
};
use objc2_core_audio_types::{
    AudioStreamBasicDescription, kAudioFormatFlagIsFloat, kAudioFormatLinearPCM,
};
use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType};

use super::error::{EngineError, check};

const GLOBAL: AudioObjectPropertyScope = kAudioObjectPropertyScopeGlobal;
const INPUT: AudioObjectPropertyScope = kAudioObjectPropertyScopeInput;
const OUTPUT: AudioObjectPropertyScope = kAudioObjectPropertyScopeOutput;

/// How long an output may take to change its sample rate.
const RATE_PATIENCE: Duration = Duration::from_secs(1);

/// A sound device that macOS knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Device(AudioObjectID);

impl Device {
    pub(super) fn first_usb_input() -> Result<Option<Self>, EngineError> {
        for id in list(system_object(), kAudioHardwarePropertyDevices, GLOBAL)? {
            let device = Self(id);
            if device.transport()? == kAudioDeviceTransportTypeUSB
                && !device.streams(INPUT)?.is_empty()
            {
                return Ok(Some(device));
            }
        }
        Ok(None)
    }

    pub(super) fn current_output() -> Result<Self, EngineError> {
        get(system_object(), kAudioHardwarePropertyDefaultOutputDevice, GLOBAL).map(Self)
    }

    pub(super) fn name(self) -> Result<String, EngineError> {
        Ok(string(self.0, kAudioObjectPropertyName)?.to_string())
    }

    pub(super) fn is_bluetooth(self) -> Result<bool, EngineError> {
        let transport = self.transport()?;
        Ok(transport == kAudioDeviceTransportTypeBluetooth
            || transport == kAudioDeviceTransportTypeBluetoothLE)
    }

    pub(super) fn is_alive(self) -> bool {
        // An unplugged device answers with an error or with 0.
        get::<u32>(self.0, kAudioDevicePropertyDeviceIsAlive, GLOBAL).is_ok_and(|alive| alive != 0)
    }

    /// The frames between the socket and the first moment macOS has the sound.
    pub(super) fn input_latency(self) -> Result<u32, EngineError> {
        self.latency(INPUT)
    }

    /// The frames between the last moment macOS has the sound and the speaker.
    pub(super) fn output_latency(self) -> Result<u32, EngineError> {
        self.latency(OUTPUT)
    }

    fn latency(self, scope: AudioObjectPropertyScope) -> Result<u32, EngineError> {
        let device: u32 = get(self.0, kAudioDevicePropertyLatency, scope)?;
        let stream = match self.streams(scope)?.first() {
            Some(&stream) => get(stream, kAudioStreamPropertyLatency, GLOBAL)?,
            None => 0,
        };
        Ok(device + stream)
    }

    fn sample_rate(self) -> Result<f64, EngineError> {
        get(self.0, kAudioDevicePropertyNominalSampleRate, GLOBAL)
    }

    fn set<T: Plain>(
        self,
        selector: AudioObjectPropertySelector,
        value: &T,
    ) -> Result<(), EngineError> {
        let address = address(selector, GLOBAL);
        // SAFETY: Core Audio reads `size_of::<T>()` bytes and checks that the size fits the
        // property, and both pointers outlive the call.
        let status = unsafe {
            AudioObjectSetPropertyData(
                self.0,
                NonNull::from(&address),
                0,
                ptr::null(),
                size_of_u32::<T>(),
                NonNull::from(value).cast(),
            )
        };
        check("change a device setting", status)
    }

    fn uid(self) -> Result<CFRetained<CFString>, EngineError> {
        string(self.0, kAudioDevicePropertyDeviceUID)
    }

    fn transport(self) -> Result<u32, EngineError> {
        get(self.0, kAudioDevicePropertyTransportType, GLOBAL)
    }

    fn streams(self, scope: AudioObjectPropertyScope) -> Result<Vec<AudioObjectID>, EngineError> {
        list(self.0, kAudioDevicePropertyStreams, scope)
    }

    fn formats(
        self,
        scope: AudioObjectPropertyScope,
    ) -> Result<Vec<AudioStreamBasicDescription>, EngineError> {
        self.streams(scope)?
            .into_iter()
            .map(|stream| get(stream, kAudioStreamPropertyVirtualFormat, GLOBAL))
            .collect()
    }

    fn output_channels(self) -> Result<usize, EngineError> {
        let formats = self.formats(OUTPUT)?;
        Ok(formats.iter().map(|format| format.mChannelsPerFrame as usize).sum())
    }
}

/// Lets the output run at another sample rate, and puts the old one back when it's dropped,
/// because other apps use the same output.
pub(super) struct ChangedRate {
    device: Device,
    before: f64,
}

impl ChangedRate {
    /// Returns `None` if the output runs at this rate already, or can't.
    pub(super) fn new(device: Device, rate: f64) -> Option<Self> {
        let before = device.sample_rate().ok()?;
        if (before - rate).abs() < 1.0 {
            return None;
        }
        // Before the change, so that it's undone in every case.
        let changed = Self { device, before };
        device.set(kAudioDevicePropertyNominalSampleRate, &rate).ok()?;
        // macOS says yes at once and changes the rate about 0.1 seconds later.
        let asked = Instant::now();
        while asked.elapsed() < RATE_PATIENCE {
            if device.sample_rate().is_ok_and(|now| (now - rate).abs() < 1.0) {
                return Some(changed);
            }
            sleep(Duration::from_millis(5));
        }
        None
    }
}

impl Drop for ChangedRate {
    fn drop(&mut self) {
        // An output that was unplugged has nothing to put back.
        let _ = self.device.set(kAudioDevicePropertyNominalSampleRate, &self.before);
    }
}

/// The audio interface and the speakers as one device, so that a single
/// callback gets the input and fills the output. Only this process sees it, and
/// macOS keeps the clocks of both together. Without an interface, it's only the speakers.
pub(super) struct CombinedDevice {
    device: Device,
    first_output_channel: usize,
}

impl CombinedDevice {
    pub(super) fn new(interface: Option<Device>, output: Device) -> Result<Self, EngineError> {
        // The interface comes first, so its inputs are always channels 0 and 1.
        let main = interface.unwrap_or(output);
        let mut parts = vec![part(&*main.uid()?, false)];
        let mut first_output_channel = 0;
        if let Some(interface) = interface
            && output != interface
        {
            parts.push(part(&*output.uid()?, true));
            first_output_channel = interface.output_channels()?;
        }
        let parts: Vec<&CFDictionary<CFString, CFType>> =
            parts.iter().map(|part| &**part).collect();
        let parts = CFArray::from_objects(&parts);

        let uid = CFString::from_str(&format!("bonebox-{}", std::process::id()));
        let description = dictionary(&[
            (kAudioAggregateDeviceUIDKey, uid.as_ref()),
            (kAudioAggregateDeviceNameKey, CFString::from_static_str("bonebox").as_ref()),
            (kAudioAggregateDeviceIsPrivateKey, CFNumber::new_i32(1).as_ref()),
            (kAudioAggregateDeviceMainSubDeviceKey, (*main.uid()?).as_ref()),
            (kAudioAggregateDeviceSubDeviceListKey, (*parts).as_ref()),
        ]);

        let mut id = 0;
        // SAFETY: The description holds the keys and types that Core Audio
        // documents, and `id` outlives the call.
        let status = unsafe {
            AudioHardwareCreateAggregateDevice((*description).as_ref(), NonNull::from(&mut id))
        };
        check("combine the audio interface with the speakers", status)?;
        Ok(Self { device: Device(id), first_output_channel })
    }

    pub(super) fn id(&self) -> AudioObjectID {
        self.device.0
    }

    pub(super) fn first_output_channel(&self) -> usize {
        self.first_output_channel
    }

    pub(super) fn sample_rate(&self) -> Result<f64, EngineError> {
        self.device.sample_rate()
    }

    pub(super) fn set_block_frames(&self, frames: u32) -> Result<(), EngineError> {
        self.device.set(kAudioDevicePropertyBufferFrameSize, &frames)
    }

    /// The callback reads 32 bit floats, so everything else has to be refused.
    pub(super) fn check_format(&self) -> Result<(), EngineError> {
        let mut formats = self.device.formats(INPUT)?;
        formats.extend(self.device.formats(OUTPUT)?);
        let supported = formats.iter().all(|format| {
            format.mFormatID == kAudioFormatLinearPCM
                && format.mFormatFlags & kAudioFormatFlagIsFloat != 0
                && format.mBitsPerChannel == 32
        });
        if supported && !formats.is_empty() { Ok(()) } else { Err(EngineError::UnsupportedFormat) }
    }
}

impl Drop for CombinedDevice {
    fn drop(&mut self) {
        // SAFETY: This is our own device, and its callback has stopped, because
        // the engine drops it first. macOS also removes the device when the
        // process ends, so a failure here has no effect.
        unsafe { AudioHardwareDestroyAggregateDevice(self.device.0) };
    }
}

fn part(uid: &CFString, follow_clock: bool) -> CFRetained<CFDictionary<CFString, CFType>> {
    dictionary(&[
        (kAudioSubDeviceUIDKey, uid.as_ref()),
        (kAudioSubDeviceDriftCompensationKey, CFNumber::new_i32(i32::from(follow_clock)).as_ref()),
    ])
}

fn dictionary(entries: &[(&CStr, &CFType)]) -> CFRetained<CFDictionary<CFString, CFType>> {
    let keys: Vec<_> =
        entries.iter().map(|(key, _)| CFString::from_str(&key.to_string_lossy())).collect();
    let keys: Vec<&CFString> = keys.iter().map(|key| &**key).collect();
    let values: Vec<&CFType> = entries.iter().map(|(_, value)| *value).collect();
    CFDictionary::from_slices(&keys, &values)
}

/// Marks the types that Core Audio writes as plain bytes.
trait Plain: Copy {
    const ZERO: Self;
}

impl Plain for u32 {
    const ZERO: Self = 0;
}

impl Plain for f64 {
    const ZERO: Self = 0.0;
}

impl Plain for AudioStreamBasicDescription {
    const ZERO: Self = Self {
        mSampleRate: 0.0,
        mFormatID: 0,
        mFormatFlags: 0,
        mBytesPerPacket: 0,
        mFramesPerPacket: 0,
        mBytesPerFrame: 0,
        mChannelsPerFrame: 0,
        mBitsPerChannel: 0,
        mReserved: 0,
    };
}

fn system_object() -> AudioObjectID {
    kAudioObjectSystemObject.unsigned_abs()
}

fn address(
    selector: AudioObjectPropertySelector,
    scope: AudioObjectPropertyScope,
) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress {
        mSelector: selector,
        mScope: scope,
        mElement: kAudioObjectPropertyElementMain,
    }
}

fn size_of_u32<T>() -> u32 {
    u32::try_from(size_of::<T>()).expect("the types here are a few bytes")
}

fn get<T: Plain>(
    object: AudioObjectID,
    selector: AudioObjectPropertySelector,
    scope: AudioObjectPropertyScope,
) -> Result<T, EngineError> {
    let mut value = T::ZERO;
    let mut size = size_of_u32::<T>();
    let address = address(selector, scope);
    // SAFETY: Core Audio writes at most `size` bytes, `T` accepts any bytes, and
    // all pointers outlive the call.
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            NonNull::from(&address),
            0,
            ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(&mut value).cast(),
        )
    };
    check("read a device setting", status)?;
    Ok(value)
}

fn list(
    object: AudioObjectID,
    selector: AudioObjectPropertySelector,
    scope: AudioObjectPropertyScope,
) -> Result<Vec<AudioObjectID>, EngineError> {
    let address = address(selector, scope);
    let mut size = 0;
    // SAFETY: All pointers outlive the call.
    let status = unsafe {
        AudioObjectGetPropertyDataSize(
            object,
            NonNull::from(&address),
            0,
            ptr::null(),
            NonNull::from(&mut size),
        )
    };
    check("count the devices", status)?;

    let mut ids: Vec<AudioObjectID> = vec![0; size as usize / size_of::<AudioObjectID>()];
    let Some(first) = NonNull::new(ids.as_mut_ptr()) else { return Ok(ids) };
    // SAFETY: `ids` has room for `size` bytes, and all pointers outlive the call.
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            NonNull::from(&address),
            0,
            ptr::null(),
            NonNull::from(&mut size),
            first.cast(),
        )
    };
    check("list the devices", status)?;
    // A device can disappear between the two calls.
    ids.truncate(size as usize / size_of::<AudioObjectID>());
    Ok(ids)
}

fn string(
    object: AudioObjectID,
    selector: AudioObjectPropertySelector,
) -> Result<CFRetained<CFString>, EngineError> {
    let mut value: *mut CFString = ptr::null_mut();
    let mut size = size_of_u32::<*mut CFString>();
    let address = address(selector, GLOBAL);
    // SAFETY: Both properties we ask for are a CFString pointer, and all
    // pointers outlive the call.
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            NonNull::from(&address),
            0,
            ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(&mut value).cast(),
        )
    };
    check("read a device name", status)?;
    let value =
        NonNull::new(value).ok_or(EngineError::System { step: "read a device name", status: 0 })?;
    // SAFETY: Core Audio hands the caller a string that the caller releases.
    Ok(unsafe { CFRetained::from_raw(value) })
}
