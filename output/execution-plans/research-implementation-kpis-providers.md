---
title: Strivon — KPI UI and provider implementation
lang: en
---

~~~hero
{
  "title": "A dashboard operators can trust. A provider catalog that can grow.",
  "body": "Strivon implementation proposal · repository inspected 30 November 2026. Research and illustrative UI only; the admin API, dashboard and provider setup below are proposed.",
  "tags": [
    "KPI definitions",
    "Provider architecture",
    "Self-hosted"
  ]
}
~~~

~~~splitPanel
{
  "title": "Three boundaries shape the implementation",
  "variant": "3col",
  "items": [
    {
      "title": "Shipped foundation",
      "body": "Catalog parser, primary/fallback selectors and injected Pi sessions exist. Runtime HTTP routes are health, ready and webhooks; the worker has no job consumers."
    },
    {
      "title": "Existing plans",
      "body": "38 proposes sample KPIs; 47 durable metrics; 48 optional OTel; 50 deliberately limits provider claims. This is additive research, not a replacement of the sixty plans."
    },
    {
      "title": "Product direction",
      "body": "Warm paper, copper accents, compact tables. Dashboard answers what ran, what failed, where time went and what model usage cost. Settings owns providers."
    }
  ]
}
~~~

~~~embed
{
  "title": "Inspect the proposed dashboard states",
  "url": "./kpi-ui-prototype.html",
  "height": 680
}
~~~

~~~matrix
{
  "title": "Each KPI needs a denominator and a click-through",
  "search": true,
  "sortable": true,
  "columns": [
    {
      "key": "0",
      "label": "KPI"
    },
    {
      "key": "1",
      "label": "Definition / scope"
    },
    {
      "key": "2",
      "label": "Display / drill-down"
    }
  ],
  "rows": [
    {
      "0": "Published reviews",
      "1": "Distinct logical full-review runs with acknowledged publication in [from,to)",
      "2": "Count → matching runs; retries count once"
    },
    {
      "0": "Review completion",
      "1": "Successful full-review terminal runs / eligible terminal full-review runs",
      "2": "Include failed, cancelled and partial in denominator; exclude docs-only / policy hold; label explicitly"
    },
    {
      "0": "Review latency p50 / p95",
      "1": "Enqueued → publication acknowledged for published full reviews",
      "2": "Seconds; show sample n; separate queue wait and execution"
    },
    {
      "0": "Queue wait p95",
      "1": "First claimed timestamp − enqueued timestamp",
      "2": "Seconds; running/queued backlog shown separately"
    },
    {
      "0": "Published findings",
      "1": "Acknowledged findings by low / medium / high severity",
      "2": "Count → Findings; exclude suppressed and duplicate comments"
    },
    {
      "0": "Model usage",
      "1": "Sum provider-reported tokens across all attempts",
      "2": "Input/output/cache; include failed and fallback attempts when usage is known"
    },
    {
      "0": "Estimated model cost",
      "1": "Sum normalized non-overlapping token categories × versioned USD-per-million rates",
      "2": "Show priced-usage coverage; missing price or usage = unavailable, never free"
    },
    {
      "0": "Active repositories",
      "1": "Distinct repositories with a full-review attempt in selected window",
      "2": "Count → repositories; separate from installed repos"
    },
    {
      "0": "Failure breakdown",
      "1": "Terminal errors by queue / auth / rate-limit / timeout / model / publish",
      "2": "Count → activity; never equate GitHub check failure with transport failure"
    }
  ]
}
~~~

~~~splitPanel
{
  "title": "Use five states consistently across the UI",
  "variant": "3col",
  "items": [
    {
      "title": "Sample",
      "body": "Visible Sample data badge on every fixture view. Filters use fixture data only. Never mix synthetic values into live aggregates."
    },
    {
      "title": "Live / no activity",
      "body": "Show freshness and timezone. A valid empty query may display 0 counts; latency and ratios with no samples show —. Missing instrumentation is unavailable."
    },
    {
      "title": "Loading / stale / error",
      "body": "Use loading placeholders; retain stale values with last-updated label after refresh errors. Show an error action. Never turn failed fetches into zero."
    }
  ]
}
~~~

