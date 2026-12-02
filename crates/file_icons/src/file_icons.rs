mod folder_names;
mod icons;

use std::path::Path;
use std::str;

use gpui::App;
use gpui_shared_string::SharedString;
use util::paths::PathExt as _;

use crate::icons::ICONS;

/// File and folder icons for panels and pickers, from the built-in set in `icons.rs`.
#[derive(Debug)]
pub struct FileIcons;

impl FileIcons {
    pub fn get_icon(path: &Path, cx: &App) -> Option<SharedString> {
        let get_icon_from_suffix = |suffix: &str| -> Option<SharedString> {
            let typ = ICONS.file_stems.get(suffix).or_else(|| ICONS.file_suffixes.get(suffix))?;
            Self::get_icon_for_type(typ, cx)
        };
        // TODO: Associate a type with the languages and have the file's language
        //       override these associations

        if let Some(mut typ) = path.file_name().and_then(|typ| typ.to_str()) {
            // check if file name is in suffixes
            // e.g. catch file named `eslint.config.js` instead of `.eslint.config.js`
            let maybe_path = get_icon_from_suffix(typ);
            if maybe_path.is_some() {
                return maybe_path;
            }

            let mut first_prefix = None;
            while let Some((prefix, suffix)) = typ.split_once('.') {
                first_prefix.get_or_insert(prefix);
                let maybe_path = get_icon_from_suffix(suffix);
                if maybe_path.is_some() {
                    return maybe_path;
                }
                typ = suffix;
            }
            if let Some(prefix) = first_prefix.and_then(get_icon_from_suffix) {
                // check if stem (before first dot) is in stems
                // e.g. catch file named `Dockerfile.prod` or `Podfile.lock`
                return Some(prefix);
            }
        }

        // handle cases where the file extension is made up of multiple important
        // parts (e.g Component.stories.tsx) that refer to an alternative icon style
        if let Some(suffix) = path.multiple_extensions() {
            let maybe_path = get_icon_from_suffix(suffix.as_str());
            if maybe_path.is_some() {
                return maybe_path;
            }
        }

        // primary case: check if the files extension or the hidden file name
        // matches some icon path
        if let Some(suffix) = path.extension_or_hidden_file_name() {
            let maybe_path = get_icon_from_suffix(suffix);
            if maybe_path.is_some() {
                return maybe_path;
            }
        }

        // this _should_ only happen when the file is hidden (has leading '.')
        // and is not a "special" file we have an icon (e.g. not `.eslint.config.js`)
        // that should be caught above. In the remaining cases, we want to check
        // for a normal supported extension e.g. `.data.json` -> `json`
        let extension = path.extension().and_then(|ext| ext.to_str());
        if let Some(extension) = extension {
            let maybe_path = get_icon_from_suffix(extension);
            if maybe_path.is_some() {
                return maybe_path;
            }
        }
        Self::get_icon_for_type("default", cx)
    }

    fn get_icon_for_type(typ: &str, _cx: &App) -> Option<SharedString> {
        ICONS.file_icons.get(typ).cloned()
    }

    pub fn get_folder_icon(expanded: bool, path: &Path, _cx: &App) -> Option<SharedString> {
        Some(Self::folder_icon(expanded, path))
    }

    fn folder_icon(expanded: bool, path: &Path) -> SharedString {
        let dirs = &ICONS.named_directories;
        let name = path.file_name().and_then(|name| name.to_str()).map_or("", str::trim);
        let named = if name.is_empty() {
            None
        } else {
            // Names match case-insensitively, as in VS Code; skip the allocation for lowercase names.
            dirs.get(name).or_else(|| dirs.get(&name.to_lowercase())).or_else(|| {
                // A few names are `parent/name`, e.g. `.github/workflows`.
                let parent = path.parent()?.file_name()?.to_str()?;
                dirs.get(&format!("{parent}/{name}").to_lowercase())
            })
        };
        named.unwrap_or(&ICONS.directory).get(expanded)
    }

    pub fn get_chevron_icon(expanded: bool, _cx: &App) -> Option<SharedString> {
        Some(ICONS.chevron.get(expanded))
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use crate::FileIcons;
    use crate::icons::ICONS;

    #[test]
    fn every_icon_is_an_embedded_material_svg() {
        for path in ICONS.file_icons.values().chain([&ICONS.directory.get(false), &ICONS.directory.get(true)]) {
            assert!(path.starts_with("icons/material/"), "{path}");
            let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets").join(path.as_ref());
            assert!(file.exists(), "{path}");
        }
    }

    #[test]
    fn every_named_directory_icon_exists() {
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        for icons in ICONS.named_directories.values() {
            for path in [icons.get(false), icons.get(true)] {
                assert!(assets.join(path.as_ref()).exists(), "{path}");
            }
        }
    }

    #[test]
    fn folder_icon_matches_name_variants_and_case() {
        let src = |name: &str, expanded| FileIcons::folder_icon(expanded, Path::new(name));
        assert_eq!(src("src", false).as_ref(), "icons/material/folder-src.svg");
        assert_eq!(src("project/SRC", true).as_ref(), "icons/material/folder-src-open.svg");
        for name in [".github", "_src", "-src", "__src__", "META-INF", "meta-inf"] {
            assert_ne!(src(name, false).as_ref(), "icons/material/folder.svg", "{name}");
        }
        assert_eq!(src(".github/workflows", false).as_ref(), "icons/material/folder-gh-workflows.svg");
        assert_eq!(src("a/.github/ISSUE_TEMPLATE", false).as_ref(), "icons/material/folder-template.svg");
        assert_eq!(src("not-a-known-folder", false).as_ref(), "icons/material/folder.svg");
        assert_eq!(src("not-a-known-folder", true).as_ref(), "icons/material/folder-open.svg");
    }

    #[test]
    fn every_association_has_an_icon() {
        for key in ICONS.file_stems.values().chain(ICONS.file_suffixes.values()) {
            assert!(ICONS.file_icons.contains_key(key), "{key}");
        }
    }
}
