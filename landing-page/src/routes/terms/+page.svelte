<script lang="ts">
  import LegalPage from '$lib/landing/LegalPage.svelte';
</script>

<LegalPage
  title="Terms of Service"
  description="Terms governing the use of ShaleDB Cloud and hosted services."
  updated="December 16, 2026"
  path="/terms"
>
  <p>These Terms of Service ("Terms") govern your use of ShaleDB Cloud at <code>dashboard.shaledb.com</code> and <code>api.shaledb.com</code> ("Service"). The open-source ShaleDB CLI and Rust crates are separately licensed under the <a href="https://github.com/jbcallv/shaledb/blob/main/LICENSE" target="_blank" rel="noopener noreferrer">Apache License 2.0</a>.</p>

  <h2>1. Accounts &amp; Workspaces</h2>
  <p>You are responsible for maintaining control of your sign-in credentials and ensuring you have authorization to access any storage accounts, buckets, files, or PostgreSQL databases you connect to ShaleDB Cloud.</p>

  <h2>2. Your Data</h2>
  <p>You retain all ownership and intellectual property rights in your files, queries, and extracted outputs. You grant ShaleDB only the limited right to read, cache, verify, and forward your data to destinations you configure in order to provide the Service.</p>

  <h2>3. Billing &amp; Cancellation</h2>
  <p>Paid plans (such as Shale Cloud at $99/month) bill recurringly through Stripe. You may cancel anytime via the Stripe billing portal in <code>dashboard.shaledb.com/billing</code>; cancellation takes effect at the end of your current billing period.</p>

  <h2>4. Acceptable Use</h2>
  <p>You agree not to use the Service to violate applicable laws, probe or attack internal networks or unrelated accounts, circumvent workspace isolation or rate limits, or process data you are not authorized to access.</p>

  <h2>5. Service Availability &amp; Disclaimer</h2>
  <p>THE SERVICE IS PROVIDED "AS IS" AND "AS AVAILABLE" WITHOUT WARRANTIES OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE, OR NON-INFRINGEMENT. While ShaleDB verifies mathematical invariants you configure, you remain responsible for reviewing production financial or operational outputs.</p>

  <h2>6. Limitation of Liability</h2>
  <p>TO THE MAXIMUM EXTENT PERMITTED BY LAW, SHALEDB SHALL NOT BE LIABLE FOR ANY INDIRECT, INCIDENTAL, SPECIAL, CONSEQUENTIAL, OR PUNITIVE DAMAGES, OR ANY LOSS OF DATA, PROFITS, OR REVENUE. TOTAL AGGREGATE LIABILITY UNDER THESE TERMS IS LIMITED TO THE FEES YOU PAID TO SHALEDB IN THE TWELVE MONTHS PRECEDING THE CLAIM.</p>

  <h2>7. Changes &amp; Contact</h2>
  <p>We may update these Terms as the Service evolves by updating the date above. Questions may be directed to <a href="mailto:sales@eximotech.com">sales@eximotech.com</a>.</p>
</LegalPage>
