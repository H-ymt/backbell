use std::fs;
use std::path::Path;

const PNG_MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";
const ICO_MAGIC: &[u8] = &[0x00, 0x00, 0x01, 0x00];
const ICNS_MAGIC: &[u8] = b"icns";

fn validate_bundle_icons() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let conf_path = manifest_dir.join("tauri.conf.json");
    println!("cargo:rerun-if-changed=tauri.conf.json");

    let raw = fs::read_to_string(&conf_path)
        .unwrap_or_else(|err| panic!("failed to read {}: {err}", conf_path.display()));
    let conf: serde_json::Value = serde_json::from_str(&raw)
        .unwrap_or_else(|err| panic!("failed to parse {}: {err}", conf_path.display()));

    let Some(icons) = conf
        .get("bundle")
        .and_then(|bundle| bundle.get("icon"))
        .and_then(serde_json::Value::as_array)
    else {
        return;
    };

    for entry in icons {
        let icon = entry
            .as_str()
            .unwrap_or_else(|| panic!("non-string bundle.icon entry in tauri.conf.json: {entry}"));
        println!("cargo:rerun-if-changed={icon}");

        let path = manifest_dir.join(icon);
        let bytes = fs::read(&path).unwrap_or_else(|err| {
            panic!(
                "missing bundle icon '{icon}' referenced by src-tauri/tauri.conf.json ({err}); \
                 add the file under src-tauri/ or remove the entry from bundle.icon"
            )
        });

        let ext = path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(str::to_ascii_lowercase)
            .unwrap_or_default();

        let expected_magic: &[u8] = match ext.as_str() {
            "png" => PNG_MAGIC,
            "ico" => ICO_MAGIC,
            "icns" => ICNS_MAGIC,
            other => panic!(
                "invalid bundle icon '{icon}' in src-tauri/tauri.conf.json: \
                 extension '.{other}' is not recognized by tauri-bundler; \
                 rename the icon to .png, .ico, or .icns and update bundle.icon"
            ),
        };

        if !bytes.starts_with(expected_magic) {
            panic!(
                "invalid bundle icon '{icon}' in src-tauri/tauri.conf.json: \
                 file bytes do not match '.{ext}' format; replace it with a valid .{ext} image"
            );
        }
    }
}

fn main() {
    validate_bundle_icons();
    tauri_build::build()
}
