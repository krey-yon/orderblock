---
title: Hermes — provider and connector source research
lang: en
---

~~~hero
{
  "title": "Hermes gets breadth from registries, adapters and discovery",
  "body": "Nous Research Hermes Agent · code inspected at commit 14c58b599d9c683feab93f99598cd48060aff219 · 30 November 2026. These inventories describe upstream declarations; no provider credentials or live inference tests were used.",
  "tags": [
    "Source-pinned research",
    "Inference ≠ tools ≠ channels",
    "Not Strivon support claims"
  ]
}
~~~

~~~metrics
{
  "items": [
    {
      "label": "Bundled model-provider directories",
      "value": "38",
      "note": "Plugin folders/manifests at pinned commit"
    },
    {
      "label": "Concrete profile declarations",
      "value": "45",
      "note": "AST inventory; includes variants and a hidden profile"
    },
    {
      "label": "Static auth rows",
      "value": "34",
      "note": "Before plugin mirroring; overlapping inventory"
    },
    {
      "label": "Bundled platform manifests",
      "value": "21",
      "note": "Separate from inference providers"
    }
  ]
}
~~~

~~~splitPanel
{
  "title": "Count each layer separately",
  "variant": "3col",
  "items": [
    {
      "title": "Inference providers",
      "body": "A provider profile supplies identity, endpoints, credentials, models and request quirks. Profiles, auth rows, aliases and model catalog brands overlap; the counts must not be added together."
    },
    {
      "title": "Tools and MCP",
      "body": "Web search, browser, image/video and MCP tools extend agent actions. An inference key does not automatically configure tool services; tool access needs separate credentials and permissions."
    },
    {
      "title": "Messaging platforms",
      "body": "Channels bring messages into Hermes. Gateway enum has 16 static entries, including local/API/webhooks/relay; plugin platforms add dynamic names. Neither count is a tested messaging-product total."
    }
  ]
}
~~~

~~~flow
{
  "title": "One declaration feeds the whole provider lifecycle",
  "nodes": [
    {
      "label": "Plugin discovery",
      "note": "bundled and user registry"
    },
    {
      "label": "Identity",
      "note": "canonical name + aliases"
    },
    {
      "label": "Model catalog",
      "note": "models.dev + overlays + profiles"
    },
    {
      "label": "Setup / auth",
      "note": "shared selection and credentials"
    },
    {
      "label": "Runtime",
      "note": "protocol + request quirks"
    },
    {
      "label": "Diagnostics",
      "note": "same provider identity"
    }
  ]
}
~~~

~~~matrix
{
  "title": "The files that explain the architecture",
  "search": true,
  "sortable": true,
  "columns": [
    {
      "key": "0",
      "label": "Pinned file"
    },
    {
      "key": "1",
      "label": "Responsibility"
    },
    {
      "key": "2",
      "label": "Why Strivon should care"
    }
  ],
  "rows": [
    {
      "0": "[providers/README.md](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/providers/README.md)",
      "1": "Registry consumer wiring",
      "2": "Setup/model listing/auth/runtime share hooks"
    },
    {
      "0": "[providers/base.py](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/providers/base.py)",
      "1": "ProviderProfile defaults and declarations",
      "2": "Profiles describe behavior; client construction/streaming stay in runtime"
    },
    {
      "0": "[providers/__init__.py](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/providers/__init__.py)",
      "1": "Lazy discovery and overrides",
      "2": "Add presets without duplicating UI logic"
    },
    {
      "0": "[hermes_cli/providers.py](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/providers.py)",
      "1": "models.dev overlay + identity + custom resolution",
      "2": "Stable custom IDs; aliases are not new providers"
    },
    {
      "0": "[agent/models_dev.py](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/agent/models_dev.py)",
      "1": "ETag cached metadata: 4h refresh, 5m retry",
      "2": "Catalog availability should not block startup"
    },
    {
      "0": "[hermes_cli/setup.py](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/setup.py)",
      "1": "Shared provider/model selection",
      "2": "Reuse one picker in onboarding and settings"
    },
    {
      "0": "[hermes_cli/runtime_provider.py](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/runtime_provider.py)",
      "1": "Runtime dialect/credential resolution",
      "2": "Native auth and transport still need implementation"
    }
  ]
}
~~~

