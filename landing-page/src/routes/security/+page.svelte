<script lang="ts">
  import SubPage from '$lib/landing/SubPage.svelte';
</script>

<SubPage
  title="Security & Deployment Architecture"
  eyebrow="Security"
  description="Self-hosted in your VPC or on-prem, zero external LLM API calls, read-only cloud connectors, and Apache-2.0 source code your team can audit."
  path="/security"
>
  <p>Financial, insurance, legal, and operations spreadsheets rarely belong in third-party AI APIs. ShaleDB is engineered so your raw documents stay inside your security perimeter while still giving teams sub-second SQL access and verifiable audit trails.</p>

  <div class="card-grid">
    <div class="card">
      <h3>Zero third-party AI calls</h3>
      <p>ShaleDB parses, verifies, and queries spreadsheets, PDFs, and Word docs deterministically in Rust. No rows or documents are ever sent to OpenAI, Anthropic, or external model APIs.</p>
    </div>
    <div class="card">
      <h3>Single-binary VPC &amp; on-prem</h3>
      <p>Run <code>shale</code> as a local CLI, Docker container (<code>ghcr.io/jbcallv/shaledb</code>), or internal HTTP/MCP server inside your private network with zero outbound telemetry.</p>
    </div>
    <div class="card">
      <h3>Read-only connectors</h3>
      <p>Connect S3 via scoped IAM <code>AssumeRole</code> with external IDs, or Google Drive, GCS, Dropbox, SharePoint, and OneDrive using strict read-only scopes. ShaleDB never mutates source files.</p>
    </div>
    <div class="card">
      <h3>Auditable Apache-2.0 core</h3>
      <p>Every crate in the core query and verification engine is open source under Apache-2.0 on <a href="https://github.com/jbcallv/shaledb">GitHub</a> so security teams can inspect every line.</p>
    </div>
  </div>

  <h2>Data integrity &amp; quarantine controls</h2>
  <ul>
    <li><strong><code>MODE STRICT</code> (default):</strong> Fails cleanly without writing partial output to PostgreSQL or Parquet whenever required columns, types, or cross-row <code>TotalCheck</code> conservation rules fail.</li>
    <li><strong><code>MODE QUARANTINE</code>:</strong> Separates non-conforming workbooks into an explicit quarantine list with cell-level failure reasons (for example, <code>R9:C4</code> mismatch) while allowing valid files to proceed.</li>
    <li><strong><code>WITH PROVENANCE</code>:</strong> Attaches exact source URI, sheet name, and cell coordinate to every returned row so auditors can trace consolidated numbers back to the original file.</li>
  </ul>

  <h2>Shale Cloud workspace isolation</h2>
  <p>When teams choose managed hosting at <a href="https://dashboard.shaledb.com">dashboard.shaledb.com</a>, OAuth refresh tokens and destination PostgreSQL connection strings are encrypted at rest with per-row AES-256-GCM nonces, workspaces keep isolated local Parquet cache directories with <code>--cloud-only</code> local path rejection, and source URI allowlists enforce strict tenant scoping on every query.</p>

  <div class="cta-row">
    <a href="https://docs.shaledb.com/docs/vpc-security" class="btn btn-p">Read VPC deployment guide</a>
    <a href="https://eximotech.zohobookings.com/4939300000000042045" class="btn btn-s">Schedule security review</a>
  </div>
</SubPage>
