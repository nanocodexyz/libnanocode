use std::{collections::BTreeMap, path::PathBuf, sync::Arc, time::Duration};

use sdk::{
    ClaudeClient, ClaudeModel, HarnessFamily, Model, ModelSelection, OpenAi, ServiceTier, Thinking,
    Tools,
    agent::ExecutionEnvironment,
    claude::ClaudeEnvironment,
    codex::{OpenAiAuth, transport::ResponsesTransport},
};
use serde::Deserialize;

use crate::{
    files::NativeFiles,
    http::{Headers, Transport},
};

pub const ANTHROPIC_API: &str = "https://api.anthropic.com/v1";
pub const OPENAI_API: &str = "https://api.openai.com/v1";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
const IDLE_TIMEOUT: Duration = Duration::from_secs(300);

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    #[default]
    Claude,
    Codex,
}

impl Provider {
    fn default_model(self) -> ModelSelection {
        match self {
            Self::Claude => ModelSelection::Claude(ClaudeModel::Haiku55),
            Self::Codex => ModelSelection::Codex(Model::Luna),
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Auth {
    ApiKey(String),
    Headers(BTreeMap<String, String>),
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WorkspaceTools {
    All,
    Files,
    #[default]
    None,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Environment {
    #[serde(default)]
    pub cwd: Option<String>,
    #[serde(default)]
    pub shell: Option<String>,
    #[serde(default)]
    pub timezone: Option<String>,
    #[serde(default)]
    pub date: Option<String>,
    #[serde(default)]
    pub project_instructions: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fork {
    pub session: String,
    #[serde(default)]
    pub checkpoint: Option<sdk::SessionCheckpoint>,
    #[serde(default)]
    pub before: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Configuration {
    pub session_id: String,
    #[serde(default)]
    pub provider: Provider,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub thinking: Option<String>,
    #[serde(default)]
    pub service_tier: Option<ServiceTier>,
    #[serde(default)]
    pub instructions: Option<String>,
    #[serde(default)]
    pub endpoint: Option<String>,
    pub auth: Auth,
    #[serde(default)]
    pub max_tokens: Option<u32>,
    #[serde(default)]
    pub subagents: Option<bool>,
    #[serde(default)]
    pub workspace: Option<PathBuf>,
    #[serde(default)]
    pub workspace_tools: WorkspaceTools,
    #[serde(default)]
    pub tools: Vec<crate::tools::HostTool>,
    #[serde(default)]
    pub web_search: bool,
    #[serde(default)]
    pub stream_tool_input: bool,
    #[serde(default)]
    pub live_deltas: bool,
    #[serde(default)]
    pub event_coalesce_ms: u64,
    #[serde(default)]
    pub environment: Option<Environment>,
    #[serde(default)]
    pub fork: Option<Fork>,
}

impl Configuration {
    pub fn model(&self) -> Result<ModelSelection, String> {
        let Some(model) = self
            .model
            .as_deref()
            .filter(|model| !model.trim().is_empty())
        else {
            return Ok(self.provider.default_model());
        };
        let selection = match self.provider {
            Provider::Claude => model.parse::<ClaudeModel>().map_or_else(
                |_| ModelSelection::new(HarnessFamily::Claude, model),
                ModelSelection::Claude,
            ),
            Provider::Codex => model
                .parse::<Model>()
                .map(ModelSelection::Codex)
                .map_err(|error| format!("model {model}: {error}"))?,
        };
        selection
            .validate()
            .map_err(|error| format!("model {model}: {error}"))?;
        Ok(selection)
    }

    pub fn thinking(&self) -> Result<Option<Thinking>, String> {
        self.thinking.as_deref().map(str::parse).transpose()
    }

    pub fn claude_environment(&self) -> Option<ClaudeEnvironment> {
        let environment = self.environment.as_ref()?;
        let mut claude = ClaudeEnvironment::new();
        if let Some(cwd) = environment
            .cwd
            .as_deref()
            .or(self.workspace_text().as_deref())
        {
            claude = claude.working_directory(cwd);
        }
        if let Some(shell) = &environment.shell {
            claude = claude.shell(shell.as_str());
        }
        if let Some(text) = &environment.project_instructions {
            claude = claude.project_instructions(text.as_str());
        }
        Some(claude)
    }

    pub fn codex_environment(&self) -> Option<ExecutionEnvironment> {
        let environment = self.environment.as_ref()?;
        let timezone: Arc<str> = environment.timezone.as_deref().unwrap_or("Etc/UTC").into();
        let mut codex = match &environment.date {
            Some(date) => ExecutionEnvironment::new(date.as_str(), timezone),
            None => ExecutionEnvironment::dated(timezone, crate::files::today),
        };
        if let Some(cwd) = environment
            .cwd
            .as_deref()
            .or(self.workspace_text().as_deref())
        {
            codex = codex.working_directory(cwd);
        }
        if let Some(shell) = &environment.shell {
            codex = codex.shell(shell.as_str());
        }
        if let Some(text) = &environment.project_instructions {
            codex = codex.project_instructions(text.as_str());
        }
        Some(codex)
    }

    fn workspace_text(&self) -> Option<String> {
        self.workspace
            .as_ref()
            .map(|path| path.to_string_lossy().into_owned())
    }

    pub fn workspace_tools(&self, family: Provider) -> Result<Tools, String> {
        let workspace = self.workspace.clone();
        let files = Arc::new(NativeFiles);
        let tools = match (workspace, self.workspace_tools, family) {
            (Some(root), WorkspaceTools::All, Provider::Claude) => {
                return sdk::claude::runner_tools(root).map_err(|error| error.to_string());
            }
            (Some(_), WorkspaceTools::All, Provider::Codex) => Tools::builder()
                .web_search(false)
                .image_generation(false)
                .build(),
            (Some(root), WorkspaceTools::Files, Provider::Claude) => {
                sdk::claude::host_file_tools(root, files)
            }
            (Some(root), WorkspaceTools::Files, Provider::Codex) => {
                sdk::codex_tools::host_file_tools(root, files)
            }
            _ => Tools::builder().without_defaults().build(),
        };
        tools.map_err(|error| error.to_string())
    }
}

pub fn claude_client(config: &Configuration) -> Result<ClaudeClient, String> {
    let base = config.endpoint.as_deref().unwrap_or(ANTHROPIC_API);
    Ok(match &config.auth {
        Auth::ApiKey(key) => {
            ClaudeClient::messages_api(base, key.as_str(), CONNECT_TIMEOUT, IDLE_TIMEOUT)
                .map_err(|error| error.to_string())?
        }
        Auth::Headers(headers) => ClaudeClient::with_auth_headers(
            Default::default(),
            messages_url(base),
            header_map(headers)?,
        ),
    })
}

pub fn codex_client(config: &Configuration, model: Model) -> Result<OpenAi, String> {
    let builder = match &config.auth {
        Auth::ApiKey(key) => {
            let client = nanocode_http::ClientBuilder::new()
                .connect_timeout(CONNECT_TIMEOUT)
                .read_timeout(IDLE_TIMEOUT)
                .build()
                .map_err(|error| error.to_string())?;
            let builder = OpenAi::builder(OpenAiAuth::api_key(key.as_str())).http_client(client);
            match config.endpoint.as_deref() {
                Some(base) => builder.api_base_url(base),
                None => builder,
            }
        }
        Auth::Headers(headers) => OpenAi::builder(OpenAiAuth::gateway_managed())
            .api_base_url(config.endpoint.as_deref().unwrap_or(OPENAI_API))
            .transport(ResponsesTransport::Https)
            .http_layer(Headers(header_map(headers)?)),
    };
    builder
        .model(model)
        .raw_api_events(false)
        .tool_input_deltas(config.stream_tool_input)
        .build()
        .map_err(|error| error.to_string())
}

pub fn codex_web_search(config: &Configuration) -> Result<Arc<dyn sdk::Tool>, String> {
    let base = config.endpoint.as_deref().unwrap_or(OPENAI_API);
    let headers = match &config.auth {
        Auth::Headers(headers) => header_map(headers)?,
        Auth::ApiKey(key) => {
            let mut headers = nanocode_http::types::HeaderMap::new();
            let mut value =
                nanocode_http::types::header::HeaderValue::from_str(&format!("Bearer {key}"))
                    .map_err(|error| error.to_string())?;
            value.set_sensitive(true);
            headers.insert(nanocode_http::types::header::AUTHORIZATION, value);
            headers
        }
    };
    let transport: Arc<dyn sdk::codex::transport::host::HostTransport> =
        Arc::new(Transport::new(Headers(headers)));
    Ok(Arc::new(sdk::codex_tools::web_search_tool(
        base, None, transport,
    )))
}

fn messages_url(base: &str) -> String {
    let base = base.trim_end_matches('/');
    if base.ends_with("/messages") {
        base.to_owned()
    } else {
        format!("{base}/messages")
    }
}

fn header_map(
    headers: &BTreeMap<String, String>,
) -> Result<nanocode_http::types::HeaderMap, String> {
    use nanocode_http::types::header::{HeaderName, HeaderValue};
    let mut map = nanocode_http::types::HeaderMap::new();
    for (name, value) in headers {
        let name = HeaderName::from_bytes(name.as_bytes()).map_err(|error| error.to_string())?;
        let mut value = HeaderValue::from_str(value).map_err(|error| error.to_string())?;
        value.set_sensitive(true);
        map.insert(name, value);
    }
    Ok(map)
}
