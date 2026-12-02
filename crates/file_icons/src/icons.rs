use std::sync::LazyLock;

use gpui_shared_string::SharedString;
use rustc_hash::FxHashMap;

use crate::folder_names::FOLDER_NAMES_BY_ICON;

/// The built-in file icon set: Material Icon Theme SVGs under `assets/icons/material/`
/// (drawn in colour by `ui::Icon`), with monochrome chevrons from `assets/icons/file_icons/`.
pub(crate) struct Icons {
    pub(crate) directory: FolderIcons,
    pub(crate) named_directories: FxHashMap<String, FolderIcons>,
    pub(crate) chevron: FolderIcons,
    /// File stem → icon key.
    pub(crate) file_stems: FxHashMap<String, String>,
    /// File suffix → icon key.
    pub(crate) file_suffixes: FxHashMap<String, String>,
    /// Icon key → icon path.
    pub(crate) file_icons: FxHashMap<String, SharedString>,
}

/// Collapsed / expanded icon pair.
#[derive(Clone)]
pub(crate) struct FolderIcons {
    collapsed: SharedString,
    expanded: SharedString,
}

impl FolderIcons {
    pub(crate) fn get(&self, expanded: bool) -> SharedString {
        if expanded { self.expanded.clone() } else { self.collapsed.clone() }
    }
}

const FILE_STEMS_BY_ICON_KEY: &[(&str, &[&str])] =
    &[("docker", &["Containerfile", "Dockerfile", ".dockerignore"]), ("ruby", &["Podfile"]), ("heroku", &["Procfile"])];