~~~matrix
{
  "title": "45 concrete profile declarations — searchable source inventory",
  "search": true,
  "sortable": true,
  "columns": [
    {
      "key": "0",
      "label": "Profile ID"
    },
    {
      "key": "1",
      "label": "Declared protocol"
    },
    {
      "key": "2",
      "label": "Declared auth"
    },
    {
      "key": "3",
      "label": "Environment hints"
    },
    {
      "key": "4",
      "label": "Endpoint / source constant"
    },
    {
      "key": "5",
      "label": "Evidence"
    }
  ],
  "rows": [
    {
      "0": "actual",
      "1": "chat_completions",
      "2": "api_key",
      "3": "ACTUAL_API_KEY",
      "4": "DEFAULT_ACTUAL_BASE_URL",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/actual/__init__.py#L82)"
    },
    {
      "0": "ai-gateway",
      "1": "chat_completions (default)",
      "2": "api_key (default)",
      "3": "AI_GATEWAY_API_KEY",
      "4": "https://ai-gateway.vercel.sh/v1",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/ai-gateway/__init__.py#L21)"
    },
    {
      "0": "alibaba",
      "1": "chat_completions (default)",
      "2": "api_key (default)",
      "3": "DASHSCOPE_API_KEY",
      "4": "https://dashscope-intl.aliyuncs.com/compatible-mode/v1",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/alibaba/__init__.py#L22)"
    },
    {
      "0": "alibaba-cn",
      "1": "chat_completions (default)",
      "2": "api_key (default)",
      "3": "DASHSCOPE_API_KEY, DASHSCOPE_CN_BASE_URL",
      "4": "https://dashscope.aliyuncs.com/compatible-mode/v1",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/alibaba/__init__.py#L27)"
    },
    {
      "0": "alibaba-token-plan",
      "1": "chat_completions (default)",
      "2": "api_key",
      "3": "ALIBABA_TOKEN_PLAN_API_KEY, ALIBABA_TOKEN_PLAN_BASE_URL",
      "4": "https://token-plan.ap-southeast-1.maas.aliyuncs.com/compatible-mode/v1",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/alibaba/__init__.py#L35)"
    },
    {
      "0": "alibaba-token-plan-cn",
      "1": "chat_completions (default)",
      "2": "api_key",
      "3": "ALIBABA_TOKEN_PLAN_CN_API_KEY, ALIBABA_TOKEN_PLAN_API_KEY, ALIBABA_TOKEN_PLAN_CN_BASE_URL",
      "4": "https://token-plan.cn-beijing.maas.aliyuncs.com/compatible-mode/v1",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/alibaba/__init__.py#L43)"
    },
    {
      "0": "alibaba-coding-plan",
      "1": "chat_completions (default)",
      "2": "api_key",
      "3": "ALIBABA_CODING_PLAN_API_KEY, DASHSCOPE_API_KEY, ALIBABA_CODING_PLAN_BASE_URL",
      "4": "https://coding-intl.dashscope.aliyuncs.com/v1",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/alibaba-coding-plan/__init__.py#L22)"
    },
    {
      "0": "alibaba-coding-plan-cn",
      "1": "chat_completions (default)",
      "2": "api_key",
      "3": "ALIBABA_CODING_PLAN_CN_API_KEY, ALIBABA_CODING_PLAN_API_KEY, DASHSCOPE_API_KEY, ALIBABA_CODING_PLAN_CN_BASE_URL",
      "4": "https://coding.dashscope.aliyuncs.com/v1",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/alibaba-coding-plan/__init__.py#L31)"
    },
    {
      "0": "anthropic",
      "1": "anthropic_messages",
      "2": "api_key",
      "3": "ANTHROPIC_API_KEY, ANTHROPIC_TOKEN, CLAUDE_CODE_OAUTH_TOKEN",
      "4": "https://api.anthropic.com",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/anthropic/__init__.py#L49)"
    },
    {
      "0": "arcee",
      "1": "chat_completions (default)",
      "2": "api_key (default)",
      "3": "ARCEEAI_API_KEY",
      "4": "https://api.arcee.ai/api/v1",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/arcee/__init__.py#L6)"
    },
    {
      "0": "azure-foundry",
      "1": "chat_completions (default)",
      "2": "api_key",
      "3": "AZURE_FOUNDRY_API_KEY, AZURE_FOUNDRY_BASE_URL",
      "4": "User configured",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/azure-foundry/__init__.py#L7)"
    },
    {
      "0": "bedrock",
      "1": "bedrock_converse",
      "2": "aws_sdk",
      "3": "See auth/profile",
      "4": "https://bedrock-runtime.us-east-1.amazonaws.com",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/bedrock/__init__.py#L11)"
    },
    {
      "0": "commandcode",
      "1": "chat_completions",
      "2": "api_key (default)",
      "3": "COMMANDCODE_API_KEY, COMMANDCODE_BASE_URL",
      "4": "_COMMANDCODE_BASE",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/commandcode/__init__.py#L73)"
    },
    {
      "0": "commandcode-anthropic",
      "1": "anthropic_messages",
      "2": "api_key (default)",
      "3": "COMMANDCODE_API_KEY, COMMANDCODE_ANTHROPIC_BASE_URL",
      "4": "_COMMANDCODE_BASE",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/commandcode/__init__.py#L88)"
    },
    {
      "0": "custom",
      "1": "chat_completions (default)",
      "2": "api_key (default)",
      "3": "See auth/profile",
      "4": "User configured",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/custom/__init__.py#L95)"
    },
    {
      "0": "deepinfra",
      "1": "chat_completions (default)",
      "2": "api_key",
      "3": "DEEPINFRA_API_KEY, DEEPINFRA_BASE_URL",
      "4": "https://api.deepinfra.com/v1/openai",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/deepinfra/__init__.py#L53)"
    },
    {
      "0": "deepseek",
      "1": "chat_completions (default)",
      "2": "api_key (default)",
      "3": "DEEPSEEK_API_KEY",
      "4": "https://api.deepseek.com/v1",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/deepseek/__init__.py#L54)"
    },
    {
      "0": "fireworks",
      "1": "chat_completions (default)",
      "2": "api_key",
      "3": "FIREWORKS_API_KEY",
      "4": "https://api.fireworks.ai/inference/v1",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/fireworks/__init__.py#L29)"
    },
    {
      "0": "gmi",
      "1": "chat_completions (default)",
      "2": "api_key",
      "3": "GMI_API_KEY, GMI_BASE_URL",
      "4": "https://api.gmi-serving.com/v1",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/gmi/__init__.py#L7)"
    },
    {
      "0": "solstice",
      "1": "chat_completions (default)",
      "2": "oauth_external",
      "3": "See auth/profile",
      "4": "INFERENCE_BASE_URL",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/google/account.py#L151)"
    },
    {
      "0": "gemini",
      "1": "chat_completions",
      "2": "api_key",
      "3": "GOOGLE_API_KEY, GEMINI_API_KEY",
      "4": "https://generativelanguage.googleapis.com/v1beta",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/google/api_key.py#L107)"
    },
    {
      "0": "huggingface",
      "1": "chat_completions (default)",
      "2": "api_key (default)",
      "3": "HF_TOKEN",
      "4": "https://router.huggingface.co/v1",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/huggingface/__init__.py#L6)"
    },
    {
      "0": "kilocode",
      "1": "chat_completions (default)",
      "2": "api_key (default)",
      "3": "KILOCODE_API_KEY",
      "4": "https://api.kilo.ai/api/gateway",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/kilocode/__init__.py#L6)"
    },
    {
      "0": "meta-ai",
      "1": "codex_responses",
      "2": "api_key",
      "3": "MODEL_API_KEY, META_API_KEY, META_MODEL_API_KEY, META_BASE_URL",
      "4": "os.getenv('META_BASE_URL', '').strip() or 'https://api.meta.ai/v1'",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/meta-ai/__init__.py#L57)"
    },
    {
      "0": "minimax",
      "1": "anthropic_messages",
      "2": "api_key",
      "3": "MINIMAX_API_KEY",
      "4": "https://api.minimax.io/anthropic",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/minimax/__init__.py#L40)"
    },
    {
      "0": "minimax-cn",
      "1": "anthropic_messages",
      "2": "api_key",
      "3": "MINIMAX_CN_API_KEY",
      "4": "https://api.minimaxi.com/anthropic",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/minimax/__init__.py#L45)"
    },
    {
      "0": "minimax-oauth",
      "1": "anthropic_messages",
      "2": "oauth_external",
      "3": "See auth/profile",
      "4": "https://api.minimax.io/anthropic",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/minimax/__init__.py#L51)"
    },
    {
      "0": "nebius-token-factory",
      "1": "chat_completions (default)",
      "2": "api_key",
      "3": "NEBIUS_API_KEY, NEBIUS_TOKEN_FACTORY_API_KEY, NEBIUS_BASE_URL",
      "4": "https://api.tokenfactory.nebius.com/v1",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/nebius-token-factory/__init__.py#L34)"
    },
    {
      "0": "nous",
      "1": "chat_completions (default)",
      "2": "oauth_device_code",
      "3": "NOUS_API_KEY",
      "4": "https://inference-api.nousresearch.com/v1",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/nous/__init__.py#L71)"
    },
    {
      "0": "novita",
      "1": "chat_completions (default)",
      "2": "api_key",
      "3": "NOVITA_API_KEY, NOVITA_BASE_URL",
      "4": "https://api.novita.ai/openai/v1",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/novita/__init__.py#L7)"
    },
    {
      "0": "nvidia",
      "1": "chat_completions (default)",
      "2": "api_key (default)",
      "3": "NVIDIA_API_KEY",
      "4": "https://integrate.api.nvidia.com/v1",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/nvidia/__init__.py#L27)"
    },
    {
      "0": "ollama-cloud",
      "1": "chat_completions (default)",
      "2": "api_key (default)",
      "3": "OLLAMA_API_KEY",
      "4": "https://ollama.com/v1",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/ollama-cloud/__init__.py#L38)"
    },
    {
      "0": "openai-codex",
      "1": "codex_responses",
      "2": "oauth_external",
      "3": "See auth/profile",
      "4": "https://chatgpt.com/backend-api/codex",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/openai-codex/__init__.py#L6)"
    },
    {
      "0": "opencode-zen",
      "1": "chat_completions (default)",
      "2": "api_key (default)",
      "3": "OPENCODE_ZEN_API_KEY",
      "4": "https://opencode.ai/zen/v1",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/opencode-zen/__init__.py#L130)"
    },
    {
      "0": "opencode-go",
      "1": "chat_completions (default)",
      "2": "api_key (default)",
      "3": "OPENCODE_GO_API_KEY",
      "4": "https://opencode.ai/zen/go/v1",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/opencode-zen/__init__.py#L136)"
    },
    {
      "0": "openrouter",
      "1": "chat_completions (default)",
      "2": "api_key (default)",
      "3": "OPENROUTER_API_KEY",
      "4": "https://openrouter.ai/api/v1",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/openrouter/__init__.py#L207)"
    },
    {
      "0": "qwen-oauth",
      "1": "chat_completions (default)",
      "2": "oauth_external",
      "3": "QWEN_API_KEY",
      "4": "https://portal.qwen.ai/v1",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/qwen-oauth/__init__.py#L67)"
    },
    {
      "0": "router",
      "1": "codex_responses",
      "2": "api_key",
      "3": "RAMP_ROUTER_API_KEY, ROUTER_API_KEY, RAMP_ROUTER_BASE_URL",
      "4": "_base_url()",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/router/__init__.py#L290)"
    },
    {
      "0": "stepfun",
      "1": "chat_completions (default)",
      "2": "api_key (default)",
      "3": "STEPFUN_API_KEY",
      "4": "https://api.stepfun.ai/step_plan/v1",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/stepfun/__init__.py#L6)"
    },
    {
      "0": "upstage",
      "1": "chat_completions (default)",
      "2": "api_key",
      "3": "UPSTAGE_API_KEY, UPSTAGE_BASE_URL",
      "4": "https://api.upstage.ai/v1",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/upstage/__init__.py#L50)"
    },
    {
      "0": "vertex",
      "1": "chat_completions",
      "2": "vertex",
      "3": "See auth/profile",
      "4": "https://aiplatform.googleapis.com",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/vertex/__init__.py#L28)"
    },
    {
      "0": "xai",
      "1": "codex_responses",
      "2": "api_key",
      "3": "XAI_API_KEY",
      "4": "https://api.x.ai/v1",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/xai/__init__.py#L7)"
    },
    {
      "0": "xiaomi",
      "1": "chat_completions (default)",
      "2": "api_key (default)",
      "3": "XIAOMI_API_KEY",
      "4": "https://api.xiaomimimo.com/v1",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/xiaomi/__init__.py#L6)"
    },
    {
      "0": "zai",
      "1": "chat_completions (default)",
      "2": "api_key (default)",
      "3": "GLM_API_KEY, ZAI_API_KEY, Z_AI_API_KEY",
      "4": "https://api.z.ai/api/paas/v4",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/zai/__init__.py#L73)"
    },
    {
      "0": "lmstudio",
      "1": "chat_completions",
      "2": "api_key",
      "3": "LM_API_KEY, LM_BASE_URL",
      "4": "Registry default http://127.0.0.1:1234/v1; intentionally absent in profile",
      "5": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/model-providers/lmstudio/__init__.py#L40)"
    }
  ]
}
~~~

