// Verify the migration created the expected schema objects.
// Usage: node --env-file=.env.local scripts/verify-schema.mjs

import postgres from "postgres";

const dbUrl = process.env.SUPABASE_DB_URL;
if (!dbUrl) {
  console.error("error: SUPABASE_DB_URL not set");
  process.exit(1);
}

const sql = postgres(dbUrl, { max: 1, prepare: false });

try {
  const tables = await sql`
    select table_name from information_schema.tables
    where table_schema = 'public' and table_name in ('memories','meetings')
    order by table_name
  `;
  console.log("tables:", tables.map((r) => r.table_name).join(", ") || "(none)");

  const fn = await sql`
    select routine_name from information_schema.routines
    where routine_schema = 'public' and routine_name = 'match_memories'
  `;
  console.log("rpc:", fn.length > 0 ? "match_memories ✓" : "missing");

  const ext = await sql`select extname from pg_extension where extname = 'vector'`;
  console.log("vector extension:", ext.length > 0 ? "enabled" : "missing");

  const idx = await sql`
    select indexname from pg_indexes
    where schemaname = 'public' and indexname like 'memories_%'
    order by indexname
  `;
  console.log("indexes:", idx.map((r) => r.indexname).join(", ") || "(none)");

  const policies = await sql`
    select count(*)::int as n from pg_policies
    where schemaname = 'public' and tablename in ('memories','meetings')
  `;
  console.log("rls policies:", policies[0].n);
} catch (err) {
  console.error("verify failed:", err.message);
  process.exitCode = 1;
} finally {
  await sql.end({ timeout: 5 });
}
