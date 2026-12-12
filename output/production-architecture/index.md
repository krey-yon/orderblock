---
title: Strivon production architecture
lang: en
---

~~~hero
{
  "title": "Strivon: the production architecture",
  "body": "Architecture-first implementation specification \u00b7 30 November 2026. Full coverage of the 60 original plans, provider/KPI research and production requirements needed for a credible Greptile competitor. Target design; implementation status remains explicit.",
  "tags": [
    "Independent architecture",
    "Modular monolith",
    "Self-hosted",
    "Evidence before claims"
  ]
}
~~~

~~~metrics
{
  "items": [
    {
      "label": "Original plans mapped",
      "value": "60",
      "note": "44 GO \u00b7 7 HOLD \u00b7 9 CUT in the historical PoC"
    },
    {
      "label": "Production extensions",
      "value": "12",
      "note": "Security, durable orchestration, indexing and evaluation"
    },
    {
      "label": "Delivery phases",
      "value": "9",
      "note": "P0 architecture through P8 clients/collaboration"
    },
    {
      "label": "Provider/profile candidates",
      "value": "55",
      "note": "Candidates and aliases, not verified live integrations"
    }
  ]
}
~~~

~~~splitPanel
{
  "title": "Quality, reliability and operator control define the product",
  "variant": "3col",
  "items": [
    {
      "title": "Review quality",
      "body": "Commit-correct context \u2192 evidence-backed hypotheses \u2192 independent verification \u2192 reconciled publication. Evaluate precision, labelled-defect recall, noise, cost and latency."
    },
    {
      "title": "Durable execution",
      "body": "Inbox/outbox, logical runs, bounded attempts, monotonic lease fencing and consumer acknowledgement. External publication uncertainty is a first-class state."
    },
    {
      "title": "Host ownership",
      "body": "No production credential defaults or hosted control plane. Scoped identities, host secret references, managed encryption later, and origin-bound model authentication."
    }
  ]
}
~~~

~~~stage
{
  "title": "One codebase; explicit ownership across independently scalable processes",
  "stage": {
    "width": 1100,
    "height": 640
  },
  "elements": [
    {
      "id": "ingress",
      "type": "panel",
      "x": 25,
      "y": 30,
      "w": 260,
      "h": 95,
      "title": "HTTP / API",
      "content": "Signature / session / scope / limits"
    },
    {
      "id": "db",
      "type": "panel",
      "x": 400,
      "y": 30,
      "w": 285,
      "h": 95,
      "title": "PostgreSQL",
      "content": "Inbox \u00b7 outbox \u00b7 run state \u00b7 events"
    },
    {
      "id": "worker",
      "type": "panel",
      "x": 800,
      "y": 30,
      "w": 275,
      "h": 95,
      "title": "Dispatcher / workers",
      "content": "Claim \u00b7 deadline \u00b7 budget \u00b7 fence"
    },
    {
      "id": "context",
      "type": "panel",
      "x": 25,
      "y": 260,
      "w": 260,
      "h": 95,
      "title": "Repository intelligence",
      "content": "Commit snapshots \u00b7 symbols \u00b7 rules"
    },
    {
      "id": "review",
      "type": "panel",
      "x": 400,
      "y": 260,
      "w": 285,
      "h": 95,
      "title": "Review application",
      "content": "Retrieve \u00b7 generate \u00b7 verify"
    },
    {
      "id": "models",
      "type": "panel",
      "x": 800,
      "y": 260,
      "w": 275,
      "h": 95,
      "title": "Model gateway / Pi",
      "content": "Connections \u00b7 capabilities \u00b7 routing"
    },
    {
      "id": "ui",
      "type": "panel",
      "x": 25,
      "y": 490,
      "w": 260,
      "h": 95,
      "title": "Operator console",
      "content": "Live scoped read models / status"
    },
    {
      "id": "intent",
      "type": "panel",
      "x": 400,
      "y": 490,
      "w": 285,
      "h": 95,
      "title": "Publication gate",
      "content": "Durable intent \u00b7 reconcile unknown"
    },
    {
      "id": "pub",
      "type": "panel",
      "x": 800,
      "y": 490,
      "w": 275,
      "h": 95,
      "title": "SCM publisher",
      "content": "Restricted writes \u00b7 remote ack"
    },
    {
      "id": "e0",
      "type": "connection",
      "from": "ingress",
      "to": "db"
    },
    {
      "id": "e1",
      "type": "connection",
      "from": "db",
      "to": "worker"
    },
    {
      "id": "e2",
      "type": "connection",
      "from": "worker",
      "to": "review"
    },
    {
      "id": "e3",
      "type": "connection",
      "from": "context",
      "to": "review"
    },
    {
      "id": "e4",
      "type": "connection",
      "from": "review",
      "to": "models"
    },
    {
      "id": "e5",
      "type": "connection",
      "from": "review",
      "to": "intent"
    },
    {
      "id": "e6",
      "type": "connection",
      "from": "intent",
      "to": "pub"
    },
    {
      "id": "e7",
      "type": "connection",
      "from": "db",
      "to": "ui"
    }
  ]
}
~~~