const FILE_SUFFIXES_BY_ICON_KEY: &[(&str, &[&str])] = &[
    ("astro", &["astro"]),
    ("audio", &["aac", "flac", "m4a", "mka", "mp3", "ogg", "opus", "wav", "wma", "wv"]),
    ("backup", &["bak"]),
    ("ballerina", &["bal"]),
    ("bicep", &["bicep"]),
    ("bun", &["lockb"]),
    ("c", &["c", "h"]),
    ("cairo", &["cairo"]),
    ("code", &["handlebars", "metadata", "rkt", "scm"]),
    ("coffeescript", &["coffee"]),
    ("cpp", &["c++", "h++", "cc", "cpp", "cppm", "cxx", "hh", "hpp", "hxx", "inl", "ixx"]),
    ("crystal", &["cr", "ecr"]),
    ("csharp", &["cs"]),
    ("csproj", &["csproj"]),
    ("css", &["css", "pcss", "postcss"]),
    ("cue", &["cue"]),
    ("dart", &["dart"]),
    ("diff", &["diff"]),
    ("docker", &["docker-compose.yml", "docker-compose.yaml", "compose.yml", "compose.yaml"]),
    ("document", &["doc", "docx", "mdx", "odp", "ods", "odt", "pdf", "ppt", "pptx", "rtf", "txt", "xls", "xlsx"]),
    ("editorconfig", &["editorconfig"]),
    ("elixir", &["eex", "ex", "exs", "heex", "leex", "neex"]),
    ("elm", &["elm"]),
    ("erlang", &["Emakefile", "app.src", "erl", "escript", "hrl", "rebar.config", "xrl", "yrl"]),
    (
        "eslint",
        &[
            "eslint.config.cjs",
            "eslint.config.cts",
            "eslint.config.js",
            "eslint.config.mjs",
            "eslint.config.mts",
            "eslint.config.ts",
            "eslintrc",
            "eslintrc.js",
            "eslintrc.json",
        ],
    ),
    ("font", &["otf", "ttf", "woff", "woff2"]),
    ("fsharp", &["fs"]),
    ("fsproj", &["fsproj"]),
    ("gitlab", &["gitlab-ci.yml", "gitlab-ci.yaml"]),
    ("gleam", &["gleam"]),
    ("go", &["go", "mod", "work"]),
    ("graphql", &["gql", "graphql", "graphqls"]),
    ("haskell", &["hs"]),
    ("hcl", &["hcl"]),
    (
        "helm",
        &[
            "helmfile.yaml",
            "helmfile.yml",
            "Chart.yaml",
            "Chart.yml",
            "Chart.lock",
            "values.yaml",
            "values.yml",
            "requirements.yaml",
            "requirements.yml",
            "tpl",
        ],
    ),
    ("html", &["htm", "html"]),
    (
        "image",
        &[
            "avif", "bmp", "gif", "heic", "heif", "ico", "j2k", "jfif", "jp2", "jpeg", "jpg", "jxl", "png", "psd",
            "qoi", "svg", "tiff", "webp",
        ],
    ),
    ("ipynb", &["ipynb"]),
    ("java", &["java"]),
    ("javascript", &["cjs", "js", "mjs"]),
    ("json", &["json", "jsonc"]),
    ("julia", &["jl"]),
    ("kdl", &["kdl"]),
    ("kotlin", &["kt"]),
    ("lock", &["lock"]),
    ("log", &["log"]),
    ("lua", &["lua"]),
    ("luau", &["luau"]),
    ("markdown", &["markdown", "md"]),
    ("metal", &["metal"]),
    ("nim", &["nim", "nims", "nimble"]),
    ("nix", &["nix"]),
    ("ocaml", &["ml", "mli", "mlx"]),
    ("odin", &["odin"]),
    ("php", &["php"]),
    (
        "prettier",
        &[
            "prettier.config.cjs",
            "prettier.config.js",
            "prettier.config.mjs",
            "prettierignore",
            "prettierrc",
            "prettierrc.cjs",
            "prettierrc.js",
            "prettierrc.json",
            "prettierrc.json5",
            "prettierrc.mjs",
            "prettierrc.toml",
            "prettierrc.yaml",
            "prettierrc.yml",
        ],
    ),
    ("prisma", &["prisma"]),
    ("puppet", &["pp"]),
    ("python", &["py"]),
    ("r", &["r", "R"]),
    ("react", &["cjsx", "ctsx", "jsx", "mjsx", "mtsx", "tsx"]),
    ("roc", &["roc"]),
    ("ruby", &["rb"]),
    ("rust", &["rs"]),
    ("sass", &["sass", "scss"]),
    ("scala", &["scala", "sc"]),
    ("settings", &["conf", "ini"]),
    ("solidity", &["sol"]),
    (
        "storage",
        &[
            "accdb", "csv", "dat", "db", "dbf", "dll", "fmp", "fp7", "frm", "gdb", "ib", "ldf", "mdb", "mdf", "myd",
            "myi", "pdb", "psv", "RData", "rdata", "sav", "sdf", "sql", "sqlite", "ssv", "tsv",
        ],
    ),
    (
        "stylelint",
        &[
            "stylelint.config.cjs",
            "stylelint.config.js",
            "stylelint.config.mjs",
            "stylelintignore",
            "stylelintrc",
            "stylelintrc.cjs",
            "stylelintrc.js",
            "stylelintrc.json",
            "stylelintrc.mjs",
            "stylelintrc.yaml",
            "stylelintrc.yml",
        ],
    ),
    ("surrealql", &["surql"]),
    ("svelte", &["svelte"]),
    ("swift", &["swift"]),
    ("tcl", &["tcl"]),
    ("template", &["hbs", "plist", "xml"]),
    (
        "terminal",
        &[
            "bash",
            "bash_aliases",
            "bash_login",
            "bash_logout",
            "bash_profile",
            "bashrc",
            "brushrc",
            "fish",
            "nu",
            "profile",
            "ps1",
            "sh",
            "zlogin",
            "zlogout",
            "zprofile",
            "zsh",
            "zsh_aliases",
            "zsh_histfile",
            "zsh_history",
            "zshenv",
            "zshrc",
        ],
    ),
    ("terraform", &["tf", "tfvars"]),
    ("toml", &["toml"]),
    ("typescript", &["cts", "mts", "ts"]),
    ("v", &["v", "vsh", "vv"]),
    (
        "vcs",
        &[
            "COMMIT_EDITMSG",
            "EDIT_DESCRIPTION",
            "MERGE_MSG",
            "NOTES_EDITMSG",
            "TAG_EDITMSG",
            "gitattributes",
            "gitignore",
            "gitkeep",
            "gitmodules",
        ],
    ),
    ("vbproj", &["vbproj"]),
    ("video", &["avi", "m4v", "mkv", "mov", "mp4", "webm", "wmv"]),
    ("vs_sln", &["sln"]),
    ("vs_suo", &["suo"]),
    ("vyper", &["vy", "vyi"]),
    ("wgsl", &["wgsl"]),
    ("yaml", &["yaml", "yml"]),
    ("zig", &["zig"]),
];

