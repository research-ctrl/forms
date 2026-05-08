export type MemorySource = "screen" | "audio" | "manual";

export interface MemoryRow {
  content: string;
  source: MemorySource;
  metadata?: Record<string, unknown>;
}

export interface MemoryHit {
  id: string;
  content: string;
  source: MemorySource;
  similarity: number;
}
