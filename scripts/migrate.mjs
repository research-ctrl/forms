// Push SQL migrations to Supabase Postgres.
//
// Usage:
//   node --env-file=.env.local scripts/migrate.mjs
//
// Reads SUPABASE_DB_URL from env and applies every .sql file in
// supabase/migrations/ in lexicographic order.

import { readFileSync, readdirSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import postgres from "postgres";

const __dirname = dirname(fileURLToPath(import.meta.url));
const migrationsDir = resolve(__dirname, "..", "supabase", "migrations");

const dbUrl = process.env.SUPABASE_DB_URL;
if (!dbUrl) {
  console.error("error: SUPABASE_DB_URL is not set in .env.local");
  process.exit(1);
}

const files = readdirSync(migrationsDir)
  .filter((f) => f.endsWith(".sql"))
  .sort();

if (files.length === 0) {
  console.log("no migrations to run");
  process.exit(0);
}

const sql = postgres(dbUrl, {
  max: 1,
  idle_timeout: 5,
  prepare: false,
});

try {
  for (const file of files) {
    const path = join(migrationsDir, file);
    const text = readFileSync(path, "utf8");
    process.stdout.write(`applying ${file} ... `);
    // .unsafe() runs the entire script as a single connection-level batch,
    // which is what `psql -f` would do.
    await sql.unsafe(text);
    process.stdout.write("ok\n");
  }
} catch (err) {
  console.error("\nmigration failed:", err.message);
  process.exitCode = 1;
} finally {
  await sql.end({ timeout: 5 });
}
