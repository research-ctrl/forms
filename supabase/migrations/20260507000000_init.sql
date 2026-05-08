-- Littlebird Clone — Phase 2 + 6 schema
-- Run in the Supabase SQL editor (or via `supabase db push`).

create extension if not exists vector;
create extension if not exists "pgcrypto"; -- for gen_random_uuid()

-- ---------------------------------------------------------------------------
-- memories: searchable RAG memory (screen OCR, audio transcripts, manual notes)
-- ---------------------------------------------------------------------------

create table if not exists memories (
  id          uuid primary key default gen_random_uuid(),
  user_id     uuid not null references auth.users(id) on delete cascade,
  content     text not null,
  embedding   vector(768),               -- gemini text-embedding-004 dimension
  source      text not null,             -- 'screen' | 'audio' | 'manual'
  metadata    jsonb not null default '{}'::jsonb,
  created_at  timestamptz not null default now()
);

create index if not exists memories_user_idx on memories (user_id);
create index if not exists memories_created_idx on memories (user_id, created_at desc);
create index if not exists memories_embedding_idx
  on memories using hnsw (embedding vector_cosine_ops);

-- ---------------------------------------------------------------------------
-- meetings: per-meeting metadata + audio blob reference + AI summary
-- ---------------------------------------------------------------------------

create table if not exists meetings (
  id              uuid primary key default gen_random_uuid(),
  user_id         uuid not null references auth.users(id) on delete cascade,
  title           text,
  started_at      timestamptz not null default now(),
  ended_at        timestamptz,
  audio_r2_key    text,                  -- key in the R2 bucket
  transcript      text,
  summary         text,
  created_at      timestamptz not null default now()
);

create index if not exists meetings_user_idx on meetings (user_id, started_at desc);

-- ---------------------------------------------------------------------------
-- match_memories: pgvector cosine similarity search RPC
-- ---------------------------------------------------------------------------

create or replace function match_memories(
  query_embedding vector(768),
  match_threshold float,
  match_count     int,
  for_user_id     uuid
) returns table (
  id         uuid,
  content    text,
  source     text,
  similarity float
) language sql stable as $$
  select
    id,
    content,
    source,
    1 - (embedding <=> query_embedding) as similarity
  from memories
  where user_id = for_user_id
    and embedding is not null
    and 1 - (embedding <=> query_embedding) > match_threshold
  order by embedding <=> query_embedding
  limit match_count;
$$;

-- ---------------------------------------------------------------------------
-- Row Level Security: users only see their own rows.
-- Service role bypasses RLS, so the desktop app's capture pipeline (which
-- uses SUPABASE_SERVICE_KEY) is unaffected.
-- ---------------------------------------------------------------------------

alter table memories enable row level security;
alter table meetings enable row level security;

create policy "memories: own rows"
  on memories for select using (auth.uid() = user_id);
create policy "memories: own inserts"
  on memories for insert with check (auth.uid() = user_id);
create policy "memories: own updates"
  on memories for update using (auth.uid() = user_id);
create policy "memories: own deletes"
  on memories for delete using (auth.uid() = user_id);

create policy "meetings: own rows"
  on meetings for select using (auth.uid() = user_id);
create policy "meetings: own inserts"
  on meetings for insert with check (auth.uid() = user_id);
create policy "meetings: own updates"
  on meetings for update using (auth.uid() = user_id);
create policy "meetings: own deletes"
  on meetings for delete using (auth.uid() = user_id);