~~~splitPanel
{
  "variant": "quote",
  "quote": "A missing field in the inventory means a dataclass default or runtime resolution. A symbolic endpoint is a source constant, not a URL to paste.",
  "attribution": "Inventory reading guide · solstice is hidden; variants are not separate companies"
}
~~~

~~~matrix
{
  "title": "34 static auth entries — complementary, overlapping evidence",
  "search": true,
  "sortable": true,
  "columns": [
    {
      "key": "0",
      "label": "ID"
    },
    {
      "key": "1",
      "label": "Display name"
    },
    {
      "key": "2",
      "label": "Auth family"
    },
    {
      "key": "3",
      "label": "Environment variables"
    },
    {
      "key": "4",
      "label": "Evidence"
    }
  ],
  "rows": [
    {
      "0": "nous",
      "1": "Nous Portal",
      "2": "oauth_device_code",
      "3": "Auth flow / SDK",
      "4": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/auth.py#L176)"
    },
    {
      "0": "openai-codex",
      "1": "OpenAI Codex",
      "2": "oauth_external",
      "3": "Auth flow / SDK",
      "4": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/auth.py#L180)"
    },
    {
      "0": "openai-api",
      "1": "OpenAI API",
      "2": "api_key",
      "3": "OPENAI_API_KEY",
      "4": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/auth.py#L181)"
    },
    {
      "0": "xai-oauth",
      "1": "xAI Grok OAuth (SuperGrok / Premium+)",
      "2": "oauth_external",
      "3": "Auth flow / SDK",
      "4": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/auth.py#L182)"
    },
    {
      "0": "qwen-oauth",
      "1": "Qwen OAuth",
      "2": "oauth_external",
      "3": "Auth flow / SDK",
      "4": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/auth.py#L185)"
    },
    {
      "0": "lmstudio",
      "1": "LM Studio",
      "2": "api_key",
      "3": "LM_API_KEY",
      "4": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/auth.py#L186)"
    },
    {
      "0": "zai",
      "1": "Z.AI / GLM",
      "2": "api_key",
      "3": "GLM_API_KEY, ZAI_API_KEY, Z_AI_API_KEY",
      "4": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/auth.py#L187)"
    },
    {
      "0": "kimi-coding",
      "1": "Kimi / Moonshot",
      "2": "api_key",
      "3": "KIMI_API_KEY, KIMI_CODING_API_KEY",
      "4": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/auth.py#L191)"
    },
    {
      "0": "kimi-coding-cn",
      "1": "Kimi / Moonshot (China)",
      "2": "api_key",
      "3": "KIMI_CN_API_KEY",
      "4": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/auth.py#L193)"
    },
    {
      "0": "stepfun",
      "1": "StepFun Step Plan",
      "2": "api_key",
      "3": "STEPFUN_API_KEY",
      "4": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/auth.py#L194)"
    },
    {
      "0": "arcee",
      "1": "Arcee AI",
      "2": "api_key",
      "3": "ARCEEAI_API_KEY",
      "4": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/auth.py#L195)"
    },
    {
      "0": "gmi",
      "1": "GMI Cloud",
      "2": "api_key",
      "3": "GMI_API_KEY",
      "4": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/auth.py#L196)"
    },
    {
      "0": "actual",
      "1": "Actual Computer",
      "2": "api_key",
      "3": "ACTUAL_API_KEY",
      "4": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/auth.py#L197)"
    },
    {
      "0": "minimax",
      "1": "MiniMax",
      "2": "api_key",
      "3": "MINIMAX_API_KEY",
      "4": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/auth.py#L198)"
    },
    {
      "0": "minimax-oauth",
      "1": "MiniMax (OAuth · minimax.io)",
      "2": "oauth_minimax",
      "3": "Auth flow / SDK",
      "4": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/auth.py#L199)"
    },
    {
      "0": "anthropic",
      "1": "Anthropic",
      "2": "api_key",
      "3": "ANTHROPIC_API_KEY, ANTHROPIC_TOKEN, CLAUDE_CODE_OAUTH_TOKEN",
      "4": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/auth.py#L210)"
    },
    {
      "0": "alibaba",
      "1": "Qwen Cloud",
      "2": "api_key",
      "3": "DASHSCOPE_API_KEY",
      "4": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/auth.py#L212)"
    },
    {
      "0": "alibaba-coding-plan",
      "1": "Alibaba Cloud (Coding Plan)",
      "2": "api_key",
      "3": "ALIBABA_CODING_PLAN_API_KEY, DASHSCOPE_API_KEY",
      "4": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/auth.py#L214)"
    },
    {
      "0": "minimax-cn",
      "1": "MiniMax (China)",
      "2": "api_key",
      "3": "MINIMAX_CN_API_KEY",
      "4": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/auth.py#L216)"
    },
    {
      "0": "deepseek",
      "1": "DeepSeek",
      "2": "api_key",
      "3": "DEEPSEEK_API_KEY",
      "4": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/auth.py#L218)"
    },
    {
      "0": "xai",
      "1": "xAI",
      "2": "api_key",
      "3": "XAI_API_KEY",
      "4": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/auth.py#L219)"
    },
    {
      "0": "nvidia",
      "1": "NVIDIA NIM",
      "2": "api_key",
      "3": "NVIDIA_API_KEY",
      "4": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/auth.py#L220)"
    },
    {
      "0": "ai-gateway",
      "1": "Vercel AI Gateway",
      "2": "api_key",
      "3": "AI_GATEWAY_API_KEY",
      "4": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/auth.py#L221)"
    },
    {
      "0": "opencode-zen",
      "1": "OpenCode Zen",
      "2": "api_key",
      "3": "OPENCODE_ZEN_API_KEY",
      "4": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/auth.py#L223)"
    },
    {
      "0": "opencode-go",
      "1": "OpenCode Go",
      "2": "api_key",
      "3": "OPENCODE_GO_API_KEY",
      "4": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/auth.py#L227)"
    },
    {
      "0": "kilocode",
      "1": "Kilo Code",
      "2": "api_key",
      "3": "KILOCODE_API_KEY",
      "4": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/auth.py#L229)"
    },
    {
      "0": "huggingface",
      "1": "Hugging Face",
      "2": "api_key",
      "3": "HF_TOKEN",
      "4": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/auth.py#L230)"
    },
    {
      "0": "xiaomi",
      "1": "Xiaomi MiMo",
      "2": "api_key",
      "3": "XIAOMI_API_KEY",
      "4": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/auth.py#L231)"
    },
    {
      "0": "tencent-tokenhub",
      "1": "Tencent TokenHub",
      "2": "api_key",
      "3": "TOKENHUB_API_KEY",
      "4": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/auth.py#L232)"
    },
    {
      "0": "tencent-tokenplan",
      "1": "Tencent TokenPlan",
      "2": "api_key",
      "3": "TOKENPLAN_API_KEY",
      "4": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/auth.py#L234)"
    },
    {
      "0": "ollama-cloud",
      "1": "Ollama Cloud",
      "2": "api_key",
      "3": "OLLAMA_API_KEY",
      "4": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/auth.py#L236)"
    },
    {
      "0": "bedrock",
      "1": "AWS Bedrock",
      "2": "aws_sdk",
      "3": "Auth flow / SDK",
      "4": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/auth.py#L237)"
    },
    {
      "0": "vertex",
      "1": "Google Vertex AI",
      "2": "vertex",
      "3": "Auth flow / SDK",
      "4": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/auth.py#L241)"
    },
    {
      "0": "azure-foundry",
      "1": "Azure Foundry",
      "2": "api_key",
      "3": "AZURE_FOUNDRY_API_KEY",
      "4": "[Code](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/hermes_cli/auth.py#L242)"
    }
  ]
}
~~~