/// A mapping of a file type identifier to its corresponding icon.
const FILE_ICONS: &[(&str, &str)] = &[
    ("astro", "icons/material/astro.svg"),
    ("audio", "icons/material/audio.svg"),
    ("backup", "icons/material/file.svg"),
    ("ballerina", "icons/material/ballerina.svg"),
    ("bicep", "icons/material/bicep.svg"),
    ("bun", "icons/material/bun.svg"),
    ("c", "icons/material/c.svg"),
    ("cairo", "icons/material/cairo.svg"),
    ("code", "icons/material/file.svg"),
    ("coffeescript", "icons/material/coffee.svg"),
    ("cpp", "icons/material/cpp.svg"),
    ("crystal", "icons/material/crystal.svg"),
    ("csharp", "icons/material/csharp.svg"),
    ("csproj", "icons/material/visualstudio.svg"),
    ("css", "icons/material/css.svg"),
    ("cue", "icons/material/cue.svg"),
    ("dart", "icons/material/dart.svg"),
    ("default", "icons/material/file.svg"),
    ("diff", "icons/material/diff.svg"),
    ("docker", "icons/material/docker.svg"),
    ("document", "icons/material/document.svg"),
    ("editorconfig", "icons/material/editorconfig.svg"),
    ("elixir", "icons/material/elixir.svg"),
    ("elm", "icons/material/elm.svg"),
    ("erlang", "icons/material/erlang.svg"),
    ("eslint", "icons/material/eslint.svg"),
    ("font", "icons/material/font.svg"),
    ("fsharp", "icons/material/fsharp.svg"),
    ("fsproj", "icons/material/visualstudio.svg"),
    ("gitlab", "icons/material/gitlab.svg"),
    ("gleam", "icons/material/gleam.svg"),
    ("go", "icons/material/go.svg"),
    ("graphql", "icons/material/graphql.svg"),
    ("haskell", "icons/material/haskell.svg"),
    ("hcl", "icons/material/hcl.svg"),
    ("helm", "icons/material/helm.svg"),
    ("heroku", "icons/material/heroku.svg"),
    ("html", "icons/material/html.svg"),
    ("image", "icons/material/image.svg"),
    ("ipynb", "icons/material/jupyter.svg"),
    ("java", "icons/material/java.svg"),
    ("javascript", "icons/material/javascript.svg"),
    ("json", "icons/material/json.svg"),
    ("julia", "icons/material/julia.svg"),
    ("kdl", "icons/material/file.svg"),
    ("kotlin", "icons/material/kotlin.svg"),
    ("lock", "icons/material/lock.svg"),
    ("log", "icons/material/log.svg"),
    ("lua", "icons/material/lua.svg"),
    ("luau", "icons/material/luau.svg"),
    ("markdown", "icons/material/markdown.svg"),
    ("metal", "icons/material/file.svg"),
    ("nim", "icons/material/nim.svg"),
    ("nix", "icons/material/nix.svg"),
    ("ocaml", "icons/material/ocaml.svg"),
    ("odin", "icons/material/odin.svg"),
    ("php", "icons/material/php.svg"),
    ("prettier", "icons/material/prettier.svg"),
    ("prisma", "icons/material/prisma.svg"),
    ("puppet", "icons/material/puppet.svg"),
    ("python", "icons/material/python.svg"),
    ("r", "icons/material/r.svg"),
    ("react", "icons/material/react.svg"),
    ("roc", "icons/material/file.svg"),
    ("ruby", "icons/material/ruby.svg"),
    ("rust", "icons/material/rust.svg"),
    ("sass", "icons/material/sass.svg"),
    ("scala", "icons/material/scala.svg"),
    ("settings", "icons/material/settings.svg"),
    ("solidity", "icons/material/solidity.svg"),
    ("storage", "icons/material/database.svg"),
    ("stylelint", "icons/material/stylelint.svg"),
    ("surrealql", "icons/material/file.svg"),
    ("svelte", "icons/material/svelte.svg"),
    ("swift", "icons/material/swift.svg"),
    ("tcl", "icons/material/tcl.svg"),
    ("template", "icons/material/xml.svg"),
    ("terminal", "icons/material/console.svg"),
    ("terraform", "icons/material/terraform.svg"),
    ("toml", "icons/material/toml.svg"),
    ("typescript", "icons/material/typescript.svg"),
    ("v", "icons/material/vlang.svg"),
    ("vbproj", "icons/material/visualstudio.svg"),
    ("vcs", "icons/material/git.svg"),
    ("video", "icons/material/video.svg"),
    ("vs_sln", "icons/material/visualstudio.svg"),
    ("vs_suo", "icons/material/visualstudio.svg"),
    ("vyper", "icons/material/file.svg"),
    ("wgsl", "icons/material/file.svg"),
    ("yaml", "icons/material/yaml.svg"),
    ("zig", "icons/material/zig.svg"),
];