~~~flow
{
  "title": "Durable events come before live charts",
  "nodes": [
    {
      "label": "Enqueue",
      "note": "logical run ID + enqueued_at"
    },
    {
      "label": "Claim",
      "note": "first_started_at + attempt ID"
    },
    {
      "label": "Invoke",
      "note": "normalized usage per model attempt"
    },
    {
      "label": "Publish",
      "note": "acknowledgement + finding IDs"
    },
    {
      "label": "Aggregate",
      "note": "authorized API + time window"
    },
    {
      "label": "Render",
      "note": "filters, freshness, drill-down"
    }
  ]
}
~~~

~~~matrix
{
  "title": "Proposed data records keep retries from inflating business metrics",
  "search": true,
  "sortable": true,
  "columns": [
    {
      "key": "0",
      "label": "Record"
    },
    {
      "key": "1",
      "label": "Minimum fields"
    },
    {
      "key": "2",
      "label": "Invariant"
    }
  ],
  "rows": [
    {
      "0": "review_run",
      "1": "id, repo_id, pr_number, head_sha, command, status, queued_at, first_started_at, terminal_at, published_at",
      "2": "Unique logical run; explicit docs_only / held / partial / cancelled"
    },
    {
      "0": "review_event",
      "1": "event_id, run_id, attempt_id?, type, occurred_at, payload_version",
      "2": "Append-only; idempotency unique per transition; survive restart"
    },
    {
      "0": "model_attempt",
      "1": "id, run_id, provider_id, connection_id, requested/resolved model, duration, outcome, normalized usage, usage_status",
      "2": "Distinct attempt; account retries/fallback; no secrets or prompts"
    },
    {
      "0": "price_snapshot",
      "1": "provider/model, currency, rate_unit, effective_at, input/output/cache rates",
      "2": "Snapshot per attempt; subscription/local cost unavailable unless configured"
    },
    {
      "0": "finding_publication",
      "1": "finding_id, run_id, fingerprint, severity, github_comment_id, acknowledged_at",
      "2": "Deduplicate external acknowledgement; propagate severity to executor"
    },
    {
      "0": "provider_connection",
      "1": "id, provider_id, endpoint, credential_ref, enabled, tested_at, tested_model, test_status",
      "2": "Secrets stay on host; API returns masked metadata only"
    }
  ]
}
~~~

~~~codeAnnotation
{
  "title": "Proposed API contract — explicit freshness and coverage",
  "language": "json",
  "code": "{\n  \"mode\": \"live\",\n  \"window\": {\n    \"from\": \"2026-11-23T00:00:00Z\",\n    \"to\": \"2026-11-30T00:00:00Z\",\n    \"timezone\": \"UTC\"\n  },\n  \"filters\": {\n    \"repo\": null,\n    \"provider\": null,\n    \"model\": null,\n    \"command\": \"review\"\n  },\n  \"asOf\": \"2026-11-30T00:00:00Z\",\n  \"publishedReviews\": 0,\n  \"latency\": {\n    \"p50Seconds\": null,\n    \"p95Seconds\": null,\n    \"sampleCount\": 0\n  },\n  \"estimatedCost\": {\n    \"amountUsd\": null,\n    \"usageCoverage\": null,\n    \"pricingCoverage\": null\n  },\n  \"unavailable\": [\n    \"cost\"\n  ]\n}"
}
~~~

~~~splitPanel
{
  "title": "Proposed endpoints share one authorized filter contract",
  "variant": "3col",
  "items": [
    {
      "title": "GET /admin/api/kpis",
      "body": "Validate from/to, repo/provider/model/command and timezone; half-open UTC boundaries. Return aggregates, coverage and asOf. Repository authorization applies to every query."
    },
    {
      "title": "GET /admin/api/review-runs",
      "body": "Use the exact same filters as the clicked KPI; pagination and stable ordering. Count runs separately from unique PRs and attempts."
    },
    {
      "title": "GET /admin/api/providers",
      "body": "Return catalog plus masked connections and test metadata. Add POST connection/test on the host; bounded paid probe, explicit model and timeout."
    }
  ]
}
~~~

