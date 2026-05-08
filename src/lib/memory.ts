import { supabase, supabaseConfigured } from "./supabase";

export interface MemoryCounts {
  total: number;
  screen: number;
  audio: number;
  manual: number;
}

/** Count memories for the current user, broken down by source. */
export async function countMemories(): Promise<MemoryCounts> {
  if (!supabaseConfigured) {
    return { total: 0, screen: 0, audio: 0, manual: 0 };
  }
  const { data, error } = await supabase
    .from("memories")
    .select("source");
  if (error) throw error;

  const counts: MemoryCounts = { total: 0, screen: 0, audio: 0, manual: 0 };
  for (const row of data ?? []) {
    counts.total += 1;
    const src = (row as { source: string }).source;
    if (src === "screen") counts.screen += 1;
    else if (src === "audio") counts.audio += 1;
    else if (src === "manual") counts.manual += 1;
  }
  return counts;
}