/// Returns a mapping of file associations to icon keys.
fn icon_keys_by_association(associations_by_icon_key: &[(&str, &[&str])]) -> FxHashMap<String, String> {
    let mut icon_keys_by_association = FxHashMap::default();
    for (icon_key, associations) in associations_by_icon_key {
        for association in *associations {
            icon_keys_by_association.insert(association.to_string(), icon_key.to_string());
        }
    }

    icon_keys_by_association
}

/// Lowercase folder name → icons, with Material's `.x`, `_x`, `-x` and `__x__` variants of each name.
fn named_directories() -> FxHashMap<String, FolderIcons> {
    let mut named_directories = FxHashMap::default();
    for (icon, names) in FOLDER_NAMES_BY_ICON {
        let icons = FolderIcons {
            collapsed: format!("icons/material/{icon}.svg").into(),
            expanded: format!("icons/material/{icon}-open.svg").into(),
        };
        for name in *names {
            let name = name.to_lowercase();
            for (prefix, suffix) in [("", ""), (".", ""), ("_", ""), ("-", ""), ("__", "__")] {
                named_directories.insert(format!("{prefix}{name}{suffix}"), icons.clone());
            }
        }
    }
    named_directories
}

pub(crate) static ICONS: LazyLock<Icons> = LazyLock::new(|| Icons {
    directory: FolderIcons {
        collapsed: "icons/material/folder.svg".into(),
        expanded: "icons/material/folder-open.svg".into(),
    },
    named_directories: named_directories(),
    chevron: FolderIcons {
        collapsed: "icons/file_icons/chevron_right.svg".into(),
        expanded: "icons/file_icons/chevron_down.svg".into(),
    },
    file_stems: icon_keys_by_association(FILE_STEMS_BY_ICON_KEY),
    file_suffixes: icon_keys_by_association(FILE_SUFFIXES_BY_ICON_KEY),
    file_icons: FILE_ICONS.iter().map(|(ty, path)| (ty.to_string(), (*path).into())).collect(),
});