~~~flow
{
  "title": "One shared registry expands coverage without one-off screens",
  "nodes": [
    {
      "label": "Provider registry",
      "note": "brand, aliases, auth, protocol, discovery"
    },
    {
      "label": "Connection",
      "note": "endpoint + secret reference"
    },
    {
      "label": "Model catalog",
      "note": "curated seed + optional discovery"
    },
    {
      "label": "Capability check",
      "note": "context, tools, structured output"
    },
    {
      "label": "Test request",
      "note": "actual selected adapter/model"
    },
    {
      "label": "Primary picker",
      "note": "enabled tested connections"
    }
  ]
}
~~~

~~~matrix
{
  "title": "Adopt compatible coverage first; add special authentication separately",
  "search": true,
  "sortable": true,
  "columns": [
    {
      "key": "0",
      "label": "Wave"
    },
    {
      "key": "1",
      "label": "Coverage target"
    },
    {
      "key": "2",
      "label": "Gate before supported label"
    }
  ],
  "rows": [
    {
      "0": "A · Shared protocol",
      "1": "Custom OpenAI-compatible endpoint; seed presets such as OpenRouter, Groq, DeepSeek, Together, Fireworks, Ollama/vLLM",
      "2": "Verify installed Pi transports; streaming/tool-call/JSON/error contract tests; endpoint credentials never cross providers"
    },
    {
      "0": "B · Native protocols",
      "1": "OpenAI, Anthropic, Google Gemini",
      "2": "Native adapters and usage normalization; context/timeout tests; model-specific capability metadata"
    },
    {
      "0": "C · Cloud identity",
      "1": "Azure, AWS Bedrock, Vertex",
      "2": "Endpoint/deployment/region/project fields; SDK credential lifecycle and IAM tests"
    },
    {
      "0": "D · Subscription / OAuth",
      "1": "Nous Portal, Codex, Copilot and other account-based providers",
      "2": "Provider-supported auth flow, token refresh, server callback/device UX and worker restart handling; no promise from a logo"
    },
    {
      "0": "E · Tools / channels",
      "1": "MCP, messaging, web search and other tool services",
      "2": "Separate extension registry with scopes and secrets; PR review remains the core product"
    }
  ]
}
~~~

~~~splitPanel
{
  "title": "Provider setup should expose compatibility and verification",
  "variant": "3col",
  "items": [
    {
      "title": "Catalog → connection",
      "body": "Search catalog by name/protocol/auth. Show Available preset, Custom endpoint or Specialized adapter needed. Choose Add connection; allow multiple connections per brand."
    },
    {
      "title": "Connection → tested",
      "body": "Enter endpoint and host credential. Discover models where supported, otherwise manual ID. Test displays auth, reachability and inference outcome separately; hide secret after save."
    },
    {
      "title": "Tested → active",
      "body": "Pick primary from enabled compatible models. Show last test time and exact model. A test is point-in-time evidence, not a permanent health guarantee; fallback remains internal in the current PoC."
    }
  ]
}
~~~

~~~matrix
{
  "title": "The local file map identifies the required changes",
  "search": true,
  "sortable": true,
  "columns": [
    {
      "key": "0",
      "label": "File"
    },
    {
      "key": "1",
      "label": "Verified role"
    },
    {
      "key": "2",
      "label": "Proposed change"
    }
  ],
  "rows": [
    {
      "0": "src/agent/catalog.ts",
      "1": "Parser; api is arbitrary string; apiKey is literal",
      "2": "Validate supported adapters; add versioned registry and credential references; preserve existing config migration"
    },
    {
      "0": "src/agent/primary-model.ts",
      "1": "PI_PROVIDER + PI_MODEL / first entry",
      "2": "Resolve tested enabled connection; prevent ambiguous provider aliases"
    },
    {
      "0": "src/agent/session.ts",
      "1": "Pi Agent with injected StreamFn",
      "2": "Wire adapter resolution and normalized usage events; inspect installed Pi version before transport decisions"
    },
    {
      "0": "src/app/index.ts",
      "1": "Health/ready/webhooks only",
      "2": "Admin auth/session middleware, authorized settings and KPI endpoints"
    },
    {
      "0": "src/app/worker.ts",
      "1": "Starts pg-boss, no consumers",
      "2": "Wire durable enqueue/claim/execute/publish and event recording before live metrics"
    },
    {
      "0": "src/work/work-item.ts",
      "1": "No lifecycle timestamps",
      "2": "Introduce logical run ID and persisted lifecycle timestamps"
    },
    {
      "0": "src/review/review-executor.ts + finding.ts",
      "1": "Executor receives findings without severity; source severity low/medium/high",
      "2": "Persist severity and publication acknowledgements; distinguish stopped/short/full outcomes"
    },
    {
      "0": "docs/design/README.md",
      "1": "Existing operator frames and brand tokens",
      "2": "Apply tokens and state contract to dashboard, findings and Models & keys"
    }
  ]
}
~~~