~~~matrix
{
  "title": "Module boundaries keep infrastructure out of product logic",
  "search": true,
  "sortable": true,
  "columns": [
    {
      "key": "0",
      "label": "Module"
    },
    {
      "key": "1",
      "label": "Owns"
    },
    {
      "key": "2",
      "label": "Critical boundary"
    }
  ],
  "rows": [
    {
      "0": "Identity",
      "1": "Bootstrap / sessions / memberships",
      "2": "Every resource query is scoped"
    },
    {
      "0": "SCM integrations",
      "1": "Delivery verification / installation / reads",
      "2": "Host and installation identity"
    },
    {
      "0": "Execution",
      "1": "Runs / attempts / budgets / cancellation",
      "2": "No network I/O inside long transactions"
    },
    {
      "0": "Context",
      "1": "Commit snapshots / symbol relationships / retrieval",
      "2": "Untrusted content cannot grant capabilities"
    },
    {
      "0": "Models",
      "1": "Provider definitions / connections / model routing",
      "2": "Credential tied to exact authorized origin"
    },
    {
      "0": "Review",
      "1": "Evidence / findings / verification",
      "2": "No direct SCM writes or secret access"
    },
    {
      "0": "Publication",
      "1": "Intent / external IDs / reconciliation",
      "2": "Uncertain remote result blocks unsafe resend"
    },
    {
      "0": "Feedback",
      "1": "Dispositions / proposed rules / provenance",
      "2": "Approval before global learned policy"
    },
    {
      "0": "Analytics",
      "1": "Durable projections / coverage / freshness",
      "2": "Exporter-independent truth"
    }
  ]
}
~~~

~~~flow
{
  "title": "Acknowledgement follows commit; publication follows evidence",
  "nodes": [
    {
      "label": "Verify",
      "note": "Raw byte HMAC + bounded input"
    },
    {
      "label": "Commit",
      "note": "Unique delivery + outbox"
    },
    {
      "label": "Execute",
      "note": "Durable run / attempts / budget"
    },
    {
      "label": "Review",
      "note": "Commit context + model + verifier"
    },
    {
      "label": "Publish",
      "note": "Per-PR gate + remote reconciliation"
    },
    {
      "label": "Measure",
      "note": "Events / usage / feedback / coverage"
    }
  ]
}
~~~

~~~splitPanel
{
  "title": "The architecture records unavoidable failure modes",
  "variant": "3col",
  "items": [
    {
      "title": "Remote write races",
      "body": "A local fence cannot recall an already-sent GitHub request. Keep a durable publication gate, reconcile uncertain writes and prevent successor writes until resolved."
    },
    {
      "title": "Queue handoff",
      "body": "Queue acceptance is not consumer acknowledgement. Persist job/run references and reconcile dispatched commands that never create a run, including deleted or exhausted jobs."
    },
    {
      "title": "Secret residency",
      "body": "Host-controlled storage does not mean a credential never leaves the VM. Authentication reaches the approved provider origin; no Strivon-hosted custody is introduced."
    }
  ]
}
~~~

