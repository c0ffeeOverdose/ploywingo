use sha2::{Digest, Sha256};
use std::{env, fs, io, path::Path};

const FAMILIES: &[(&str, &str)] = &[
    ("Segoe UI", "LINE Seed Sans TH"),
    ("Segoe UI Variable", "LINE Seed Sans TH"),
    ("Segoe UI Semibold", "LINE Seed Sans TH"),
    ("Leelawadee UI", "LINE Seed Sans TH"),
    ("Tahoma", "LINE Seed Sans TH"),
    ("Arial", "Liberation Sans"),
    ("Segoe UI Emoji", "Noto Emoji"),
    ("Meiryo", "Noto Sans CJK JP"),
];

fn cache_tag(fonts: &Path) -> io::Result<String> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(fonts)? {
        let path = entry?.path();
        let meta = path.metadata()?;
        if meta.is_file() {
            entries.push(format!(
                "{}:{}",
                path.file_name().unwrap().display(),
                meta.len()
            ));
        }
    }
    entries.sort();
    Ok(format!("{:x}", Sha256::digest(entries.join("\n")))[..12].to_owned())
}

fn generate(dest: &Path) -> io::Result<()> {
    let tag = cache_tag(&dest.join("../fonts"))?;
    let mut xml = format!(
        r#"<fontconfig>
<dir>/app/share/fonts</dir>
<dir>/usr/share/fonts/liberation-fonts</dir>
<dir>/usr/share/fonts/dejavu</dir>
<dir>/app/share/wine/fonts</dir>
<cachedir prefix="xdg">fontconfig/ploywingo-{tag}</cachedir>
<match target="font">
<edit name="antialias" mode="assign"><bool>true</bool></edit>
<edit name="rgba" mode="assign"><const>rgb</const></edit>
<edit name="hintstyle" mode="assign"><const>hintslight</const></edit>
</match>
<match target="pattern">
<test name="family"><string>Segoe UI Semibold</string></test>
<edit name="weight" mode="assign"><const>demibold</const></edit>
</match>
"#
    );
    let mut reg = "\u{feff}Windows Registry Editor Version 5.00\r\n\r\n[HKEY_CURRENT_USER\\Software\\Wine\\Fonts\\Replacements]\r\n".to_owned();
    for (name, replacement) in FAMILIES {
        xml.push_str(&format!(
            r#"<match target="pattern">
<test name="family" qual="any"><string>{name}</string></test>
<edit name="family" mode="assign" binding="strong"><string>{replacement}</string></edit>
</match>
"#
        ));
        reg.push_str(&format!("\"{name}\"=\"{replacement}\"\r\n"));
    }
    reg.push_str(
        "\r\n[HKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize]\r\n\
         \"AppsUseLightTheme\"=dword:00000000\r\n",
    );
    xml.push_str("</fontconfig>\n");
    fs::write(dest.join("fonts.conf"), xml)?;
    let bytes: Vec<u8> = reg.encode_utf16().flat_map(u16::to_le_bytes).collect();
    fs::write(dest.join("fonts.reg"), bytes)
}

fn main() -> io::Result<()> {
    let dir = env::args_os().nth(1).expect("usage: font-config DATA_DIR");
    generate(Path::new(&dir))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wine_and_fontconfig_share_replacements() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let data = dir.path().join("data");
        fs::create_dir(&data)?;
        fs::create_dir(dir.path().join("fonts"))?;
        generate(&data)?;
        let xml = fs::read_to_string(data.join("fonts.conf"))?;
        let bytes = fs::read(data.join("fonts.reg"))?;
        assert!(bytes.starts_with(&[0xff, 0xfe]));
        let (words, remainder) = bytes.as_chunks::<2>();
        assert!(remainder.is_empty());
        let reg = String::from_utf16(
            &words
                .iter()
                .copied()
                .map(u16::from_le_bytes)
                .collect::<Vec<_>>(),
        )
        .unwrap();
        assert!(reg.contains("\"AppsUseLightTheme\"=dword:00000000"));
        for (family, replacement) in FAMILIES {
            assert!(
                xml.split("</match>")
                    .any(|rule| rule.contains(&format!(">{family}<"))
                        && rule.contains(&format!(">{replacement}<")))
            );
            assert!(reg.contains(&format!("\"{family}\"=\"{replacement}\"\r\n")));
        }
        Ok(())
    }

    #[test]
    fn changing_fonts_invalidates_cache() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let font = dir.path().join("regular.ttf");
        fs::write(&font, "first")?;
        let old = cache_tag(dir.path())?;
        fs::write(&font, "changed-font")?;
        assert_ne!(old, cache_tag(dir.path())?);
        Ok(())
    }
}
