use std::fmt::Debug;
use std::fs;
use std::path::Path;

use mp3lame_encoder::{Bitrate, Builder, DualPcm, FlushNoGap, Id3Tag, Mode, Quality};

use crate::{ExportError, whole};

const BLOCK: usize = 44_100;

pub(crate) fn write(
    path: &Path,
    title: &str,
    samples: &[f32],
    sample_rate: f64,
) -> Result<(), ExportError> {
    let rate = whole(sample_rate);
    // LAME would quietly change any other rate to the closest one that MP3 knows.
    if ![32_000, 44_100, 48_000].contains(&rate) {
        return Err(ExportError::Encoder(format!("MP3 has no sample rate of {rate} Hz")));
    }
    // The old kind of tag that every player reads only knows simple letters.
    let title = if title.is_ascii() { title.as_bytes() } else { &[] };
    let tag = Id3Tag { title, artist: &[], album: &[], album_art: &[], year: &[], comment: &[] };
    let mut encoder = Builder::new()
        .ok_or_else(|| ExportError::Encoder("LAME doesn't start".to_owned()))?
        .with_num_channels(2)
        .and_then(|builder| builder.with_sample_rate(rate))
        .and_then(|builder| builder.with_brate(Bitrate::Kbps320))
        .and_then(|builder| builder.with_mode(Mode::JointStereo))
        .and_then(|builder| builder.with_quality(Quality::Best))
        .and_then(|builder| builder.with_to_write_vbr_tag(true))
        .map_err(refused)?
        .with_id3_tag(tag)
        .map_err(refused)?
        .build()
        .map_err(refused)?;

    let mut file = Vec::new();
    for block in samples.chunks(BLOCK) {
        file.reserve(mp3lame_encoder::max_required_buffer_size(block.len()));
        encoder.encode_to_vec(DualPcm { left: block, right: block }, &mut file).map_err(refused)?;
    }
    file.reserve(mp3lame_encoder::max_required_buffer_size(0));
    encoder.flush_to_vec::<FlushNoGap>(&mut file).map_err(refused)?;

    // LAME leaves an empty frame after the title. Only now it knows what belongs in
    // there: the exact length, so that players start and end without a gap.
    let mut info = Vec::with_capacity(encoder.lame_tag_size());
    if encoder.lame_tag_encode_to_vec(&mut info).is_some() {
        let start = encoder.id3v2_tag_size();
        if let Some(place) = file.get_mut(start..start + info.len()) {
            place.copy_from_slice(&info);
        }
    }
    Ok(fs::write(path, file)?)
}

fn refused(error: impl Debug) -> ExportError {
    ExportError::Encoder(format!("LAME refused with {error:?}"))
}
