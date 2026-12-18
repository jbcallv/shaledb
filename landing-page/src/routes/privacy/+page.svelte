<script lang="ts">
  import LegalPage from '$lib/landing/LegalPage.svelte';
</script>

<LegalPage
  title="Privacy Policy"
  description="How ShaleDB handles account details, read-only cloud storage connections, encrypted credentials, and billing information."
  updated="December 16, 2026"
  path="/privacy"
>
  <p>This Privacy Policy explains how ShaleDB ("ShaleDB", "we", "our") collects, uses, and protects information when you use <code>shaledb.com</code>, <code>docs.shaledb.com</code>, <code>dashboard.shaledb.com</code>, and the ShaleDB Cloud API (<code>api.shaledb.com</code>).</p>

  <h2>1. Information We Collect</h2>
  <ul>
    <li><strong>Account information:</strong> Your email address and display name provided when signing in via Google OAuth, GitHub OAuth, or magic-link email.</li>
    <li><strong>Connected storage &amp; destination credentials:</strong> OAuth tokens for Google Drive, Dropbox, or Google Cloud Storage, AWS IAM role ARNs, and Postgres destination connection strings. All stored tokens and connection strings are encrypted at rest using AES-256-GCM with per-record random nonces.</li>
    <li><strong>Workspace cache &amp; metadata:</strong> Cached projections of files inside folders you explicitly attach as sources, saved queries, quarantine error logs, and monthly query/file usage counters.</li>
    <li><strong>Billing information:</strong> Subscriptions and invoices are processed by Stripe. ShaleDB never receives or stores full payment card numbers.</li>
  </ul>

  <h2>2. How We Use Information</h2>
  <ul>
    <li>To authenticate you into your isolated workspace using an HTTP-only <code>shale_session</code> cookie.</li>
    <li>To run deterministic queries, schema verification, and scheduled Postgres syncs strictly for the sources you configure.</li>
    <li>To manage subscriptions, receipts, and support requests.</li>
  </ul>
  <p>We do <strong>not</strong> sell your data, show third-party ads, or train external AI/LLM models on your files or queries.</p>

  <h2>3. Google API Services User Data Policy</h2>
  <p>ShaleDB requests read-only scopes (<code>drive.readonly</code> / <code>devstorage.read_only</code>) only when you explicitly connect Google Drive or Google Cloud Storage. Access is limited strictly to reading folders and files you select for querying and caching inside your isolated workspace. We never modify or delete files in your Google account.</p>
  <p>ShaleDB's use and transfer to any other app of information received from Google APIs will adhere to the <a href="https://developers.google.com/terms/api-data-policy#additional_requirements_for_specific_api_scopes" target="_blank" rel="noopener noreferrer">Google API Services User Data Policy</a>, including the Limited Use requirements.</p>

  <h2>4. Security &amp; Tenant Isolation</h2>
  <p>Hosted workspaces are isolated at both the query engine layer (per-workspace cache directories and source URI allowlists) and the control-plane Postgres database layer (enforced Row-Level Security).</p>

  <h2>5. Retention &amp; Deletion</h2>
  <p>Deleting a source or disconnecting a cloud provider immediately revokes stored OAuth tokens (where supported by the provider) and deletes its cached workspace files. To request complete account or workspace deletion, email <a href="mailto:sales@eximotech.com">sales@eximotech.com</a>.</p>

  <h2>6. Cookies</h2>
  <p><code>dashboard.shaledb.com</code> uses only a strictly necessary first-party authentication cookie (<code>shale_session</code>) and does not use third-party advertising trackers.</p>

  <h2>7. Contact</h2>
  <p>Questions about this Privacy Policy can be sent to <a href="mailto:sales@eximotech.com">sales@eximotech.com</a>.</p>
</LegalPage>
