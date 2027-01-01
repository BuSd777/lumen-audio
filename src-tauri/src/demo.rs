use anyhow::Result;
use lofty::{
    config::WriteOptions,
    picture::{MimeType, Picture, PictureType},
    prelude::{Accessor, TagExt},
    tag::{ItemKey, Tag, TagType},
};
use std::{fs, path::Path};
pub fn create(root: &Path) -> Result<()> {
    let covers: [(&str, &[u8]); 6] = [
        (
            "Tidal Forms",
            include_bytes!("../../frontend/assets/tidal.jpg"),
        ),
        (
            "Afterlight",
            include_bytes!("../../frontend/assets/afterlight.jpg"),
        ),
        (
            "Blue Hours",
            include_bytes!("../../frontend/assets/blue.jpg"),
        ),
        (
            "Soft Geometry",
            include_bytes!("../../frontend/assets/soft.jpg"),
        ),
        (
            "Mineral",
            include_bytes!("../../frontend/assets/mineral.jpg"),
        ),
        ("Orbit", include_bytes!("../../frontend/assets/orbit.jpg")),
    ];
    for (i, (album, cover)) in covers.iter().enumerate() {
        let folder = root.join(album);
        fs::create_dir_all(&folder)?;
        let path = folder.join("Reference signal.wav");
        if path.exists() {
            continue;
        }
        let rate = if i % 2 == 0 { 48000 } else { 44100 };
        let mut writer = hound::WavWriter::create(
            &path,
            hound::WavSpec {
                channels: 1,
                sample_rate: rate,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )?;
        // Quiet engineering signals, no musical composition or external recording.
        let freq = 220. * (i as f32 + 1.);
        for n in 0..rate * 30 {
            let t = n as f32 / rate as f32;
            let edge = (t * 20.).min(1.) * ((30. - t) * 20.).min(1.);
            let value = (std::f32::consts::TAU * freq * t).sin() * 0.018 * edge;
            writer.write_sample((value * i16::MAX as f32) as i16)?;
        }
        writer.finalize()?;
        let mut tag = Tag::new(TagType::Id3v2);
        tag.set_title(format!("Reference {:02} · {} Hz", i + 1, freq as u32));
        tag.set_artist("Lumen Test Signals".into());
        tag.set_album((*album).into());
        tag.set_track(1);
        tag.set_genre("Тестовые сигналы".into());
        tag.insert_text(ItemKey::UnsyncLyrics,"Тестовый синусоидальный сигнал.\nСоздан локально для проверки аудиотракта.\nЭто не музыкальная запись.".into());
        tag.insert_text(ItemKey::ReplayGainTrackGain, "-3.00 dB".into());
        tag.insert_text(ItemKey::ReplayGainAlbumGain, "-3.00 dB".into());
        tag.insert_text(ItemKey::ReplayGainTrackPeak, "0.018".into());
        tag.push_picture(
            Picture::unchecked(cover.to_vec())
                .pic_type(PictureType::CoverFront)
                .mime_type(MimeType::Jpeg)
                .build(),
        );
        tag.save_to_path(path, WriteOptions::default())?;
        fs::write(
            folder.join("Reference signal.lrc"),
            "[ar:Lumen Test Signals]\n[00:00.00]Тестовый синусоидальный сигнал\n[00:05.00]Проверка непрерывного аудиотракта\n[00:10.00]Текст следует за позицией воспроизведения\n[00:20.00]Создан локально · без музыкальных записей\n",
        )?;
    }
    Ok(())
}