~~~splitPanel
{
  "title": "Model discovery expands choice; adapters decide compatibility",
  "variant": "3col",
  "items": [
    {
      "title": "Metadata",
      "body": "models.dev metadata and provider profiles supplement one another. Discovery can add model choices but does not implement their protocols or prove tool-call behavior."
    },
    {
      "title": "Runtime",
      "body": "OpenAI-compatible chat, Anthropic Messages, Codex Responses and Bedrock Converse coexist with special Vertex/OAuth handling. Profile api_mode is a declaration, not a compatibility certification."
    },
    {
      "title": "Local endpoints",
      "body": "custom aliases include Ollama, local, vLLM and llama.cpp; LM Studio has its own profile. Keep custom connection identity stable when the display label changes."
    }
  ]
}
~~~

~~~matrix
{
  "title": "Bundled channel and tool manifests — separate integration inventory",
  "search": true,
  "sortable": true,
  "columns": [
    {
      "key": "0",
      "label": "Category"
    },
    {
      "key": "1",
      "label": "Directory"
    },
    {
      "key": "2",
      "label": "Evidence level"
    },
    {
      "key": "3",
      "label": "Pinned source"
    }
  ],
  "rows": [
    {
      "0": "platforms",
      "1": "a2a",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/platforms/a2a/plugin.yaml)"
    },
    {
      "0": "platforms",
      "1": "bluebubbles",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/platforms/bluebubbles/plugin.yaml)"
    },
    {
      "0": "platforms",
      "1": "buzz",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/platforms/buzz/plugin.yaml)"
    },
    {
      "0": "platforms",
      "1": "discord",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/platforms/discord/plugin.yaml)"
    },
    {
      "0": "platforms",
      "1": "email",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/platforms/email/plugin.yaml)"
    },
    {
      "0": "platforms",
      "1": "google_chat",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/platforms/google_chat/plugin.yaml)"
    },
    {
      "0": "platforms",
      "1": "irc",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/platforms/irc/plugin.yaml)"
    },
    {
      "0": "platforms",
      "1": "line",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/platforms/line/plugin.yaml)"
    },
    {
      "0": "platforms",
      "1": "matrix",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/platforms/matrix/plugin.yaml)"
    },
    {
      "0": "platforms",
      "1": "mattermost",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/platforms/mattermost/plugin.yaml)"
    },
    {
      "0": "platforms",
      "1": "ntfy",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/platforms/ntfy/plugin.yaml)"
    },
    {
      "0": "platforms",
      "1": "photon",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/platforms/photon/plugin.yaml)"
    },
    {
      "0": "platforms",
      "1": "raft",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/platforms/raft/plugin.yaml)"
    },
    {
      "0": "platforms",
      "1": "signal",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/platforms/signal/plugin.yaml)"
    },
    {
      "0": "platforms",
      "1": "simplex",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/platforms/simplex/plugin.yaml)"
    },
    {
      "0": "platforms",
      "1": "slack",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/platforms/slack/plugin.yaml)"
    },
    {
      "0": "platforms",
      "1": "sms",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/platforms/sms/plugin.yaml)"
    },
    {
      "0": "platforms",
      "1": "teams",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/platforms/teams/plugin.yaml)"
    },
    {
      "0": "platforms",
      "1": "telegram",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/platforms/telegram/plugin.yaml)"
    },
    {
      "0": "platforms",
      "1": "whatsapp",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/platforms/whatsapp/plugin.yaml)"
    },
    {
      "0": "platforms",
      "1": "whatsapp_cloud",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/platforms/whatsapp_cloud/plugin.yaml)"
    },
    {
      "0": "web",
      "1": "brave_free",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/web/brave_free/plugin.yaml)"
    },
    {
      "0": "web",
      "1": "ddgs",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/web/ddgs/plugin.yaml)"
    },
    {
      "0": "web",
      "1": "exa",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/web/exa/plugin.yaml)"
    },
    {
      "0": "web",
      "1": "firecrawl",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/web/firecrawl/plugin.yaml)"
    },
    {
      "0": "web",
      "1": "keenable",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/web/keenable/plugin.yaml)"
    },
    {
      "0": "web",
      "1": "openai_native",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/web/openai_native/plugin.yaml)"
    },
    {
      "0": "web",
      "1": "parallel",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/web/parallel/plugin.yaml)"
    },
    {
      "0": "web",
      "1": "perplexity",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/web/perplexity/plugin.yaml)"
    },
    {
      "0": "web",
      "1": "searxng",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/web/searxng/plugin.yaml)"
    },
    {
      "0": "web",
      "1": "tavily",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/web/tavily/plugin.yaml)"
    },
    {
      "0": "web",
      "1": "xai",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/web/xai/plugin.yaml)"
    },
    {
      "0": "browser",
      "1": "browser_use",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/browser/browser_use/plugin.yaml)"
    },
    {
      "0": "browser",
      "1": "browserbase",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/browser/browserbase/plugin.yaml)"
    },
    {
      "0": "browser",
      "1": "firecrawl",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/browser/firecrawl/plugin.yaml)"
    },
    {
      "0": "video_gen",
      "1": "deepinfra",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/video_gen/deepinfra/plugin.yaml)"
    },
    {
      "0": "video_gen",
      "1": "fal",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/video_gen/fal/plugin.yaml)"
    },
    {
      "0": "video_gen",
      "1": "openrouter",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/video_gen/openrouter/plugin.yaml)"
    },
    {
      "0": "video_gen",
      "1": "xai",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/video_gen/xai/plugin.yaml)"
    },
    {
      "0": "computer_use",
      "1": "cua",
      "2": "Bundled manifest",
      "3": "[Manifest](https://github.com/NousResearch/hermes-agent/blob/14c58b599d9c683feab93f99598cd48060aff219/plugins/computer_use/cua/plugin.yaml)"
    }
  ]
}
~~~

