use serde::{Deserialize, Serialize};
use zed_extension_api::{self as zed, GithubReleaseOptions, LanguageServerId, Result};

// ─── Constants ─────────────────────────────────────────────────────────────

const GITHUB_REPO: &str = "EdexLabs/ForgeLSP";

// ─── forgeconfig.json types ────────────────────────────────────────────────

#[derive(Debug, Serialize, Deserialize, Default)]
struct ForgeConfigJson {
    #[serde(default)]
    extensions: Vec<serde_json::Value>,

    #[serde(default)]
    custom_functions_path: Option<serde_json::Value>,

    #[serde(default)]
    custom_functions_json: Option<String>,

    #[serde(default)]
    custom_colors: Option<Vec<String>>,
}

#[derive(Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct MetadataUrlConfig {
    extension: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    functions: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    enums: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    events: Option<String>,
}

#[derive(Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct LspInitOptions {
    #[serde(skip_serializing_if = "Option::is_none")]
    metadata_urls: Option<Vec<MetadataUrlConfig>>,

    #[serde(skip_serializing_if = "Option::is_none")]
    custom_functions_path: Option<serde_json::Value>,

    #[serde(skip_serializing_if = "Option::is_none")]
    custom_functions_json: Option<String>,

    #[serde(skip_serializing_if = "Option::is_none")]
    custom_colors: Option<Vec<String>>,

    #[serde(skip_serializing_if = "Option::is_none")]
    cache_path: Option<String>,

    #[serde(skip_serializing_if = "Option::is_none")]
    enable_zed_tokens: Option<bool>,
}

// ─── Extension state ───────────────────────────────────────────────────────

struct ForgeExtension {
    cached_binary_path: Option<String>,
}

// ─── Platform helpers ──────────────────────────────────────────────────────

fn platform_asset_name() -> Result<String> {
    let (os, arch) = zed::current_platform();
    let name = match (os, arch) {
        (zed::Os::Linux, zed::Architecture::Aarch64) => "ForgeLSP-linux-aarch64",
        (zed::Os::Linux, _) => "ForgeLSP-linux-x86_64",
        (zed::Os::Mac, zed::Architecture::Aarch64) => "ForgeLSP-macos-aarch64",
        (zed::Os::Mac, _) => "ForgeLSP-macos-x86_64",
        (zed::Os::Windows, _) => "ForgeLSP-windows-x86_64.exe",
    };
    Ok(name.to_string())
}

fn is_windows() -> bool {
    matches!(zed::current_platform().0, zed::Os::Windows)
}

fn binary_dest_name() -> &'static str {
    if is_windows() {
        "ForgeLSP.exe"
    } else {
        "ForgeLSP"
    }
}

// ─── shell_env helper ──────────────────────────────────────────────────────

/// shell_env() returns Vec<(String, String)> — iterate to find a key.
fn env_get<'a>(env: &'a [(String, String)], key: &str) -> Option<&'a str> {
    env.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

// ─── forgeconfig.json helpers ──────────────────────────────────────────────

fn expand_github_shorthand(shorthand: &str) -> Option<MetadataUrlConfig> {
    let rest = shorthand.strip_prefix("github:")?;
    let slash = rest.find('/')?;
    let user = &rest[..slash];
    let rest = &rest[slash + 1..];
    let hash = rest.find('#')?;
    let repo = &rest[..hash];
    let branch = &rest[hash + 1..];

    let base = format!(
        "https://raw.githubusercontent.com/{}/{}/{}/metadata",
        user, repo, branch
    );

    Some(MetadataUrlConfig {
        extension: format!("{}/{}", user, repo),
        functions: Some(format!("{}/functions.json", base)),
        enums: Some(format!("{}/enums.json", base)),
        events: Some(format!("{}/events.json", base)),
    })
}