~~~matrix
{
  "title": "Provider selection adapts to what the connection supports",
  "search": true,
  "sortable": true,
  "columns": [
    {
      "key": "0",
      "label": "Mode"
    },
    {
      "key": "1",
      "label": "Control"
    },
    {
      "key": "2",
      "label": "Gate"
    }
  ],
  "rows": [
    {
      "0": "Discoverable",
      "1": "Credential-aware dropdown",
      "2": "Capability + entitlement test"
    },
    {
      "0": "Manual",
      "1": "Curated list / exact model ID",
      "2": "Validated metadata + inference probe"
    },
    {
      "0": "Deployment",
      "1": "Endpoint / deployment / region",
      "2": "Actual target separate from model brand"
    },
    {
      "0": "Fixed / provider default",
      "1": "Read-only supported default",
      "2": "Never invent an auto model ID"
    },
    {
      "0": "GitHub Copilot",
      "1": "Host login \u2192 account-filtered models",
      "2": "Installed Pi adapter exists; Strivon wiring needed"
    },
    {
      "0": "Fallback",
      "1": "Explicit alternative connection/model",
      "2": "Transient errors only by default; bounded total budget"
    }
  ]
}
~~~

~~~matrix
{
  "title": "Production phases have evidence gates",
  "search": true,
  "sortable": true,
  "columns": [
    {
      "key": "0",
      "label": "Phase"
    },
    {
      "key": "1",
      "label": "Deliverable"
    },
    {
      "key": "2",
      "label": "Completion gate"
    },
    {
      "key": "3",
      "label": "Status"
    }
  ],
  "rows": [
    {
      "0": "P0",
      "1": "Architecture + all-60 traceability",
      "2": "Independent docs + review corrections",
      "3": "Documented"
    },
    {
      "0": "P1",
      "1": "Config / secret references / migrations / durable intake",
      "2": "Real DB replay, conflict, rollback and concurrency",
      "3": "Foundation verified"
    },
    {
      "0": "P2",
      "1": "Workers / real review, describe, ask / fenced publisher",
      "2": "Signed webhook \u2192 acknowledged publish + crash recovery",
      "3": "Core verified; release gates remain"
    },
    {
      "0": "P3",
      "1": "Bootstrap / sessions / onboarding / scope",
      "2": "Auth, race, CSRF and permission tests",
      "3": "Planned"
    },
    {
      "0": "P4",
      "1": "Providers / Copilot / fallback / live console / KPIs",
      "2": "Adapter contracts + authorized API/UI tests",
      "3": "Planned"
    },
    {
      "0": "P5",
      "1": "Indexing / incremental context / finding lifecycle",
      "2": "Commit provenance + retrieval + force-push tests",
      "3": "Planned"
    },
    {
      "0": "P6",
      "1": "Verifier / feedback / security / evaluated specialists",
      "2": "Held-out precision/noise/cost/latency evidence",
      "3": "Planned"
    },
    {
      "0": "P7",
      "1": "Install / upgrade / restore / telemetry / release",
      "2": "Fresh-host smoke + restore + release gates",
      "3": "Planned"
    },
    {
      "0": "P8",
      "1": "Teams / CLI / Action / MCP / additional adapters",
      "2": "Shared engine + scoped per-adapter evidence",
      "3": "Planned"
    }
  ]
}
~~~