~~~splitPanel
{
  "title": "MCP adds tools without pretending they are model providers",
  "variant": "3col",
  "items": [
    {
      "title": "Transport",
      "body": "MCP tool transport includes stdio and HTTP paths. Server registration/discovery and tool execution have a different lifecycle from inference connections."
    },
    {
      "title": "Evidence",
      "body": "See tools/mcp_tool_transport.py and tools/mcp_tool_discovery.py in the pinned source. Manifest presence means bundled declaration; dependencies and configuration still determine usability."
    },
    {
      "title": "Strivon scope",
      "body": "Prioritize broad inference and reliable PR review. Add MCP and notification channels as separately scoped features when a review workflow requires them."
    }
  ]
}
~~~

~~~matrix
{
  "title": "Adopt the architecture; verify each connection before advertising it",
  "search": true,
  "sortable": true,
  "columns": [
    {
      "key": "0",
      "label": "Pattern"
    },
    {
      "key": "1",
      "label": "Benefit"
    },
    {
      "key": "2",
      "label": "Implementation constraint"
    }
  ],
  "rows": [
    {
      "0": "Shared registry",
      "1": "Many presets, one setup UX",
      "2": "Transport/auth identity must remain explicit"
    },
    {
      "0": "Compatible endpoints",
      "1": "Fast breadth including local serving",
      "2": "Model-specific streaming/tools/usage quirks need tests"
    },
    {
      "0": "Aggregators",
      "1": "Many model families behind one account",
      "2": "Count one provider connection, many model choices"
    },
    {
      "0": "SDK/OAuth/native profiles",
      "1": "Coverage beyond API keys",
      "2": "Refresh, callback/device flow and cloud identity need dedicated work"
    },
    {
      "0": "Cached metadata + manual IDs",
      "1": "Works when listing fails",
      "2": "Version stale metadata; never infer compatibility from model name"
    },
    {
      "0": "Canonical aliases",
      "1": "Predictable primary/fallback routing",
      "2": "Do not copy historical openai → openrouter alias"
    },
    {
      "0": "MIT source",
      "1": "Code reuse possible",
      "2": "Review LICENSE and preserve required notices when copying code"
    }
  ]
}
~~~

~~~matrix
{
  "title": "Evidence scope and reproducibility",
  "search": true,
  "sortable": true,
  "columns": [
    {
      "key": "0",
      "label": "Artifact"
    },
    {
      "key": "1",
      "label": "What it proves"
    },
    {
      "key": "2",
      "label": "What it does not prove"
    }
  ],
  "rows": [
    {
      "0": "Pinned upstream SHA",
      "1": "14c58b599d9c683feab93f99598cd48060aff219",
      "2": "Future main branch behavior"
    },
    {
      "0": "AST profile inventory",
      "1": "45 concrete constructor declarations",
      "2": "Runtime enabled count or setup visibility"
    },
    {
      "0": "Bundled plugin folders",
      "1": "38 model-provider directories",
      "2": "38 vendors or successful connections"
    },
    {
      "0": "Static auth map",
      "1": "34 rows before mirroring",
      "2": "Complete runtime auth registry"
    },
    {
      "0": "Platform manifests",
      "1": "Bundled platform declarations",
      "2": "Enabled channels or working external accounts"
    },
    {
      "0": "JSON companion",
      "1": "Names, source files and line references",
      "2": "Credentials, live tests or exhaustive dynamic models.dev catalog"
    }
  ]
}
~~~