fn read_forge_config(worktree: &zed::Worktree) -> Option<LspInitOptions> {
    let config_text = worktree.read_text_file("forgeconfig.json").ok()?;
    let config: ForgeConfigJson = serde_json::from_str(&config_text).ok()?;

    let mut opts = LspInitOptions::default();

    if !config.extensions.is_empty() {
        let mut urls: Vec<MetadataUrlConfig> = Vec::new();
        for entry in &config.extensions {
            if let Some(s) = entry.as_str() {
                if let Some(meta) = expand_github_shorthand(s) {
                    urls.push(meta);
                }
            } else if let Some(obj) = entry.as_object() {
                if let Some(ext) = obj.get("extension").and_then(|v| v.as_str()) {
                    urls.push(MetadataUrlConfig {
                        extension: ext.to_string(),
                        functions: obj
                            .get("functions")
                            .and_then(|v| v.as_str())
                            .map(String::from),
                        enums: obj.get("enums").and_then(|v| v.as_str()).map(String::from),
                        events: obj.get("events").and_then(|v| v.as_str()).map(String::from),
                    });
                }
            }
        }
        if !urls.is_empty() {
            opts.metadata_urls = Some(urls);
        }
    }

    if let Some(cfp) = config.custom_functions_path {
        opts.custom_functions_path = Some(cfp);
    }
    if let Some(cfj) = config.custom_functions_json {
        opts.custom_functions_json = Some(cfj);
    }
    if let Some(cc) = config.custom_colors {
        if !cc.is_empty() {
            opts.custom_colors = Some(cc);
        }
    }
    Some(opts)
}

// ─── Binary management ─────────────────────────────────────────────────────

impl ForgeExtension {
    fn resolve_binary(
        &mut self,
        language_server_id: &LanguageServerId,
        worktree: &zed::Worktree,
    ) -> Result<String> {
        // 1. Honour FORGELSP_BINARY / FORGE_LSP_BINARY environment overrides.
        let env = worktree.shell_env();
        if let Some(custom) =
            env_get(&env, "FORGELSP_BINARY").or_else(|| env_get(&env, "FORGE_LSP_BINARY"))
        {
            return Ok(custom.to_string());
        }

        // 2. Use the built-in GitHub release helper — no manual HTTP needed.
        let release = zed::latest_github_release(
            GITHUB_REPO,
            GithubReleaseOptions {
                require_assets: true,
                pre_release: false,
            },
        )?;

        let asset_name = platform_asset_name()?;
        let dest_name = binary_dest_name();

        // 3. If we already have the binary for this release version, reuse it.
        if let Some(ref cached_path) = self.cached_binary_path {
            if cached_path == dest_name {
                return Ok(cached_path.clone());
            }
        }

        // 4. Locate the correct asset in the release.
        let asset = release
            .assets
            .iter()
            .find(|a| a.name == asset_name)
            .ok_or_else(|| {
                format!(
                    "No asset '{}' found in release {}",
                    asset_name, release.version
                )
            })?;

        // 5. Download into the extension working directory.
        zed::set_language_server_installation_status(
            language_server_id,
            &zed::LanguageServerInstallationStatus::Downloading,
        );

        zed::download_file(
            &asset.download_url,
            dest_name,
            zed::DownloadedFileType::Uncompressed,
        )
        .map_err(|e| format!("Failed to download ForgeLSP: {}", e))?;

        // 6. Make executable on non-Windows.
        if !is_windows() {
            zed::make_file_executable(dest_name)?;
        }

        zed::set_language_server_installation_status(
            language_server_id,
            &zed::LanguageServerInstallationStatus::None,
        );

        self.cached_binary_path = Some(dest_name.to_string());
        Ok(dest_name.to_string())
    }
}

// ─── Zed Extension trait ───────────────────────────────────────────────────

impl zed::Extension for ForgeExtension {
    fn new() -> Self {
        Self {
            cached_binary_path: None,
        }
    }

    fn language_server_command(
        &mut self,
        language_server_id: &LanguageServerId,
        worktree: &zed::Worktree,
    ) -> Result<zed::Command> {
        let binary_path = self.resolve_binary(language_server_id, worktree)?;

        Ok(zed::Command {
            command: binary_path,
            args: vec![],
            env: vec![],
        })
    }

    fn language_server_initialization_options(
        &mut self,
        _language_server_id: &LanguageServerId,
        worktree: &zed::Worktree,
    ) -> Result<Option<serde_json::Value>> {
        let mut opts = read_forge_config(worktree).unwrap_or_default();

        opts.cache_path = Some("metadata.json".to_string());

        let value = serde_json::to_value(&opts)
            .map_err(|e| format!("Failed to serialize init options: {}", e))?;

        Ok(Some(value))
    }

    fn language_server_workspace_configuration(
        &mut self,
        _language_server_id: &LanguageServerId,
        _worktree: &zed::Worktree,
    ) -> Result<Option<serde_json::Value>> {
        Ok(None)
    }
}

zed::register_extension!(ForgeExtension);