~~~matrix
{
  "title": "All sixty source plans remain traceable \u2014 historical scope is not the production ceiling",
  "search": true,
  "sortable": true,
  "columns": [
    {
      "key": "0",
      "label": "ID"
    },
    {
      "key": "1",
      "label": "Original plan"
    },
    {
      "key": "2",
      "label": "PoC verdict"
    },
    {
      "key": "3",
      "label": "Priority"
    },
    {
      "key": "4",
      "label": "Production decision"
    },
    {
      "key": "5",
      "label": "Historical acceptance"
    }
  ],
  "rows": [
    {
      "0": "01",
      "1": "Install prints your URL",
      "2": "GO",
      "3": "must",
      "4": "See authoritative production traceability",
      "5": "Historical: You run install and the terminal shows a URL you can open. No scavenger hunt."
    },
    {
      "0": "02",
      "1": "Create admin on first open",
      "2": "GO",
      "3": "must",
      "4": "See authoritative production traceability",
      "5": "Historical: First browser open asks you to create admin. Health and webhooks still answer without login."
    },
    {
      "0": "03",
      "1": "Wizard: Admin \u2192 GitHub \u2192 Keys",
      "2": "GO",
      "3": "must",
      "4": "See authoritative production traceability",
      "5": "Historical: You finish Admin \u2192 GitHub \u2192 Keys without a domain/TLS step and secrets stick on the VM."
    },
    {
      "0": "04",
      "1": "HTTPS stays with your proxy",
      "2": "CUT",
      "3": "later",
      "4": "See authoritative production traceability",
      "5": "Historical: Operators know HTTPS is their proxy's job, and Strivon never pretends otherwise."
    },
    {
      "0": "05",
      "1": "Copy-ready webhook URL",
      "2": "GO",
      "3": "must",
      "4": "See authoritative production traceability",
      "5": "Historical: You never guess the hostname \u2014 the URL is on screen and copyable."
    },
    {
      "0": "06",
      "1": "Paste your GitHub App",
      "2": "GO",
      "3": "must",
      "4": "See authoritative production traceability",
      "5": "Historical: You paste your App once in the wizard and move on. No scavenger hunt in Settings."
    },
    {
      "0": "07",
      "1": "Your keys. Test once.",
      "2": "GO",
      "3": "must",
      "4": "See authoritative production traceability",
      "5": "Historical: You pick a provider, paste a key, test once, and the secret never leaves your box."
    },
    {
      "0": "08",
      "1": "Pick your primary model",
      "2": "GO",
      "3": "next",
      "4": "See authoritative production traceability",
      "5": "Historical: One clear primary is selected and reviews run against it \u2014 no second picker."
    },
    {
      "0": "09",
      "1": "Health stays in the terminal",
      "2": "CUT",
      "3": "later",
      "4": "See authoritative production traceability",
      "5": "Historical: You check health from the terminal, not a fake dashboard Strivon never owned."
    },
    {
      "0": "10",
      "1": "Restart from compose",
      "2": "CUT",
      "3": "later",
      "4": "See authoritative production traceability",
      "5": "Historical: Operators restart from the host. The panel never pretends to be Coolify."
    },
    {
      "0": "11",
      "1": "Backup on your host",
      "2": "GO",
      "3": "next",
      "4": "See authoritative production traceability",
      "5": "Historical: You can rebuild a VM from the tar + docs. The panel never pretends to be Coolify backups."
    },
    {
      "0": "12",
      "1": "Proxy tips, not ACME",
      "2": "GO",
      "3": "later",
      "4": "See authoritative production traceability",
      "5": "Historical: Operators know which proxy to put in front and what to set \u2014 without a fake domain panel."
    },
    {
      "0": "13",
      "1": "Invite \u2014 not yet",
      "2": "HOLD",
      "3": "later",
      "4": "See authoritative production traceability",
      "5": "Historical: Roadmap and docs say not yet \u2014 and no fake invite screen exists to confuse the PoC."
    },
    {
      "0": "14",
      "1": "Ship .env.example",
      "2": "GO",
      "3": "must",
      "4": "See authoritative production traceability",
      "5": "Historical: You copy the example and fill your secrets. Marketing no longer points at a missing file."
    },
    {
      "0": "15",
      "1": "Install like Coolify energy",
      "2": "GO",
      "3": "next",
      "4": "See authoritative production traceability",
      "5": "Historical: An operator can follow install docs and feel Coolify energy without being lied to about screens that do not exist yet."
    },
    {
      "0": "16",
      "1": "Webhook becomes work",
      "2": "GO",
      "3": "must",
      "4": "See authoritative production traceability",
      "5": "Historical: A real GitHub ping leaves a durable delivery and a queue job on your box. Accept no longer means drop."
    },
    {
      "0": "17",
      "1": "Worker claims the job",
      "2": "GO",
      "3": "must",
      "4": "See authoritative production traceability",
      "5": "Historical: Jobs leave the queue as finished work \u2014 not forever-waiting theater. triage|verify stay silent and off the homepage."
    },
    {
      "0": "18",
      "1": "Review posts findings",
      "2": "GO",
      "3": "must",
      "4": "See authoritative production traceability",
      "5": "Historical: You open a PR and see real findings from your box. Comment first. Check optional."
    },
    {
      "0": "19",
      "1": "/describe uses the model",
      "2": "GO",
      "3": "must",
      "4": "See authoritative production traceability",
      "5": "Historical: /describe posts a real model summary into the managed block. Echo is gone. Your notes outside the block stay."
    },
    {
      "0": "20",
      "1": "/ask answers for real",
      "2": "GO",
      "3": "must",
      "4": "See authoritative production traceability",
      "5": "Historical: /ask returns a model answer from the PR checkout. Fence holds. Quota still refuses. Echo is dead."
    },
    {
      "0": "21",
      "1": "Drop the /cancel lie",
      "2": "GO",
      "3": "must",
      "4": "See authoritative production traceability",
      "5": "Historical: You cannot find /cancel on the site or in /help. Marketing matches what parse can resolve."
    },
    {
      "0": "22",
      "1": "Leases and quota on Postgres",
      "2": "GO",
      "3": "next",
      "4": "See authoritative production traceability",
      "5": "Historical: You restart the box and ask remaining is still correct. Two workers do not both hold the same PR."
    },
    {
      "0": "23",
      "1": "Hide triage and verify",
      "2": "GO",
      "3": "next",
      "4": "See authoritative production traceability",
      "5": "Historical: You cannot find triage or verify on the homepage, examples, or /help. Stub breadth is gone."
    },
    {
      "0": "24",
      "1": "Site matches the PoC",
      "2": "GO",
      "3": "must",
      "4": "See authoritative production traceability",
      "5": "Historical: A stranger reads the homepage and can only expect what 16\u201320 actually do. Copy and /help agree."
    },
    {
      "0": "25",
      "1": "Action \u2014 not yet",
      "2": "HOLD",
      "3": "later",
      "4": "See authoritative production traceability",
      "5": "Historical: Roadmap and docs say not yet \u2014 and no Action screenshot or install path confuses the PoC."
    },
    {
      "0": "26",
      "1": "Thin CLI, same brain",
      "2": "GO",
      "3": "next",
      "4": "See authoritative production traceability",
      "5": "Historical: You run one PR from your shell and get the same review brain as the webhook path. No auth fork. No Action cosplay."
    },
    {
      "0": "27",
      "1": "Review when you open",
      "2": "GO",
      "3": "next",
      "4": "See authoritative production traceability",
      "5": "Historical: You open a PR and a review job appears. Push does nothing until you flip cadence. Closed stays quiet."
    },
    {
      "0": "28",
      "1": "Last head in Postgres",
      "2": "GO",
      "3": "next",
      "4": "See authoritative production traceability",
      "5": "Historical: You restart the box and cadence once still knows that head. Docs never claim incremental review."
    },
    {
      "0": "29",
      "1": "Huge PRs stay honest",
      "2": "GO",
      "3": "next",
      "4": "See authoritative production traceability",
      "5": "Historical: A huge PR still posts findings and names what it skipped. Nothing drops quiet."
    },
    {
      "0": "30",
      "1": "AGENTS.md from base",
      "2": "GO",
      "3": "next",
      "4": "See authoritative production traceability",
      "5": "Historical: You put AGENTS.md on the default branch and the review prompt sees it. Head-only plants do not."
    },
    {
      "0": "31",
      "1": "Ticket from Fixes #N",
      "2": "GO",
      "3": "next",
      "4": "See authoritative production traceability",
      "5": "Historical: You write Fixes #N and the review prompt sees that issue. No keyword or bad link? Review still posts. Site never claims Jira."
    },
    {
      "0": "32",
      "1": "CI logs \u2014 not yet",
      "2": "HOLD",
      "3": "later",
      "4": "See authoritative production traceability",
      "5": "Historical: Roadmap says not yet \u2014 and no CI-log screenshot or prompt section pretends you already ship it."
    },
    {
      "0": "33",
      "1": "No labels zoo",
      "2": "CUT",
      "3": "later",
      "4": "See authoritative production traceability",
      "5": "Historical: You cannot find labels, changelog, or add-docs on the site or in /help. The cut stays cut \u2014 not a tease."
    },
    {
      "0": "34",
      "1": "Suggestions \u2014 after trust",
      "2": "HOLD",
      "3": "later",
      "4": "See authoritative production traceability",
      "5": "Historical: Docs say after trust \u2014 and no one-click suggestion screenshot pretends you ship apply before quality."
    },
    {
      "0": "35",
      "1": "GitHub only",
      "2": "CUT",
      "3": "later",
      "4": "See authoritative production traceability",
      "5": "Historical: A stranger sees one forge: GitHub. FAQ and marketing never pretend otherwise."
    },
    {
      "0": "36",
      "1": "Repo auto \u2014 file, not panels",
      "2": "GO",
      "3": "next",
      "4": "See authoritative production traceability",
      "5": "Historical: You flip auto in .strivon.toml on the base SHA and the queue obeys. Site never sells a Repo Auto settings panel."
    },
    {
      "0": "37",
      "1": "Chat sinks \u2014 cut",
      "2": "CUT",
      "3": "later",
      "4": "See authoritative production traceability",
      "5": "Historical: A stranger sees one publish surface: GitHub. No chat sink screenshot pretends otherwise."
    },
    {
      "0": "38",
      "1": "Dashboard \u2014 Sample KPIs",
      "2": "GO",
      "3": "next",
      "4": "See authoritative production traceability",
      "5": "Historical: You open admin and see Sample KPIs you own \u2014 never mistakable for live ops, never a 404."
    },
    {
      "0": "39",
      "1": "PR list \u2014 GitHub is viewer",
      "2": "GO",
      "3": "next",
      "4": "See authoritative production traceability",
      "5": "Historical: You finish a review and see that PR in admin with a working GitHub link. Findings page does not pretend to exist."
    },
    {
      "0": "40",
      "1": "Pause \u2014 not yet",
      "2": "HOLD",
      "3": "later",
      "4": "See authoritative production traceability",
      "5": "Historical: Docs say not yet \u2014 and no Pause screenshot pretends you mute repos before Repos exists."
    },
    {
      "0": "41",
      "1": "Fork hold \u2014 live path",
      "2": "GO",
      "3": "must",
      "4": "See authoritative production traceability",
      "5": "Historical: You open a fork with auto on and nothing burns. Same-repo still auto-reviews. Site never sells a Fork allowlist panel."
    },
    {
      "0": "42",
      "1": "Fence PR prose",
      "2": "GO",
      "3": "must",
      "4": "See authoritative production traceability",
      "5": "Historical: A hostile PR body cannot leave the fence in live review/describe. You never brand a trust dashboard for this."
    },
    {
      "0": "43",
      "1": "Lease \u2014 ship 22",
      "2": "GO",
      "3": "next",
      "4": "See authoritative production traceability",
      "5": "Historical: You run two workers on one PR and only one holds the write. Site never sells a Lease panel or Redis."
    },
    {
      "0": "44",
      "1": "Redact on errors",
      "2": "GO",
      "3": "next",
      "4": "See authoritative production traceability",
      "5": "Historical: You fail a boot with a real key in the message and the log shows redacted. Docs do not claim CI prompt coverage."
    },
    {
      "0": "45",
      "1": "Keys on your VM",
      "2": "GO",
      "3": "next",
      "4": "See authoritative production traceability",
      "5": "Historical: A stranger reads the site and knows keys never leave their VM. 07 inherits the exact Connected sentence \u2014 no softer rewrite."
    },
    {
      "0": "46",
      "1": "Host-only denylist",
      "2": "GO",
      "3": "later",
      "4": "See authoritative production traceability",
      "5": "Historical: A fork parks a secret next to auto.ask and the host still owns it. Site never sells a Host-only settings panel."
    },
    {
      "0": "47",
      "1": "Durable KPIs",
      "2": "GO",
      "3": "next",
      "4": "See authoritative production traceability",
      "5": "Historical: You restart and yesterday's reviews still count. Dashboard never pretends Sample is live or sells Grafana."
    },
    {
      "0": "48",
      "1": "OTel / Grafana \u2014 not yet",
      "2": "CUT",
      "3": "later",
      "4": "See authoritative production traceability",
      "5": "Historical: Roadmap says not yet \u2014 and no Grafana screenshot or OTel install path confuses the PoC."
    },
    {
      "0": "49",
      "1": "Install + cheat sheet truth",
      "2": "GO",
      "3": "next",
      "4": "See authoritative production traceability",
      "5": "Historical: A stranger follows install.md to /help without a docs portal. Cheat sheet never lists triage or verify."
    },
    {
      "0": "50",
      "1": "Curated models example",
      "2": "GO",
      "3": "next",
      "4": "See authoritative production traceability",
      "5": "Historical: Example and FAQ name the same four. A stranger never thinks Strivon ships a sixth brand yet."
    },
    {
      "0": "51",
      "1": "Language \u2014 English only",
      "2": "CUT",
      "3": "later",
      "4": "See authoritative production traceability",
      "5": "Historical: Roadmap says English only \u2014 and no Language Settings screenshot or locale picker confuses the PoC."
    },
    {
      "0": "52",
      "1": "Ignore rules \u2014 not yet",
      "2": "HOLD",
      "3": "later",
      "4": "See authoritative production traceability",
      "5": "Historical: Operators hear path budget + Partial \u2014 never an Ignore rules panel or glob Settings tease."
    },
    {
      "0": "53",
      "1": "Thin admin shell",
      "2": "GO",
      "3": "next",
      "4": "See authoritative production traceability",
      "5": "Historical: You land on /admin and it feels like your console \u2014 three nav items, cream/copper/owl, no second Coolify health theater."
    },
    {
      "0": "54",
      "1": "Stub smoke webhook\u2192comment",
      "2": "GO",
      "3": "must",
      "4": "See authoritative production traceability",
      "5": "Historical: CI fails when publish never runs. A Coolify demo is not the only proof that webhook\u2192comment works."
    },
    {
      "0": "55",
      "1": "Purity \u2014 your App, your keys, your VM",
      "2": "GO",
      "3": "edge",
      "4": "See authoritative production traceability",
      "5": "Historical: A stranger reads the site and knows there is no Strivon cloud holding their keys or steering their box. Later PRs that smell like SaaS get a hard NO."
    },
    {
      "0": "56",
      "1": "Brand continuity into admin",
      "2": "GO",
      "3": "edge",
      "4": "See authoritative production traceability",
      "5": "Historical: You open /admin and it feels like the same Strivon paper as the homepage \u2014 same copper, same owl, no second console skin."
    },
    {
      "0": "57",
      "1": "Multi-specialist \u2192 judge \u2014 not yet",
      "2": "HOLD",
      "3": "later",
      "4": "See authoritative production traceability",
      "5": "Historical: Operators hear one specialist reviews \u2014 never a four-pass grid or judge theater before 18 is trusted."
    },
    {
      "0": "58",
      "1": "Coolify + Hermes wedge",
      "2": "GO",
      "3": "edge",
      "4": "See authoritative production traceability",
      "5": "Historical: A stranger installs, opens /admin, and feels Coolify ownership \u2014 without ever seeing a second Coolify health cockpit or Hermes zoo."
    },
    {
      "0": "59",
      "1": "Test discipline \u2014 glue first",
      "2": "GO",
      "3": "edge",
      "4": "See authoritative production traceability",
      "5": "Historical: Reviewers fail PRs that grow unit zoo while 54 is red \u2014 and CI already proves the comment lands without live GitHub."
    },
    {
      "0": "60",
      "1": "Triage and verify \u2014 cut marketed",
      "2": "CUT",
      "3": "later",
      "4": "See authoritative production traceability",
      "5": "Historical: You cannot find triage, verify, or Coming soon for them on the site or in /help \u2014 and no stub screenshot pretends they shipped."
    }
  ]
}
~~~

