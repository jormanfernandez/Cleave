use crate::{media, model::Asset};
use anyhow::{ensure, Context, Result};
use serde::Deserialize;
use std::{
    fs::{self, File},
    io::{self, BufWriter, Read, Write},
    path::Path,
};
use tempfile::NamedTempFile;

#[derive(Deserialize)]
pub struct Frame {
    pub id: String,
    pub time: f64,
}

#[derive(Deserialize)]
pub struct SaveFrame {
    pub id: String,
}

pub fn supported_name(name: &str) -> bool {
    name.encode_utf16().count() <= 255
        && !name
            .chars()
            .any(|c| c.is_control() || r#"<>:"/\|?*"#.contains(c))
        && media::EXTENSIONS.contains(&media::ext(Path::new(name)).as_str())
}

// X-Cleave-Name is encodeURIComponent(File.name), not a path or a form field.
fn upload_name(encoded: &str) -> Result<String> {
    let mut bytes = encoded.bytes();
    let mut name = Vec::new();
    while let Some(b) = bytes.next() {
        if b == b'%' {
            let mut hex = || {
                bytes
                    .next()
                    .and_then(|c| (c as char).to_digit(16))
                    .context("Nombre inválido")
            };
            name.push((hex()? * 16 + hex()?) as u8);
        } else {
            name.push(b);
        }
    }
    let name = String::from_utf8(name).context("Nombre inválido")?;
    ensure!(supported_name(&name), "Nombre o formato no admitido");
    Ok(name)
}

fn temporary(dir: &Path, ext: &str) -> Result<NamedTempFile> {
    fs::create_dir_all(dir)?;
    Ok(tempfile::Builder::new()
        .suffix(&format!(".{ext}"))
        .tempfile_in(dir)?)
}

fn persist(bin: &Path, temp: NamedTempFile, name: String) -> Result<Asset> {
    let mut asset = media::probe(bin, temp.path())?;
    let ext = media::ext(temp.path());
    temp.as_file().sync_all()?;
    let path = temp.path().with_file_name(format!("{}.{ext}", asset.id));
    temp.persist_noclobber(&path)?;
    asset.path = path.to_string_lossy().into_owned();
    asset.name = name;
    Ok(asset)
}

pub fn upload(
    bin: &Path,
    dir: &Path,
    encoded: &str,
    len: usize,
    input: &mut dyn Read,
) -> Result<Asset> {
    let name = upload_name(encoded)?;
    ensure!(len > 0, "El archivo está vacío");
    let mut temp = temporary(dir, &media::ext(Path::new(&name)))?;
    {
        let mut writer = BufWriter::with_capacity(256 * 1024, temp.as_file_mut());
        let written = io::copy(input, &mut writer)?;
        ensure!(written == len as u64, "No se recibió el archivo completo");
        writer.flush()?;
    }
    persist(bin, temp, name)
}

pub fn frame(
    bin: &Path,
    dir: &Path,
    source: &Asset,
    time: f64,
    lang: crate::locale::Language,
) -> Result<Asset> {
    let temp = temporary(dir, "png")?;
    media::write_frame(bin, source, time, temp.as_file())?;
    let ms = (time * 1000.).round() as u64;
    let stem = Path::new(&source.name)
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy();
    let name = format!(
        "{} - {:.80} - {:02}-{:02}-{:02}.{:03}.png",
        lang.pick("Fotograma", "Frame"),
        stem,
        ms / 3_600_000,
        ms / 60_000 % 60,
        ms / 1000 % 60,
        ms % 1000
    );
    persist(bin, temp, name)
}

pub fn stored_png(dir: &Path, asset: &Asset) -> Result<File> {
    let expected = dir.join(format!("{}.png", asset.id));
    ensure!(
        asset.kind == "image"
            && matches!(asset.codec.as_str(), "png" | "apng")
            && Path::new(&asset.path) == expected,
        "Elegí un PNG de Medios"
    );
    File::open(expected).context("No se encontró el PNG en Medios")
}

pub fn save_copy(mut source: File, path: &Path) -> Result<()> {
    let dir = path.parent().context("Carpeta inválida")?;
    let mut temp = NamedTempFile::new_in(dir)?;
    io::copy(&mut source, temp.as_file_mut())?;
    temp.as_file().sync_all()?;
    temp.persist_noclobber(path)
        .context("Elegí un nombre nuevo para guardar el PNG")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio::Studio;

    #[test]
    fn decodes_only_supported_filenames() {
        assert_eq!(
            upload_name("Jard%C3%ADn%20%2B%201.PNG").unwrap(),
            "Jardín + 1.PNG"
        );
        for name in [
            "../imagen.png",
            "..%5Cimagen.png",
            "a%2Fb.jpg",
            "C%3Afile.mp4",
            "image.png.exe",
            "a%00.png",
            "%FF.png",
            "%x.png",
            ".mp4",
            "a.png%0A",
        ] {
            assert!(upload_name(name).is_err(), "{name}");
        }
    }

    #[test]
    fn incomplete_upload_leaves_no_media() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let input = &mut &b"short"[..];
        assert!(upload(Path::new("bin"), dir.path(), "foto.png", 12, input).is_err());
        assert_eq!(fs::read_dir(dir.path())?.count(), 0);
        Ok(())
    }

    #[test]
    fn never_overwrites_an_existing_copy() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let source = dir.path().join("frame.png");
        let destination = dir.path().join("copy.png");
        fs::write(&source, b"one")?;
        save_copy(File::open(&source)?, &destination)?;
        fs::write(&source, b"two")?;
        assert!(save_copy(File::open(source)?, &destination).is_err());
        assert_eq!(fs::read(destination)?, b"one");
        assert_eq!(fs::read_dir(dir.path())?.count(), 2);
        Ok(())
    }

    #[test]
    #[ignore = "Requires bin/ffmpeg.exe and bin/ffprobe.exe"]
    fn uploads_and_extracts_the_visible_frame_at_native_size() -> Result<()> {
        let bin = Path::new("bin");
        let dir = tempfile::tempdir()?;
        let studio = Studio::new(bin.into(), dir.path().join("Proyectos"))?;
        let media = dir.path().join("Medios");
        let source = dir.path().join("origen.mp4");
        let status = media::command(&bin.join("ffmpeg.exe"))
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=160x90:rate=4:duration=1",
            ])
            .args(["-c:v", "libx264"])
            .arg(&source)
            .status()?;
        assert!(status.success());
        let mut input = File::open(&source)?;
        let video = studio.upload(
            "V%C3%ADdeo.MP4",
            input.metadata()?.len() as usize,
            &mut input,
        )?;
        assert_eq!(studio.asset(&video.id)?.name, "Vídeo.MP4");
        assert!(stored_png(&media, &video).is_err());
        for invalid in [-1., 1., f64::NAN] {
            assert!(frame(bin, &media, &video, invalid, studio.language()).is_err());
        }
        assert!(studio.upload("foto.png", 4, &mut &b"junk"[..]).is_err());
        assert_eq!(fs::read_dir(&media)?.count(), 1);

        for (time, n) in [(0.249, 0), (0.250, 1), (0.999, 3)] {
            let image = frame(bin, &media, &video, time, studio.language())?;
            assert_eq!((image.width, image.height), (160, 90));
            let mut png = Vec::new();
            stored_png(&media, &image)?.read_to_end(&mut png)?;
            let reference = media::command(&bin.join("ffmpeg.exe"))
                .args(["-v", "error", "-i"])
                .arg(&source)
                .args(["-vf", &format!("select=eq(n\\,{n})"), "-frames:v", "1"])
                .args(["-c:v", "png", "-f", "image2pipe", "pipe:1"])
                .output()?;
            assert!(
                reference.status.success() && reference.stdout == png,
                "frame {n}"
            );
            let pasted = studio.upload("captura.png", png.len(), &mut png.as_slice())?;
            assert_eq!(pasted.kind, "image");
            assert_ne!(image.path, pasted.path);
            assert_eq!(fs::read(pasted.path)?, png);
            assert!(frame(bin, &media, &image, 0., studio.language()).is_err());
        }
        Ok(())
    }
}
