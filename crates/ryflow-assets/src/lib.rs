//! Allège les ressources d'une application avant de les publier, sans que rien ne se voie :
//! les images PNG sont recomprimées à l'identique, et une photo perd ce qu'elle raconte de
//! trop : le lieu, l'heure et l'appareil. Les scripts perdent leurs commentaires.
//!
//! Le résultat est gardé dans `build/cache`, par empreinte du contenu : une image ne se
//! recomprime qu'une fois.

use ryflow_core::{Error, Result};
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

/// Change quand la façon d'alléger change : le cache d'avant ne vaut plus.
const RECIPE: u32 = 1;

/// Copie un dossier en allégeant ses images, plusieurs à la fois. Les liens symboliques
/// sont laissés : ils pourraient faire sortir du projet un fichier privé.
pub fn copy(from: &Path, to: &Path, cache: &Path) -> Result<()> {
    let mut files = Vec::new();
    list(from, to, &mut files)?;
    let threads = std::thread::available_parallelism().map_or(1, usize::from).min(files.len().max(1));
    let next = std::sync::atomic::AtomicUsize::new(0);
    let results = std::thread::scope(|scope| {
        let work = || -> Result<()> {
            while let Some((source, target)) = files.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                let bytes = fs::read(source).map_err(|e| Error::io(source, e))?;
                let light = cached(&bytes, source, cache)?;
                fs::write(target, light.as_deref().unwrap_or(&bytes)).map_err(|e| Error::io(target, e))?;
            }
            Ok(())
        };
        let handles: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
        handles
            .into_iter()
            .map(|h| h.join().unwrap_or_else(|_| Err(Error::Invalid("une image n'a pas pu être allégée".to_string()))))
            .collect::<Vec<_>>()
    });
    results.into_iter().collect()
}

fn list(from: &Path, to: &Path, files: &mut Vec<(PathBuf, PathBuf)>) -> Result<()> {
    fs::create_dir_all(to).map_err(|e| Error::io(to, e))?;
    for entry in fs::read_dir(from).map_err(|e| Error::io(from, e))? {
        let entry = entry.map_err(|e| Error::io(from, e))?;
        let kind = entry.file_type().map_err(|e| Error::io(entry.path(), e))?;
        let target = to.join(entry.file_name());
        if kind.is_dir() {
            list(&entry.path(), &target, files)?;
        } else if kind.is_file() {
            files.push((entry.path(), target));
        }
    }
    Ok(())
}

/// Le contenu allégé, repris du cache s'il y est ; rien s'il n'y a rien à gagner.
fn cached(bytes: &[u8], name: &Path, cache: &Path) -> Result<Option<Vec<u8>>> {
    let end = name.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
    let lighter: fn(&[u8]) -> Option<Vec<u8>> = match end.as_str() {
        "png" => png,
        "jpg" | "jpeg" => jpeg,
        _ => return Ok(None),
    };
    let mut hasher = DefaultHasher::new();
    (RECIPE, &end, bytes).hash(&mut hasher);
    let kept = cache.join(format!("{:016x}.{end}", hasher.finish()));
    if let Ok(known) = fs::read(&kept) {
        // Un fichier vide : on a déjà cherché, et rien n'était mieux.
        return Ok(Some(known).filter(|k| !k.is_empty()));
    }
    let light = lighter(bytes).filter(|l| l.len() < bytes.len());
    fs::create_dir_all(cache).map_err(|e| Error::io(cache, e))?;
    // Écrit à part, puis mis en place d'un coup : une construction coupée ne laisse rien d'abîmé.
    let draft = kept.with_extension(format!("{end}.{:?}", std::thread::current().id()));
    fs::write(&draft, light.as_deref().unwrap_or_default()).and_then(|()| fs::rename(&draft, &kept)).map_err(|e| Error::io(&kept, e))?;
    Ok(light)
}

/// La couleur du coin d'une image PNG, si elle en a une : ce qui l'entoure quand on l'agrandit.
pub fn corner(bytes: &[u8]) -> Option<[u8; 3]> {
    let mut decoder = png::Decoder::new_with_limits(std::io::Cursor::new(bytes), png::Limits { bytes: 256 << 20 });
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let mut pixels = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut pixels).ok()?;
    match (info.color_type, pixels.as_slice()) {
        (png::ColorType::Rgb, [r, g, b, ..]) | (png::ColorType::Rgba, [r, g, b, 255, ..]) => Some([*r, *g, *b]),
        (png::ColorType::Grayscale, [l, ..]) | (png::ColorType::GrayscaleAlpha, [l, 255, ..]) => Some([*l; 3]),
        _ => None,
    }
}

/// La même image PNG, point par point, mieux comprimée et sans ses notes. Rien pour une image
/// animée ou qui porte son propre profil de couleurs.
fn png(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut decoder = png::Decoder::new_with_limits(std::io::Cursor::new(bytes), png::Limits { bytes: 256 << 20 });
    decoder.set_transformations(png::Transformations::IDENTITY);
    let mut reader = decoder.read_info().ok()?;
    let info = reader.info();
    if info.animation_control.is_some() || info.icc_profile.is_some() || info.interlaced {
        return None;
    }
    let (width, height, color, depth) = (info.width, info.height, info.color_type, info.bit_depth);
    let (palette, clear, gamma, srgb) = (info.palette.clone(), info.trns.clone(), info.source_gamma, info.srgb);
    let mut points = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut points).ok()?;
    points.truncate(frame.buffer_size());
    let mut best: Option<Vec<u8>> = None;
    for filter in [png::Filter::NoFilter, png::Filter::Adaptive] {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(color);
        encoder.set_depth(depth);
        encoder.set_compression(png::Compression::High);
        encoder.set_filter(filter);
        if let Some(p) = &palette {
            encoder.set_palette(p.clone());
        }
        if let Some(c) = &clear {
            encoder.set_trns(c.clone());
        }
        match (srgb, gamma) {
            (Some(intent), _) => encoder.set_source_srgb(intent),
            (None, Some(g)) => encoder.set_source_gamma(g),
            (None, None) => {}
        }
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(&points).ok()?;
        writer.finish().ok()?;
        if best.as_ref().is_none_or(|b| out.len() < b.len()) {
            best = Some(out);
        }
    }
    best
}