~~~splitPanel
{
  "title": "PoC restrictions are explicitly superseded",
  "variant": "3col",
  "items": [
    {
      "title": "Full product surfaces",
      "body": "A three-item shell becomes a scoped live console with Findings, Repos, Activity and provider settings; sample fixtures never count as shipped functionality."
    },
    {
      "title": "Context and collaboration",
      "body": "Last-head dedupe expands into incremental context and finding reconciliation. Organization identities exist now; invites/SSO ship in a later verified phase."
    },
    {
      "title": "Measured breadth",
      "body": "Four provider presets no longer cap the architecture. Every added adapter or specialist still needs protocol, auth, safety and quality evidence."
    }
  ]
}
~~~

~~~splitPanel
{
  "variant": "quote",
  "quote": "The goal is a reviewer developers trust. \u201cBest\u201d requires measured defect detection and low noise, not a large settings page.",
  "attribution": "Strivon production acceptance principle"
}
~~~

~~~codeAnnotation
{
  "title": "Target code boundaries \u2014 migrate consumers, preserve tested behavior",
  "code": "src/\n  app/                   # composition roots: web, worker, CLI; lifecycle only\n  modules/\n    identity/{domain,application,ports,adapters}/\n    integrations/scm/{domain,application,ports,adapters}/\n    repositories/{domain,application,ports,adapters}/\n    execution/{domain,application,ports,adapters}/\n    context/{domain,application,ports,adapters}/\n    models/{domain,application,ports,adapters}/\n    review/{domain,application,ports,adapters}/\n    publication/{domain,application,ports,adapters}/\n    feedback/{domain,application,ports,adapters}/\n    analytics/{application,ports,adapters}/\n  platform/{config,secrets,database,queue,telemetry,http}/\n  contracts/             # stable DTOs/event envelopes; never domain implementation\nconsole/                 # operator app; UI has no database or secret access\nmigrations/              # forward-only reviewed schema evolution\nscripts/                 # migration/install/backup/evaluation commands\n evals/                  # fixtures, runners, rubrics; no customer code by default\n"
}
~~~