~~~flow
{
  "title": "Ship in dependency order",
  "nodes": [
    {
      "label": "1 · Preview",
      "note": "sample UI + agreed metric contracts (38)"
    },
    {
      "label": "2 · Real work",
      "note": "durable enqueue, worker and review (16–18)"
    },
    {
      "label": "3 · Persist",
      "note": "events, usage, idempotent publication (47)"
    },
    {
      "label": "4 · Expose",
      "note": "admin auth + filtered aggregates"
    },
    {
      "label": "5 · Expand",
      "note": "registry, adapters, connection tests (50 follow-up)"
    },
    {
      "label": "6 · Export",
      "note": "OTel separately (48)"
    }
  ]
}
~~~

~~~splitPanel
{
  "title": "Acceptance checks cover business meaning",
  "variant": "3col",
  "items": [
    {
      "title": "Metrics",
      "body": "Replaying a webhook and retrying a model yields one logical review; usage sums attempts. Restart preserves counts. Null usage/price stays unavailable; p95 computed from observations, never averaged percentiles."
    },
    {
      "title": "Providers",
      "body": "Invalid protocol fails validation. Missing env reference is explicit. Key A never routes to endpoint B during fallback. Test auth, malformed responses, 429, timeout, tools and partial streams."
    },
    {
      "title": "UI",
      "body": "KPI drill-down uses matching filters. Empty/error/sample/stale states remain distinct. Keyboard-readable filters, accessible labels, narrow-screen tables and severity text accompany color."
    }
  ]
}
~~~

~~~splitPanel
{
  "variant": "quote",
  "quote": "Do not display time saved, bugs prevented or ROI until there is a measured baseline and an attribution method.",
  "attribution": "Proposed product rule"
}
~~~

~~~matrix
{
  "title": "Primary references and existing decisions",
  "search": true,
  "sortable": true,
  "columns": [
    {
      "key": "0",
      "label": "Source"
    },
    {
      "key": "1",
      "label": "Use"
    },
    {
      "key": "2",
      "label": "Link"
    }
  ],
  "rows": [
    {
      "0": "Local architecture",
      "1": "Current vs planned runtime",
      "2": "Repository files in the file map above"
    },
    {
      "0": "Existing plans",
      "1": "38 / 47 / 48 / 50",
      "2": "See execution-plans hub alongside this report"
    },
    {
      "0": "OpenTelemetry GenAI",
      "1": "Version exporter mapping; conventions are evolving",
      "2": "[Official inference metrics](https://github.com/open-telemetry/semantic-conventions-genai/blob/main/docs/gen-ai/client-inference.md)"
    },
    {
      "0": "Prometheus",
      "1": "Aggregate histogram observations before percentile calculation",
      "2": "[Official histograms guidance](https://prometheus.io/docs/practices/histograms/)"
    },
    {
      "0": "Hermes",
      "1": "Source-derived provider/auth architecture",
      "2": "[Official repository](https://github.com/NousResearch/hermes-agent)"
    }
  ]
}
~~~


~~~splitPanel
{
  "variant": "3col",
  "title": "Fallback, GitHub Copilot and model selection follow provider capabilities",
  "items": [
    {
      "title": "Fallback helper exists",
      "body": "PI_FALLBACK_PROVIDER + PI_FALLBACK_MODEL selects fallback at attempt >= 2; no fallback retains primary. The helper is not wired into a production retry loop."
    },
    {
      "title": "GitHub Copilot is a candidate",
      "body": "Installed Pi 1.4.0 includes githubCopilotProvider, lazy OAuth, credential-based model filtering and per-model dispatch. Strivon must wire host credential storage, login and runtime."
    },
    {
      "title": "Selection has multiple modes",
      "body": "Use discoverable models, curated/manual catalog IDs, cloud deployment IDs, or a fixed/provider-default label only where supported. Test the actual selected connection and model."
    }
  ]
}
~~~