/// La même photo, sans ses notes : le lieu, l'heure et l'appareil ne regardent que son auteur.
/// Celle qui dit dans quel sens se tenir les garde.
fn jpeg(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut out = bytes.get(..2).filter(|b| *b == [0xff, 0xd8])?.to_vec();
    let mut at = 2;
    loop {
        let [0xff, kind, high, low] = *bytes.get(at..at + 4)? else { return None };
        let end = at + 2 + usize::from(u16::from_be_bytes([high, low]));
        let part = bytes.get(at..end)?;
        match kind {
            // Le début de l'image elle-même : la suite est copiée telle quelle.
            0xda => {
                out.extend_from_slice(bytes.get(at..)?);
                return Some(out);
            }
            0xe1 if part.get(4..10) == Some(b"Exif\0\0") && turned(part.get(10..)?) => return None,
            // Exif et XMP, les notes de Photoshop, un commentaire.
            0xe1 | 0xed | 0xfe => {}
            _ => out.extend_from_slice(part),
        }
        at = end;
    }
}

/// Ces notes Exif demandent-elles de tourner l'image ? Dans le doute, oui.
fn turned(tiff: &[u8]) -> bool {
    let big = match tiff.get(..2) {
        Some(b"MM") => true,
        Some(b"II") => false,
        _ => return true,
    };
    let short = |at: usize| {
        let two = [*tiff.get(at)?, *tiff.get(at + 1)?];
        Some(if big { u16::from_be_bytes(two) } else { u16::from_le_bytes(two) })
    };
    let long = |at: usize| {
        Some(if big {
            (u32::from(short(at)?) << 16) | u32::from(short(at + 2)?)
        } else {
            (u32::from(short(at + 2)?) << 16) | u32::from(short(at)?)
        } as usize)
    };
    let look = || {
        let table = long(4)?;
        for i in 0..usize::from(short(table)?) {
            let entry = table + 2 + i * 12;
            if short(entry)? == 0x0112 {
                return Some(short(entry + 8)? != 1);
            }
        }
        Some(false)
    };
    look().unwrap_or(true)
}

/// Un script sans ses lignes de commentaire ni ses marges. Pour les scripts de RYFLOW et de
/// FACILE seulement : aucun n'a de texte sur plusieurs lignes où une marge compterait.
pub fn script(code: &str) -> String {
    let mut out = String::with_capacity(code.len());
    for line in code.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("//")) {
        out.push_str(line);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(filter: png::Filter, note: bool) -> std::result::Result<Vec<u8>, Box<dyn std::error::Error>> {
        let points: Vec<u8> = (0..64 * 64).flat_map(|i| [(i % 64) as u8 * 4, (i / 64) as u8 * 4, 7]).collect();
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, 64, 64);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_compression(png::Compression::Fast);
        encoder.set_filter(filter);
        if note {
            encoder.add_text_chunk("Author".to_string(), "secret".repeat(40))?;
        }
        encoder.write_header()?.write_image_data(&points)?;
        Ok(out)
    }

    fn points(bytes: &[u8]) -> std::result::Result<Vec<u8>, Box<dyn std::error::Error>> {
        let mut reader = png::Decoder::new(std::io::Cursor::new(bytes)).read_info()?;
        let mut points = vec![0; reader.output_buffer_size().unwrap_or_default()];
        reader.next_frame(&mut points)?;
        Ok(points)
    }

    #[test]
    fn une_image_garde_ses_points() -> std::result::Result<(), Box<dyn std::error::Error>> {
        let before = picture(png::Filter::NoFilter, true)?;
        let after = png(&before).ok_or("pas une image")?;
        assert!(after.len() < before.len() && points(&after)? == points(&before)?);
        assert!(!after.windows(6).any(|w| w == b"secret"));
        assert!(png(b"rien").is_none());
        Ok(())
    }

    #[test]
    fn une_photo_perd_ses_notes() {
        let exif = |sense: u8| {
            [&[0xff, 0xe1, 0, 34][..], b"Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0", &[sense, 0, 0, 0, 0, 0, 0]].concat()
        };
        let photo = |sense| {
            [&[0xff, 0xd8][..], &exif(sense), b"\xff\xfe\0\x08lieu42", b"\xff\xdb\0\x04ab", b"\xff\xda\0\x02image\xff\xd9"].concat()
        };
        assert_eq!(jpeg(&photo(1)).as_deref(), Some(&b"\xff\xd8\xff\xdb\0\x04ab\xff\xda\0\x02image\xff\xd9"[..]));
        assert_eq!(jpeg(&photo(6)), None);
        assert_eq!(jpeg(b"\xff\xd8\xff"), None);
    }

    #[test]
    fn un_script_s_allege() {
        assert_eq!(script("// a\n\n  const x = 1; // b\n    // c\n  f(`//`);\n"), "const x = 1; // b\nf(`//`);\n");
    }
}