~~~matrix
{
  "title": "Primary competitive and engineering references",
  "search": true,
  "sortable": true,
  "columns": [
    {
      "key": "0",
      "label": "Source"
    },
    {
      "key": "1",
      "label": "Observed area"
    },
    {
      "key": "2",
      "label": "Link"
    }
  ],
  "rows": [
    {
      "0": "Greptile",
      "1": "Public context/feedback/review product claims",
      "2": "[Official overview](https://www.greptile.com/docs/introduction)"
    },
    {
      "0": "Greptile",
      "1": "Repository graph context description",
      "2": "[Official context docs](https://www.greptile.com/docs/how-greptile-works/graph-based-codebase-context)"
    },
    {
      "0": "Greptile",
      "1": "Evaluation workflow reference",
      "2": "[Official CLI evaluation](https://www.greptile.com/docs/code-review/evaluate-with-cli)"
    },
    {
      "0": "GitHub",
      "1": "Copilot authentication choices",
      "2": "[Official auth docs](https://docs.github.com/en/copilot/how-tos/copilot-sdk/auth/authenticate)"
    },
    {
      "0": "PostgreSQL",
      "1": "Transaction/row concurrency primitives",
      "2": "[Official locking docs](https://www.postgresql.org/docs/18/explicit-locking.html)"
    },
    {
      "0": "pg-boss",
      "1": "Atomic DB transaction integration",
      "2": "[Official adapter docs](https://github.com/timgit/pg-boss/blob/master/docs/api/adapters.md)"
    }
  ]
}
~~~


~~~splitPanel
{
  "variant": "quote",
  "quote": "P1 foundation verified: 378 tests with PostgreSQL, strict config and secret references, durable intake, container smoke and restart durability. P2 onward remains required work.",
  "attribution": "Implementation ledger \u00b7 30 November 2026"
}
~~~

~~~splitPanel
{"variant": "quote", "quote": "P2 core execution is implemented: durable queue consumers, bounded real model/GitHub adapters and conservative publication recovery. 439 tests passed with PostgreSQL enabled; live credentialed smoke and later phases remain.", "attribution": "Execution milestone \u00b7 30 November 2026"}
~~~
